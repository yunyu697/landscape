//! mihomo 配置编译：把用户的选择（`MihomoProfile`）编译成一份
//! 可以在路由器上安全运行的 `config.yaml`。
//!
//! 核心约束（L0 基线，永远最后生效、用户不可覆盖）：
//! - 不启用 TUN，不监听 53，不监听公网端口；
//! - 不设置默认路由、不接管网卡，流量由 Landscape 的 eBPF/TPROXY 送进来；
//! - 管理接口只走 unix socket，不暴露 9090。
//!
//! 用户上传的配置（L3.2）只抽取可复用部分，越界项一律覆写并逐条告知。

use serde::Serialize;

use crate::link::parse_link;
use crate::model::{
    CustomRuleKind, MihomoProfile, PolicyTarget, RuleSetChoice, SceneId, Subscription,
};
use crate::presets::{fix_def, rule_set_def, scene_def};

pub const PROXY_GROUP: &str = "LAND-PROXY";
pub const MEDIA_GROUP: &str = "LAND-MEDIA";
pub const AI_GROUP: &str = "LAND-AI";
pub const PROVIDER_NAME: &str = "landscape-sub";
pub const MIXED_PORT: u16 = 7891;

/// mihomo TUN 的网卡名。命名规则 `<应用>-tun`：与应用强关联、一眼可辨，
/// 且必须在 15 字节以内（内核 `IFNAMSIZ`）。与
/// `landscape_common::wan_link::MIHOMO_TUN_IFACE` 必须一致，由
/// landscape-webserver 的单测跨 crate 核对。
pub const MIHOMO_TUN_DEVICE: &str = "mihomo-tun";

/// mihomo TUN 的地址段。与 sing-box 的 `198.19.0.1/30` 分开，两张 TUN
/// 同时存在时不会互相覆盖。能力清单（`manifest`）直接引用这组常量。
pub const MIHOMO_TUN_ADDR: &str = "198.18.0.1/30";
/// 控制器端口。只监听回环；与 sing-box 的 9096 分开（见 `singbox::SB_CTRL_PORT`）。
pub const MIHOMO_CONTROLLER_PORT: u16 = 9095;
/// TUN 内的 DNS 入口，只监听回环；LAN 侧 DNS 仍由 Landscape 的 53 回答。
pub const MIHOMO_DNS_PORT: u16 = 1053;
/// DNS 上游：Landscape 自己的解析器。
pub const MIHOMO_DNS_UPSTREAM: &str = "127.0.0.1:53";

#[derive(Debug, Clone, Serialize)]
pub struct Layer {
    pub name: String,
    pub count: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct Override {
    pub field: String,
    pub action: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct CompileOutput {
    pub yaml: String,
    pub layers: Vec<Layer>,
    pub overrides: Vec<Override>,
    pub warnings: Vec<String>,
    pub rules: Vec<String>,
    pub proxy_count: usize,
    pub ready: bool,
}

fn target_name(t: PolicyTarget) -> &'static str {
    match t {
        PolicyTarget::Media => MEDIA_GROUP,
        PolicyTarget::Ai => AI_GROUP,
        _ => t.group_name(),
    }
}

/// 规则层：保持顺序，按层合并，同一条规则只保留第一次出现。
struct RuleBuilder {
    layers: Vec<Layer>,
    rules: Vec<String>,
}

impl RuleBuilder {
    fn new() -> Self {
        Self { layers: vec![], rules: vec![] }
    }
    fn push_layer(&mut self, name: &str, items: Vec<String>) {
        let before = self.rules.len();
        for item in items {
            let item = item.trim().to_string();
            if item.is_empty() || self.rules.iter().any(|r| r == &item) {
                continue;
            }
            self.rules.push(item);
        }
        self.layers.push(Layer {
            name: name.to_string(),
            count: self.rules.len() - before,
        });
    }
}

/// 是不是 `MATCH` 兜底规则。`MATCH,DIRECT` 只有两段，取第一段比对即可。
fn is_match_rule(rule: &str) -> bool {
    rule.split(',').next().unwrap_or("").trim().eq_ignore_ascii_case("MATCH")
}

/// 规则是否真的把流量交给了某个策略组。
/// `GEOSITE,youtube,LAND-MEDIA` 和 `IP-CIDR,x,LAND-MEDIA,no-resolve` 都要算，
/// 所以逐段比对，而不是看结尾——带 `no-resolve` 的规则结尾不是组名。
fn targets_group(rule: &str, group: &str) -> bool {
    rule.split(',').any(|seg| seg.trim() == group)
}

pub fn compile_mihomo(profile: &MihomoProfile) -> CompileOutput {
    let mut warnings = Vec::new();
    let mut overrides = Vec::new();

    // ---- 订阅 / 节点 ----
    let mut provider_block = String::new();
    let mut proxies_block = String::new();
    let mut proxy_count = 0usize;
    let mut link_proxy_names: Vec<String> = vec![];

    // 订阅「填了」才算数：`Provider` 变体存在但 url 为空，是界面上选过又没填完的状态。
    // 早先只看变体，空订阅照样写 proxy-providers，于是 mihomo 每 90 秒拉一次空地址，
    // 日志里全是 `Get "": unsupported protocol scheme ""`，同时把导入的节点挤出策略组。
    let provider_active = match &profile.subscription {
        Subscription::Provider { url, .. } => !url.trim().is_empty(),
        _ => false,
    };

    match &profile.subscription {
        Subscription::Provider { url, interval_hours } if provider_active => {
            let interval = if *interval_hours == 0 { 12 } else { *interval_hours };
            provider_block.push_str(&format!(
                "  {PROVIDER_NAME}:\n    type: http\n    url: \"{}\"\n    path: ./providers/landscape-sub.yaml\n    interval: {}\n    health-check:\n      enable: true\n      url: http://www.gstatic.com/generate_204\n      interval: 30\n",
                url.trim(),
                interval * 3600
            ));
        }
        Subscription::Provider { .. } => {
            warnings.push("订阅链接是空的，已跳过订阅源；现在只使用你自己提供的节点。".to_string());
        }
        Subscription::None => {
            // 节点也可能全来自导入的配置文件。只看订阅会在这种情况下误报「没节点」，
            // 而实际上 proxies 块是从导入件原样搬过来的，代理是通的。
            let from_import =
                profile.active_imported().map(|c| !proxy_names(&c.raw).is_empty()).unwrap_or(false);
            if !from_import {
                warnings.push("还没有提供订阅链接或节点，代理不会生效。".to_string());
            }
        }
        Subscription::Nodes { links } => {
            let mut items = String::new();
            for link in links {
                if link.trim().is_empty() {
                    continue;
                }
                match parse_link(link) {
                    Ok(node) => {
                        items.push_str(&node.to_mihomo_yaml());
                        link_proxy_names.push(node.name.clone());
                        proxy_count += 1;
                    }
                    Err(err) => warnings.push(format!("有一条节点链接被跳过：{err}")),
                }
            }
            if !items.is_empty() {
                proxies_block = format!("proxies:\n{items}");
            }
        }
    }

    // ---- 用户上传的配置 ----
    let mut imported_proxies = String::new();
    let mut imported_rule_providers = String::new();
    // 导入配置里的 proxy-providers 正文，最后和自带的订阅合并成一个顶层块
    let mut imported_provider_body = String::new();
    let mut imported_rules: Vec<String> = vec![];
    let mut imported_proxy_names: Vec<String> = vec![];

    if let Some(imported) = profile.active_imported() {
        let blocks = split_top_level(&imported.raw);
        for (key, body) in blocks {
            match key.as_str() {
                "proxies" => {
                    imported_proxy_names.extend(proxy_names(&body));
                    proxy_count += proxy_names(&body).len();
                    imported_proxies.push_str("proxies:\n");
                    imported_proxies.push_str(&body);
                }
                "proxy-providers" => {
                    // 用户自带的订阅源一并保留，但不能另起一个顶层 proxy-providers ——
                    // YAML 顶层 key 重复会让 mihomo 直接 fatal 退出（line 43 already defined at line 33），
                    // 而且 systemd 会 3 秒一次无限重启。这里先攒着，最后合并成同一个块。
                    if body.contains(&format!("  {PROVIDER_NAME}:")) {
                        warnings.push(format!(
                            "配置里的 proxy-providers 与 Landscape 的订阅同名（{PROVIDER_NAME}），已跳过以免冲突。"
                        ));
                    } else {
                        imported_provider_body.push_str(&body);
                        warnings.push(
                            "配置里的 proxy-providers 已原样保留，但不会自动进入自动选择组。"
                                .to_string(),
                        );
                    }
                }
                "rules" => {
                    for line in body.lines() {
                        let line = line.trim().trim_start_matches('-').trim();
                        if !line.is_empty() && !line.starts_with('#') {
                            imported_rules.push(line.to_string());
                        }
                    }
                }
                "rule-providers" => {
                    imported_rule_providers.push_str("rule-providers:\n");
                    imported_rule_providers.push_str(&body);
                }
                "tun" => overrides.push(Override {
                    field: "tun".into(),
                    action: "已移除".into(),
                    reason: "路由器上由 Landscape 的 eBPF 数据面转发，开启 TUN 会与现有路由冲突。"
                        .into(),
                }),
                "dns" => overrides.push(Override {
                    field: "dns".into(),
                    action: "已关闭".into(),
                    reason: "DNS 由 Landscape 统一解析和记录，重复劫持会导致分流判定失效。".into(),
                }),
                "port" | "socks-port" | "redir-port" | "tproxy-port" | "mixed-port" => overrides
                    .push(Override {
                        field: key.clone(),
                        action: "已覆写".into(),
                        reason: format!(
                            "统一改为 127.0.0.1:{MIXED_PORT}，只接受 Landscape 转发过来的连接。"
                        ),
                    }),
                "allow-lan" | "bind-address" => overrides.push(Override {
                    field: key.clone(),
                    action: "已覆写".into(),
                    reason: "不允许对局域网直接开放代理端口，避免被当成开放代理滥用。".into(),
                }),
                "external-controller" | "external-ui" | "secret" => overrides.push(Override {
                    field: key.clone(),
                    action: "已覆写".into(),
                    reason: "管理接口只保留 unix socket，不对网络暴露。".into(),
                }),
                "interface-name" | "routing-mark" | "routing-mark-disable" => {
                    overrides.push(Override {
                        field: key.clone(),
                        action: "已移除".into(),
                        reason: "网卡绑定与路由标记由 Landscape 负责，重复设置会互相打断。".into(),
                    })
                }
                "proxy-groups" => overrides.push(Override {
                    field: "proxy-groups".into(),
                    action: "已替换".into(),
                    reason: "策略组统一改用 Landscape 的自动选择 / 流媒体 / AI 三个出口。".into(),
                }),
                "hosts" | "profile" | "geodata-mode" | "geo-auto-update" | "log-level" => overrides
                    .push(Override {
                        field: key.clone(),
                        action: "已覆写".into(),
                        reason: "统一按 Landscape 的基线设置，保证与其他功能行为一致。".into(),
                    }),
                other => {
                    // 不认识但无害的字段原样丢弃并提示
                    warnings.push(format!("配置里的 `{other}` 未被使用。"));
                }
            }
        }
        // 导入配置自己的 proxy-groups 按设计会被替换掉，但它的规则仍会按原样引用这些组名，
        // 直接编译出来 mihomo 会因为「proxy 不存在」整份配置启动失败，这里统一兜底到自动选择组。
        if !imported_rules.is_empty() {
            let mut remapped = Vec::with_capacity(imported_rules.len());
            let mut remap_count = 0usize;
            for rule in std::mem::take(&mut imported_rules) {
                match remap_rule_target(&rule, &imported_proxy_names) {
                    Some(new_rule) => {
                        remap_count += 1;
                        remapped.push(new_rule);
                    }
                    None => remapped.push(rule),
                }
            }
            if remap_count > 0 {
                warnings.push(format!(
                    "{remap_count} 条导入规则的出口在 Landscape 里没有对应策略组，已改走自动选择组 {PROXY_GROUP}。"
                ));
            }
            imported_rules = remapped;
        }

        if imported_rules.is_empty() && imported_proxies.is_empty() {
            warnings.push("上传的配置里没有可复用的节点或规则。".to_string());
        }
    }

    // ---- 规则组装 ----
    let mut rb = RuleBuilder::new();

    rb.push_layer(
        "局域网与保留地址",
        vec![
            "GEOSITE,private,DIRECT".into(),
            "GEOIP,private,DIRECT,no-resolve".into(),
            "IP-CIDR,127.0.0.0/8,DIRECT,no-resolve".into(),
            "IP-CIDR,10.0.0.0/8,DIRECT,no-resolve".into(),
            "IP-CIDR,172.16.0.0/12,DIRECT,no-resolve".into(),
            "IP-CIDR,192.168.0.0/16,DIRECT,no-resolve".into(),
            "IP-CIDR,169.254.0.0/16,DIRECT,no-resolve".into(),
            "IP-CIDR6,fe80::/10,DIRECT,no-resolve".into(),
            "DOMAIN-SUFFIX,local,DIRECT".into(),
        ],
    );

    // 3.3 常见问题修复放在最前面，保证它们能压过兜底规则
    let mut fix_rules = vec![];
    for fix in &profile.fixes {
        if let Some(def) = fix_def(*fix) {
            for r in def.rules {
                fix_rules.push(expand(r));
            }
        }
    }
    rb.push_layer("问题修复", fix_rules);

    // L2 场景
    let scene = scene_def(profile.scene);
    rb.push_layer(scene.name_zh, scene.rules.iter().map(|r| expand(r)).collect());

    // 3.1 规则集
    let mut set_rules = vec![];
    for RuleSetChoice { id, target } in &profile.rule_sets {
        match rule_set_def(id) {
            Some(def) => {
                let t = target.unwrap_or(def.default_target);
                for r in def.rules {
                    set_rules.push(r.replace("{}", target_name(t)));
                }
            }
            None => warnings.push(format!("未知的规则集：{id}")),
        }
    }
    rb.push_layer("规则集", set_rules);

    // 3.2 导入的规则
    rb.push_layer("导入配置中的规则", imported_rules);

    // 3.4 自定义规则
    let mut custom_rules = vec![];
    for set in &profile.custom_rule_sets {
        if !set.enabled {
            continue;
        }
        // 规则自己的出口优先，其次用包级出口，最后才落自动选择
        let set_target = set.target.unwrap_or(PolicyTarget::Auto);
        for rule in &set.rules {
            if rule.value.trim().is_empty() {
                continue;
            }
            let target = target_name(rule.target.unwrap_or(set_target));
            let mut line = format!("{},{}", rule.kind.rule_type(), rule.value.trim());
            if rule.kind == CustomRuleKind::IpCidr && rule.no_resolve {
                line.push_str(&format!(",{target},no-resolve"));
            } else {
                line.push_str(&format!(",{target}"));
            }
            custom_rules.push(line);
        }
    }
    rb.push_layer("自定义规则", custom_rules);

    // 兜底只认第一条：`MATCH` 之后写的规则永远不会命中。
    // 导入件和自定义规则里明确写过的 MATCH 优先保留——那是用户真实的分流意图；
    // 后面重复的兜底、以及编译器准备补的那条都多余，一并去掉。一条都没有才补。
    if let Some(first) = rb.rules.iter().position(|r| is_match_rule(r)) {
        let kept = rb.rules[first].clone();
        let dup_match = rb.rules.iter().filter(|r| is_match_rule(r)).count() - 1;
        rb.rules.retain(|r| !is_match_rule(r));
        // 兜底统一放到最后：它夹在中间时，后面的规则一条都不会命中。
        rb.rules.push(kept);
        if dup_match > 0 {
            warnings.push(format!(
                "配置里有 {dup_match} 条重复的 MATCH 兜底，只保留第一条（后面的不会被匹配）。"
            ));
        }
    } else {
        rb.push_layer("兜底", vec![format!("MATCH,{}", target_name(scene.fallback))]);
    }

    // ---- 策略组 ----
    // 订阅和导入的节点可以同时存在，组里两样都要有：`use` 引 provider，`proxies` 列直连节点。
    // 早先是二选一，只要碰过订阅（哪怕 url 是空的）就把导入的节点全丢出组，
    // 结果组里一个可用节点都没有，所有流量落到兜底。
    let mut members: Vec<String> = link_proxy_names;
    members.extend(imported_proxy_names);
    if members.is_empty() && !provider_active {
        members.push("DIRECT".into());
    }

    let mut groups = String::from("proxy-groups:\n");
    // 探活间隔决定故障恢复的上限：url-test 只在 interval 到点时重测，节点被墙/掉线
    // 不会触发即时探测。300s 时实测单节点故障后要 158s 才切换，期间请求全失败；
    // 60s 时实测 71s；30s 可把窗口压到 40s 以内，探测负载仍然只有 6 次/分钟。
    groups.push_str(&format!(
        "  - name: {PROXY_GROUP}\n    type: url-test\n    url: http://www.gstatic.com/generate_204\n    interval: 30\n    tolerance: 50\n"
    ));
    if provider_active {
        groups.push_str(&format!("    use: [{PROVIDER_NAME}]\n"));
    }
    if !members.is_empty() {
        groups.push_str(&format!("    proxies: [{}]\n", members.join(", ")));
    }
    // 只写真正被规则引用的组：没人指向的策略组在界面上是个「能选」但永远不分流的
    // 出口，实测反而让人以为分流没生效。用到了才写。
    for g in [MEDIA_GROUP, AI_GROUP] {
        if !rb.rules.iter().any(|r| targets_group(r, g)) {
            continue;
        }
        groups.push_str(&format!(
            "  - name: {g}\n    type: select\n    proxies: [{PROXY_GROUP}, DIRECT]\n"
        ));
    }

    // ---- 基线 ----
    let mut yaml = String::new();
    yaml.push_str("# Generated by Landscape. Do not edit by hand.\n");
    yaml.push_str("# 选择保存在 profile.json，修改请回到控制台「应用 / mihomo」。\n");
    yaml.push_str(&format!(
        "mixed-port: {MIXED_PORT}\nallow-lan: false\nbind-address: 127.0.0.1\nmode: rule\nlog-level: warning\nipv6: false\nunified-delay: true\ntcp-concurrent: true\nfind-process-mode: 'off'\n"
    ));
    yaml.push_str("profile:\n  store-selected: true\n  store-fake-ip: false\n");
    // 只监听回环：热重载与状态回读都走这里，不对外暴露。
    // 早先写成 unix:// 前缀的 socket 路径被 mihomo 判为非法地址，见 1.19.x 日志。
    yaml.push_str(&format!("external-controller: 127.0.0.1:{MIHOMO_CONTROLLER_PORT}\n"));
    // 回环不等于安全：本机任何进程都能连 9095 改出口。profile 里存了密钥就一并写进配置，
    // 面板拿同一份去带 Authorization；老 profile 没有密钥时保持原样，避免升级后一重启就 401。
    if !profile.controller_secret.trim().is_empty() {
        yaml.push_str(&format!("secret: \"{}\"\n", profile.controller_secret.trim()));
    }
    // mixed-port 只监听回环，同网段的设备默认走不到它。开 TUN 是唯一的「让局域网
    // 也能用」路径，但这里刻意不写 `auto-route`：一旦让内核自己接管整机路由，
    // 连到这台机器的远程管理连接也会被一起劫进代理，掉了就再也连不上。
    // 网卡建好之后，由 Landscape 的流量规则决定哪些流量进这张网卡。
    if profile.tun_enabled {
        // `dns-hijack: any:53` 跟着 TUN 一起开：局域网设备的 DNS 会被流量规则
        // 一起导进来，内核侧如果没人应答，这些查询会被当成普通流量送回网关，
        // 绕一圈后超时。实测症状是「IP 能通、域名全挂」。
        yaml.push_str(&format!(
            "tun:\n  enable: true\n  stack: gvisor\n  device: {MIHOMO_TUN_DEVICE}\n  auto-route: false\n  auto-detect-interface: false\n  dns-hijack:\n    - any:53\n",
        ));
        // DNS 只做「接管 + 转发」，不做「自己递归」：
        // 客户端在 TUN 里的 53 查询被 mihomo 接住后，原样转给 Landscape 自己的
        // 53（127.0.0.1:53）。这样解析结果、缓存、面板上的 DNS 记录全部仍然
        // 由 Landscape 产生，mihomo 只是换了一条路径把包送到同一个解析器。
        //
        // 不用 fake-ip：假地址会让客户端和面板看到 198.19.x.x，DNS 记录在面板
        // 上就没了；normal 模式下客户端拿到的是真实地址，语义与不开 TUN 时一致。
        yaml.push_str(&format!(
            "dns:\n  enable: true\n  listen: 127.0.0.1:{MIHOMO_DNS_PORT}\n  ipv6: false\n  enhanced-mode: normal\n  nameserver:\n    - {MIHOMO_DNS_UPSTREAM}\n",
        ));
    } else {
        yaml.push_str("tun:\n  enable: false\n");
        yaml.push_str("dns:\n  enable: false\n");
    }
    yaml.push_str(
        "sniffer:\n  enable: true\n  force-dns-mapping: true\n  parse-pure-ip: true\n  sniff:\n    HTTP:\n      ports: [80, 8080-8880]\n      override-destination: true\n    TLS:\n      ports: [443, 8443]\n    QUIC:\n      ports: [443]\n      override-destination: true\n",
    );

    // 订阅 provider 与导入配置里的 provider 合并为唯一的顶层 `proxy-providers`
    let mut providers = provider_block;
    providers.push_str(&imported_provider_body);
    if !providers.trim().is_empty() {
        yaml.push_str("proxy-providers:\n");
        yaml.push_str(&providers);
    }
    if !proxies_block.is_empty() {
        yaml.push_str(&proxies_block);
    }
    if !imported_proxies.is_empty() {
        if !proxies_block.is_empty() {
            warnings.push("同时提供了节点链接和上传配置，两份节点都会写入。".to_string());
        }
        yaml.push_str(&imported_proxies);
    }
    yaml.push_str(&groups);
    if !imported_rule_providers.is_empty() {
        yaml.push_str(&imported_rule_providers);
    }
    yaml.push_str("rules:\n");
    for rule in &rb.rules {
        yaml.push_str(&format!("  - {rule}\n"));
    }

    // 「能不能跑」看的是最终有没有节点，而不是用户是走订阅还是走导入件。
    // 早先只看 subscription，只导入配置的用户会一直被提示「补齐出口」。
    let ready = profile.is_ready() || proxy_count > 0;
    if !ready {
        warnings.push("补齐出口之后才能启用，否则所有流量会走兜底策略。".to_string());
    }

    CompileOutput {
        yaml,
        layers: rb.layers,
        overrides,
        warnings,
        rules: rb.rules,
        proxy_count,
        ready,
    }
}

/// 预设里出现的 `{ai}` 之类占位替换
fn expand(rule: &str) -> String {
    rule.replace("{ai}", AI_GROUP).replace("{media}", MEDIA_GROUP).replace("{}", PROXY_GROUP)
}

/// 把 YAML 顶层字段切成 (key, 原样正文)。
/// 只处理顶层缩进为 0 的键，正文包含其下所有缩进行。
pub(crate) fn split_top_level(raw: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for line in raw.lines() {
        let trimmed_end = line.trim_end();
        if trimmed_end.trim().is_empty() || trimmed_end.trim_start().starts_with('#') {
            if let Some(last) = out.last_mut()
                && !last.1.is_empty()
            {
                last.1.push('\n');
            }
            continue;
        }
        let is_top = !line.starts_with(' ') && !line.starts_with('\t') && !line.starts_with('-');
        if is_top && let Some((key, rest)) = trimmed_end.split_once(':') {
            let key = key.trim().to_string();
            let inline = rest.trim();
            let body = if inline.is_empty() { String::new() } else { format!("  {inline}\n") };
            out.push((key, body));
            continue;
        }
        if let Some(last) = out.last_mut() {
            last.1.push_str(trimmed_end);
            last.1.push('\n');
        }
    }
    out
}

/// 把一条导入规则里指向「Landscape 不存在的出口」的目标改写为自动选择组；
/// 目标本身合法（内置动作、Landscape 自己的三个组、导入里带过来的节点名）时返回 None。
pub(crate) fn remap_rule_target(rule: &str, imported_proxies: &[String]) -> Option<String> {
    let mut parts: Vec<&str> = rule.split(',').collect();
    // 常规规则是 `类型,匹配值,出口`；`MATCH,出口` 只有两段，出口落在下标 1 上。
    let target_idx = if parts.len() >= 3 {
        2
    } else if parts.len() == 2 && parts[0].trim().eq_ignore_ascii_case("MATCH") {
        1
    } else {
        return None;
    };
    let target = parts[target_idx].trim();
    let upper = target.to_ascii_uppercase();
    let builtin = matches!(
        upper.as_str(),
        "DIRECT" | "REJECT" | "REJECT-DROP" | "PASS" | "GLOBAL" | "COMPATIBLE"
    ) || matches!(target, PROXY_GROUP | MEDIA_GROUP | AI_GROUP)
        || imported_proxies.iter().any(|p| p == target);
    if builtin {
        return None;
    }
    parts[target_idx] = PROXY_GROUP;
    Some(parts.join(","))
}

/// 从 `proxies:` 正文里取节点名。
///
/// 必须同时认两种写法：`- name: 节点A`（手写常见）和
/// `- type: trojan` 换行后跟 `name: 节点A`（YAML 序列化后的常见形态）。
/// 早先只认前者，导入配置里的节点名一个都取不到，于是节点虽然写进了
/// `proxies:`，却从没被放进 `LAND-PROXY` 的 `proxies: []`，组里永远没有可用出口。
pub(crate) fn proxy_names(block: &str) -> Vec<String> {
    fn clean(v: &str) -> String {
        v.trim().trim_matches('"').trim_matches('\'').trim().to_string()
    }

    let mut names: Vec<String> = vec![];
    let mut current: Option<String> = None;

    for line in block.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        if let Some(rest) = t.strip_prefix("- ") {
            // 新条目：先把上一条收尾
            if let Some(name) = current.take()
                && !name.is_empty()
            {
                names.push(name);
            }
            current = Some(match rest.trim().strip_prefix("name:") {
                Some(v) => clean(v),
                None => String::new(),
            });
        } else if current.is_some()
            && let Some(v) = t.strip_prefix("name:")
        {
            current = Some(clean(v));
        }
    }
    if let Some(name) = current
        && !name.is_empty()
    {
        names.push(name);
    }
    names
}

/// 界面用的预览摘要：只回传分层与告警，不回传整份 YAML。
#[derive(Debug, Clone, Serialize)]
pub struct PreviewSummary {
    pub ready: bool,
    pub layers: Vec<Layer>,
    pub overrides: Vec<Override>,
    pub warnings: Vec<String>,
    pub total_rules: usize,
    pub proxy_count: usize,
    pub scene: SceneId,
    pub fallback: String,
}

pub fn preview(profile: &MihomoProfile) -> PreviewSummary {
    let out = compile_mihomo(profile);
    PreviewSummary {
        ready: out.ready,
        layers: out.layers,
        overrides: out.overrides,
        warnings: out.warnings,
        total_rules: out.rules.len(),
        proxy_count: out.proxy_count,
        scene: profile.scene,
        fallback: target_name(scene_def(profile.scene).fallback).to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{CustomRule, CustomRuleSet, FixId, RuleSetChoice};

    fn profile_with_provider() -> MihomoProfile {
        MihomoProfile {
            subscription: Subscription::Provider {
                url: "https://example.com/sub".into(),
                interval_hours: 12,
            },
            ..Default::default()
        }
    }

    #[test]
    fn baseline_always_safe() {
        let out = compile_mihomo(&profile_with_provider());
        assert!(out.yaml.contains("mixed-port: 7891"));
        assert!(out.yaml.contains("allow-lan: false"));
        assert!(out.yaml.contains("bind-address: 127.0.0.1"));
        assert!(out.yaml.contains("tun:\n  enable: false"));
        assert!(out.yaml.contains("dns:\n  enable: false"));
        assert!(out.yaml.contains("external-controller: 127.0.0.1:9095"));
        assert!(!out.yaml.contains("0.0.0.0:9090"));
    }

    #[test]
    fn tun_is_off_by_default_and_never_hijacks_routes() {
        let out = compile_mihomo(&profile_with_provider());
        assert!(out.yaml.contains("tun:\n  enable: false"));

        let p = MihomoProfile { tun_enabled: true, ..profile_with_provider() };
        let out = compile_mihomo(&p);
        assert!(out.yaml.contains("tun:\n  enable: true"));
        assert!(out.yaml.contains("device: mihomo-tun"));
        // auto-route 会让内核接管整机路由，远程连接会一起被劫走，必须保持关闭。
        assert!(out.yaml.contains("auto-route: false"));
    }

    #[test]
    fn controller_secret_is_written_only_when_set() {
        // 没密钥就不写：老 profile 升级后配置保持原样，不会因为少了密钥连不上。
        let out = compile_mihomo(&profile_with_provider());
        assert!(!out.yaml.contains("secret:"));

        let p = MihomoProfile {
            controller_secret: "abc123".into(),
            ..profile_with_provider()
        };
        let out = compile_mihomo(&p);
        assert!(out.yaml.contains("secret: \"abc123\""));
    }

    #[test]
    fn smart_scene_ends_with_proxy_match() {
        let out = compile_mihomo(&profile_with_provider());
        assert_eq!(out.rules.last().unwrap(), "MATCH,LAND-PROXY");
        assert!(out.rules.iter().any(|r| r == "GEOSITE,cn,DIRECT"));
    }

    #[test]
    fn direct_scene_falls_back_to_direct() {
        let p = MihomoProfile { scene: SceneId::Direct, ..profile_with_provider() };
        let out = compile_mihomo(&p);
        assert_eq!(out.rules.last().unwrap(), "MATCH,DIRECT");
    }

    #[test]
    fn fixes_are_before_scene_rules() {
        let p = MihomoProfile {
            fixes: vec![FixId::OnedriveSync],
            ..profile_with_provider()
        };
        let out = compile_mihomo(&p);
        let fix_idx =
            out.rules.iter().position(|r| r == "DOMAIN-SUFFIX,onedrive.live.com,DIRECT").unwrap();
        let scene_idx = out.rules.iter().position(|r| r == "GEOSITE,cn,DIRECT").unwrap();
        assert!(fix_idx < scene_idx);
    }

    #[test]
    fn rule_set_target_can_be_overridden() {
        let p = MihomoProfile {
            rule_sets: vec![RuleSetChoice {
                id: "netflix".into(),
                target: Some(PolicyTarget::Proxy),
            }],
            ..profile_with_provider()
        };
        let out = compile_mihomo(&p);
        assert!(out.rules.iter().any(|r| r == "GEOSITE,netflix,LAND-PROXY"));
    }

    #[test]
    fn imported_config_strips_unsafe_parts() {
        let raw = "tun:\n  enable: true\nport: 7890\nexternal-controller: 0.0.0.0:9090\nproxies:\n  - name: \"节点1\"\n    type: ss\n    server: 1.2.3.4\n    port: 8388\n    cipher: aes-256-gcm\n    password: pass\nrules:\n  - DOMAIN-SUFFIX,example.com,DIRECT\n";
        let p = MihomoProfile {
            imports: vec![crate::model::ImportedConfig {
                id: "c1".into(),
                source_name: "mine.yaml".into(),
                raw: raw.into(),
                imported_at: 0,
                source: "upload".into(),
                schema: 1,
                overwrite_count: 0,
            }],
            active_import: Some("c1".into()),
            ..profile_with_provider()
        };
        let out = compile_mihomo(&p);
        assert!(out.overrides.iter().any(|o| o.field == "tun"));
        assert!(out.overrides.iter().any(|o| o.field == "port"));
        assert!(out.yaml.contains("tun:\n  enable: false"));
        assert!(!out.yaml.contains("0.0.0.0:9090"));
        assert!(out.yaml.contains("节点1"));
        assert!(out.rules.iter().any(|r| r == "DOMAIN-SUFFIX,example.com,DIRECT"));
    }

    #[test]
    fn imported_rules_aiming_at_missing_groups_fall_back_to_auto() {
        // 用户配置自带 proxy-groups（PROXY / 媒体组），而 Landscape 按设计会替换掉这些组，
        // 规则里的目标必须兜底到自动选择组，否则 mihomo 整份配置启动失败。
        let raw = "proxy-groups:\n  - name: PROXY\n    type: select\n    proxies: [DIRECT]\nrules:\n  - DOMAIN-SUFFIX,github.com,PROXY\n  - DOMAIN-SUFFIX,openai.com,AI\n  - DOMAIN-SUFFIX,keep.example,DIRECT\n  - MATCH,PROXY\n";
        let p = MihomoProfile {
            imports: vec![crate::model::ImportedConfig {
                id: "c1".into(),
                source_name: "mine.yaml".into(),
                raw: raw.into(),
                imported_at: 0,
                source: "upload".into(),
                schema: 1,
                overwrite_count: 0,
            }],
            active_import: Some("c1".into()),
            ..profile_with_provider()
        };
        let out = compile_mihomo(&p);
        assert!(out.rules.iter().any(|r| r == "DOMAIN-SUFFIX,github.com,LAND-PROXY"));
        assert!(out.rules.iter().any(|r| r == "DOMAIN-SUFFIX,openai.com,LAND-PROXY"));
        assert!(out.rules.iter().any(|r| r == "DOMAIN-SUFFIX,keep.example,DIRECT"));
        assert!(out.rules.iter().any(|r| r == "MATCH,LAND-PROXY"));
        assert!(!out.rules.iter().any(|r| r.contains(",PROXY")));
        assert!(out.warnings.iter().any(|w| w.contains("自动选择组")));
    }

    #[test]
    fn only_one_match_rule_survives_and_stays_last() {
        // 导入件自带一条 MATCH，后面还跟着规则：那条规则原本永远不会命中。
        // 编译后只留一条兜底、放在最后，被挡住的规则重新生效。
        let raw = "rules:\n  - MATCH,DIRECT\n  - DOMAIN-SUFFIX,after.example,DIRECT\n";
        let p = MihomoProfile {
            imports: vec![crate::model::ImportedConfig {
                id: "c1".into(),
                source_name: "mine.yaml".into(),
                raw: raw.into(),
                imported_at: 0,
                source: "upload".into(),
                schema: 1,
                overwrite_count: 0,
            }],
            active_import: Some("c1".into()),
            ..profile_with_provider()
        };
        let out = compile_mihomo(&p);
        assert_eq!(out.rules.iter().filter(|r| r.starts_with("MATCH,")).count(), 1);
        assert_eq!(out.rules.last().unwrap(), "MATCH,DIRECT");
        assert!(out.rules.iter().any(|r| r == "DOMAIN-SUFFIX,after.example,DIRECT"));
    }

    #[test]
    fn media_and_ai_groups_only_when_referenced() {
        // 没有规则指向的组不要写进配置：它只是界面上一个永远不分流的出口。
        let out = compile_mihomo(&profile_with_provider());
        assert!(!out.yaml.contains("name: LAND-MEDIA"));
        assert!(!out.yaml.contains("name: LAND-AI"));

        let p = MihomoProfile {
            rule_sets: vec![RuleSetChoice { id: "youtube".into(), target: None }],
            ..profile_with_provider()
        };
        let out = compile_mihomo(&p);
        assert!(out.yaml.contains("name: LAND-MEDIA"));
        assert!(out.rules.iter().any(|r| r == "GEOSITE,youtube,LAND-MEDIA"));
    }

    #[test]
    fn switching_active_import_switches_compiled_config() {
        let a = "rules:\n  - DOMAIN-SUFFIX,one.example,DIRECT\n";
        let b = "rules:\n  - DOMAIN-SUFFIX,two.example,DIRECT\n";
        let mut p = MihomoProfile {
            imports: vec![
                crate::model::ImportedConfig {
                    id: "a".into(),
                    source_name: "a.yaml".into(),
                    raw: a.into(),
                    imported_at: 0,
                    source: "upload".into(),
                    schema: 1,
                    overwrite_count: 0,
                },
                crate::model::ImportedConfig {
                    id: "b".into(),
                    source_name: "b.yaml".into(),
                    raw: b.into(),
                    imported_at: 0,
                    source: "upload".into(),
                    schema: 1,
                    overwrite_count: 0,
                },
            ],
            active_import: Some("a".into()),
            ..profile_with_provider()
        };
        let first = compile_mihomo(&p);
        assert!(first.rules.iter().any(|r| r == "DOMAIN-SUFFIX,one.example,DIRECT"));
        assert!(!first.rules.iter().any(|r| r == "DOMAIN-SUFFIX,two.example,DIRECT"));

        p.active_import = Some("b".into());
        let second = compile_mihomo(&p);
        assert!(second.rules.iter().any(|r| r == "DOMAIN-SUFFIX,two.example,DIRECT"));
        assert!(!second.rules.iter().any(|r| r == "DOMAIN-SUFFIX,one.example,DIRECT"));
    }

    #[test]
    fn legacy_single_import_still_compiles() {
        let p = MihomoProfile {
            imported: Some(crate::model::ImportedConfig {
                id: String::new(),
                source_name: "old.yaml".into(),
                raw: "rules:\n  - DOMAIN-SUFFIX,legacy.example,DIRECT\n".into(),
                imported_at: 0,
                source: String::new(),
                schema: 0,
                overwrite_count: 0,
            }),
            ..profile_with_provider()
        };
        let out = compile_mihomo(&p);
        assert!(out.rules.iter().any(|r| r == "DOMAIN-SUFFIX,legacy.example,DIRECT"));
    }

    #[test]
    fn pack_target_applies_to_rules_without_own_target() {
        let p = MihomoProfile {
            custom_rule_sets: vec![CustomRuleSet {
                name: "Mediafire".into(),
                enabled: true,
                target: Some(PolicyTarget::Direct),
                rules: vec![
                    CustomRule {
                        kind: CustomRuleKind::DomainSuffix,
                        value: "mediafire.com".into(),
                        target: None,
                        no_resolve: false,
                    },
                    CustomRule {
                        kind: CustomRuleKind::IpCidr,
                        value: "104.16.0.0/16".into(),
                        target: None,
                        no_resolve: true,
                    },
                    CustomRule {
                        kind: CustomRuleKind::IpCidr,
                        value: "199.91.0.0/16".into(),
                        target: Some(PolicyTarget::Reject),
                        no_resolve: false,
                    },
                ],
            }],
            ..profile_with_provider()
        };
        let out = compile_mihomo(&p);
        assert!(out.rules.iter().any(|r| r == "DOMAIN-SUFFIX,mediafire.com,DIRECT"));
        assert!(out.rules.iter().any(|r| r == "IP-CIDR,104.16.0.0/16,DIRECT,no-resolve"));
        // 单条显式目标优先于包级
        assert!(out.rules.iter().any(|r| r == "IP-CIDR,199.91.0.0/16,REJECT"));
    }

    #[test]
    fn custom_rules_respect_order_and_target() {
        let p = MihomoProfile {
            custom_rule_sets: vec![CustomRuleSet {
                name: "公司内网".into(),
                enabled: true,
                target: None,
                rules: vec![CustomRule {
                    kind: CustomRuleKind::IpCidr,
                    value: "10.10.0.0/16".into(),
                    target: Some(PolicyTarget::Direct),
                    no_resolve: true,
                }],
            }],
            ..profile_with_provider()
        };
        let out = compile_mihomo(&p);
        assert!(out.rules.iter().any(|r| r == "IP-CIDR,10.10.0.0/16,DIRECT,no-resolve"));
    }

    #[test]
    fn node_links_compile_into_proxies() {
        let p = MihomoProfile {
            subscription: Subscription::Nodes {
                links: vec!["trojan://pass@example.com:443?sni=example.com#节点A".into()],
            },
            ..Default::default()
        };
        let out = compile_mihomo(&p);
        assert!(out.yaml.contains("type: trojan"));
        assert!(out.yaml.contains("proxies: [节点A]"));
        assert_eq!(out.proxy_count, 1);
    }

    #[test]
    fn ready_requires_an_egress() {
        let out = compile_mihomo(&MihomoProfile::default());
        assert!(!out.ready);
        assert!(out.yaml.contains("proxies: [DIRECT]"));
    }

    #[test]
    fn duplicate_rules_are_collapsed() {
        let p = MihomoProfile {
            fixes: vec![FixId::LanAccess],
            ..profile_with_provider()
        };
        let out = compile_mihomo(&p);
        let hits =
            out.rules.iter().filter(|r| *r == "IP-CIDR,192.168.0.0/16,DIRECT,no-resolve").count();
        assert_eq!(hits, 1);
    }

    /// 订阅选了但 url 没填，不能当成「有订阅」：否则 provider 块照样生成，
    /// mihomo 每 90 秒拉一次空地址，而导入进来的节点被挤出策略组。
    #[test]
    fn empty_provider_url_is_not_a_provider() {
        let p = MihomoProfile {
            subscription: Subscription::Provider { url: "   ".into(), interval_hours: 12 },
            ..profile_with_imported_proxies()
        };
        let out = compile_mihomo(&p);
        assert!(!out.yaml.contains("proxy-providers:"), "空订阅不该生成 provider 块");
        assert!(
            out.yaml.contains("proxies: [进口节点A]"),
            "导入的节点必须仍然在策略组里：\n{}",
            out.yaml
        );
    }

    /// 订阅 + 导入配置各带一个 proxy-providers 时，只能输出一个顶层键。
    /// 重复的顶层 key 会让 mihomo fatal 退出（line N: mapping key already defined），
    /// 随后 systemd 3 秒一次无限重启。
    #[test]
    fn proxy_providers_never_duplicate_at_top_level() {
        let mut p = profile_with_provider();
        p.imports = vec![crate::model::ImportedConfig {
            id: "cfg-1".into(),
            source_name: "own.yaml".into(),
            raw: "proxy-providers:\n  own-sub:\n    type: http\n    url: \"https://example.com/sub\"\n    path: ./providers/own.yaml\n".into(),
            imported_at: 0,
            source: "upload".into(),
            schema: 1,
            overwrite_count: 0,
        }];
        let out = compile_mihomo(&p);
        let top = out.yaml.lines().filter(|l| l.trim_end() == "proxy-providers:").count();
        assert_eq!(top, 1, "顶层 proxy-providers 只能出现一次：\n{}", out.yaml);
        assert!(out.yaml.contains("  own-sub:"), "导入的 provider 要合并进同一个块");
        assert!(out.yaml.contains(&format!("  {PROVIDER_NAME}:")), "自带的订阅也还在");
    }

    /// 同名的导入 provider 会与自带订阅撞 key，此时跳过并给出告警。
    #[test]
    fn imported_provider_with_same_name_is_skipped() {
        let mut p = profile_with_provider();
        p.imports = vec![crate::model::ImportedConfig {
            id: "cfg-2".into(),
            source_name: "own.yaml".into(),
            raw: format!(
                "proxy-providers:\n  {PROVIDER_NAME}:\n    type: http\n    url: \"https://x/y\"\n"
            ),
            imported_at: 0,
            source: "upload".into(),
            schema: 1,
            overwrite_count: 0,
        }];
        let out = compile_mihomo(&p);
        assert_eq!(
            out.yaml.lines().filter(|l| l.contains(&format!("{PROVIDER_NAME}:"))).count(),
            1,
            "同名 provider 不能出现两次"
        );
        assert!(out.warnings.iter().any(|w| w.contains("同名")));
    }

    fn profile_with_imported_proxies() -> MihomoProfile {
        MihomoProfile {
            imports: vec![crate::model::ImportedConfig {
                id: "cfg-x".into(),
                source_name: "own.yaml".into(),
                raw: "proxies:\n  - name: 进口节点A\n    type: trojan\n    server: a.example.com\n    port: 443\n    password: p\n".into(),
                imported_at: 0,
                source: "upload".into(),
                schema: 1,
                overwrite_count: 0,
            }],
            ..Default::default()
        }
    }

    /// 序列化出来的写法是「先 type 再 name」，节点名照样要取到，
    /// 否则节点进了 proxies 却进不了策略组（真机踩过：组里只剩 DIRECT）。
    #[test]
    fn proxy_names_read_multiline_items() {
        let block = "    - client-fingerprint: chrome\n      name: vless-tcp-reality-abc\n      port: 33310\n    - type: trojan\n      name: \"trojan-b\"\n      port: 443\n";
        assert_eq!(proxy_names(block), vec!["vless-tcp-reality-abc", "trojan-b"]);
    }

    /// 导入件用多行写法时，编译结果里策略组必须引用到这些节点。
    #[test]
    fn multi_line_imported_proxies_reach_the_group() {
        let mut p = profile_with_imported_proxies();
        p.imports[0].raw = "proxies:\n    - client-fingerprint: chrome\n      name: 多行节点\n      type: vless\n      server: a.example.com\n      port: 443\n".into();
        let out = compile_mihomo(&p);
        assert_eq!(out.proxy_count, 1, "节点数要统计到");
        assert!(
            out.yaml.contains("proxies: [多行节点]"),
            "节点必须出现在 LAND-PROXY 的成员里：\n{}",
            out.yaml
        );
        assert!(out.ready, "有节点就算具备启用条件，不该再提示补齐出口");
    }
}
