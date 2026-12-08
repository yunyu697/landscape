//! sing-box 配置编译。
//!
//! 和 mihomo 共用同一份分层模型（场景 / 规则集 / 修复项 / 自定义规则），
//! 差别只在输出格式和运行时口径：
//! - 默认只开一个 mixed 入站，监听 127.0.0.1，流量由 Landscape 送进来；
//! - `tun_enabled` 打开时再建 `singbox-tun`，地址 `198.19.0.1/30`；
//!   不接管本机路由（`auto_route=false`），只作为 scope 的备出口；
//! - 规则统一走 selector / urltest 组，节点来自节点链接或已导入的 JSON。

use std::collections::BTreeSet;

use serde::Serialize;
use serde_json::{Value, json};

use crate::compile::Layer;
use crate::link::parse_link;
use crate::model::{CustomRuleKind, MihomoProfile, PolicyTarget, RuleSetChoice, Subscription};
use crate::presets::{fix_def, rule_set_def, scene_def};
use crate::rule::{Matcher, PRIVATE_CIDRS, PRIVATE_CIDRS6, parse_rule};

pub const SB_PROXY: &str = "LAND-PROXY";
pub const SB_AUTO: &str = "LAND-AUTO";
pub const SB_MEDIA: &str = "LAND-MEDIA";
pub const SB_AI: &str = "LAND-AI";
pub const SB_MIXED_PORT: u16 = 7892;
/// 备出口 TUN 的网卡名与地址。地址段与 mihomo 的 `198.18.0.1/30` 分开，
/// 两张 TUN 同时存在时不会互相覆盖。
///
/// 命名规则 `<应用>-tun`：一眼能看出这张网卡属于 sing-box，且在 15 字节
/// 以内（内核 `IFNAMSIZ`）。与 `landscape_common::wan_link::SINGBOX_TUN_IFACE`
/// 一致，由 landscape-webserver 单测跨 crate 核对。
pub const SB_TUN_IFACE: &str = "singbox-tun";
pub const SB_TUN_ADDR: &str = "198.19.0.1/30";
/// 控制器端口与 mihomo 的 9095 分开：两个内核可以同时装、同时跑，端口撞了
/// 后装的那个会起不来，而且面板会把快照读成另一颗内核的。
pub const SB_CTRL_PORT: u16 = 9096;
/// 备出口的 DNS 入口。sing-box 1.12 起没有 `dns` 入站类型，对外提供 DNS
/// 只能用 `direct` 入站把报文改写到上游：这里监听回环 1054，改写到
/// `dns_upstream`（Landscape 自己的 DNS，`127.0.0.1:53`）。
///
/// 只监听回环：LAN 侧的 DNS 仍由 Landscape 的 DNS 服务回答，这条入口是给
/// 应用内部与接线健康探测用的，不对 LAN 暴露。
pub const SB_DNS_PORT: u16 = 1054;
pub const SB_DNS_TAG: &str = "land-dns";
pub const SB_DNS_TCP_TAG: &str = "land-dns-tcp";
pub const SB_DNS_UPSTREAM: &str = "127.0.0.1";
pub const SB_DNS_UPSTREAM_PORT: u16 = 53;
/// 改写目标（`host:port`）。能力清单只暴露这一个字符串，避免文档再抄一遍。
pub const SB_DNS_UPSTREAM_ADDR: &str = "127.0.0.1:53";

/// 这些 tag 是编译产物自己占用的出口名。用户节点或导入配置如果同名，
/// 直接拼进 `outbounds` 会让 sing-box 在 decode 阶段报 duplicate tag。
const RESERVED_TAGS: [&str; 6] = ["direct", "block", SB_PROXY, SB_AUTO, SB_MEDIA, SB_AI];

fn unique_tag(base: &str, used: &mut BTreeSet<String>) -> String {
    let base = base.trim();
    let base = if base.is_empty() { "node" } else { base };
    if used.insert(base.to_string()) {
        return base.to_string();
    }
    let mut n = 2usize;
    loop {
        let candidate = format!("{base}-{n}");
        if used.insert(candidate.clone()) {
            return candidate;
        }
        n += 1;
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct SingBoxOutput {
    pub json: String,
    pub layers: Vec<Layer>,
    pub warnings: Vec<String>,
    pub rules: Vec<String>,
    pub proxy_count: usize,
    pub ready: bool,
    /// 本次配置用到的远程规则集（tag, url）。后端在落盘前把它们预下载到
    /// `rule-sets/<tag>.srs`，编译产物只引用本地路径——内核启动不再依赖外网。
    pub rule_sets: Vec<(String, String)>,
}

fn tag(t: PolicyTarget) -> &'static str {
    match t {
        PolicyTarget::Direct => "direct",
        PolicyTarget::Reject => "block",
        PolicyTarget::Media => SB_MEDIA,
        PolicyTarget::Ai => SB_AI,
        _ => SB_PROXY,
    }
}

/// sing-box 需要一个「域名 → 规则集」的引用表
struct RuleSets {
    used: Vec<(String, String)>, // (tag, url)
}

impl RuleSets {
    fn new() -> Self {
        Self { used: vec![] }
    }

    fn geosite(&mut self, name: &str) -> String {
        let tag = format!("geosite-{}", name.to_ascii_lowercase());
        if !self.used.iter().any(|(t, _)| t == &tag) {
            self.used.push((
                tag.clone(),
                format!(
                    "https://raw.githubusercontent.com/SagerNet/sing-geosite/rule-set/{tag}.srs"
                ),
            ));
        }
        tag
    }

    fn geoip(&mut self, name: &str) -> String {
        let tag = format!("geoip-{}", name.to_ascii_lowercase());
        if !self.used.iter().any(|(t, _)| t == &tag) {
            self.used.push((
                tag.clone(),
                format!("https://raw.githubusercontent.com/SagerNet/sing-geoip/rule-set/{tag}.srs"),
            ));
        }
        tag
    }

    fn to_json(&self) -> Value {
        // sing-box 1.14 的 route.rule_set 是数组（每项自带 tag），不是以 tag 为键的
        // 对象；写成对象内核会在 decode 阶段直接 FATAL，连启动都到不了。
        //
        // 路径相对 systemd 的 WorkingDirectory（应用目录）。文件由后端保存配置时
        // 预下载：内核首次启动不再先连 GitHub，避免「默认出站是代理 → 下载被代理
        // 拖死 → 启动 FATAL」的自举死锁，也不依赖已弃用的 download_detour。
        let list: Vec<Value> = self
            .used
            .iter()
            .map(|(tag, _)| {
                json!({
                    "type": "local",
                    "tag": tag,
                    "format": "binary",
                    "path": format!("rule-sets/{tag}.srs"),
                })
            })
            .collect();
        Value::Array(list)
    }
}

/// 把一条中立规则渲染成 sing-box route rule。
fn render(matcher: &Matcher, target: &str, sets: &mut RuleSets) -> Value {
    let mut rule = serde_json::Map::new();
    match matcher {
        Matcher::Geosite(n) if n.eq_ignore_ascii_case("private") => {
            rule.insert("ip_is_private".into(), true.into());
        }
        Matcher::Geosite(n) => {
            let t = sets.geosite(n);
            rule.insert("rule_set".into(), json!([t]));
        }
        Matcher::Geoip(n) if n.eq_ignore_ascii_case("private") => {
            rule.insert("ip_is_private".into(), true.into());
        }
        Matcher::Geoip(n) if n.eq_ignore_ascii_case("cn") => {
            let t = sets.geoip("cn");
            rule.insert("rule_set".into(), json!([t]));
        }
        Matcher::Geoip(n) => {
            let t = sets.geoip(n);
            rule.insert("rule_set".into(), json!([t]));
        }
        Matcher::Domain(v) => {
            rule.insert("domain".into(), json!([v]));
        }
        Matcher::DomainSuffix(v) => {
            rule.insert("domain_suffix".into(), json!([v]));
        }
        Matcher::DomainKeyword(v) => {
            rule.insert("domain_keyword".into(), json!([v]));
        }
        Matcher::IpCidr(v) | Matcher::IpCidr6(v) => {
            rule.insert("ip_cidr".into(), json!([v]));
        }
    }
    rule.insert("outbound".into(), target.into());
    Value::Object(rule)
}

pub fn compile_singbox(profile: &MihomoProfile) -> SingBoxOutput {
    let mut warnings = vec![];
    let mut outbounds: Vec<Value> = vec![];
    let mut node_tags: Vec<String> = vec![];
    let mut used_tags: BTreeSet<String> = RESERVED_TAGS.iter().map(|t| t.to_string()).collect();

    match &profile.subscription {
        Subscription::Provider { .. } => {
            warnings.push(
                "sing-box 不能直接读取 Clash 订阅，请改用节点链接或导入 JSON 配置。".to_string(),
            );
        }
        Subscription::Nodes { links } => {
            for link in links {
                if link.trim().is_empty() {
                    continue;
                }
                match parse_link(link) {
                    Ok(node) => {
                        let original = if node.name.trim().is_empty() {
                            "未命名节点".to_string()
                        } else {
                            node.name.trim().to_string()
                        };
                        let tag = unique_tag(&original, &mut used_tags);
                        if tag != original {
                            warnings.push(format!(
                                "节点「{original}」与内置或已有名称冲突，已重命名为「{tag}」。"
                            ));
                        }
                        let mut out = node.to_singbox_outbound();
                        out["tag"] = json!(tag);
                        node_tags.push(tag);
                        outbounds.push(out);
                    }
                    Err(err) => warnings.push(format!("有一条节点链接被跳过：{err}")),
                }
            }
        }
        Subscription::None => {}
    }

    // 导入的 JSON 配置：只取非内置的 outbounds。先整体预检再落盘，
    // 避免只跳过冲突的那一条、其余 outbound 还 detour 到它，留下半份坏配置。
    if let Some(imported) = profile.active_imported() {
        match serde_json::from_str::<Value>(&imported.raw) {
            Ok(v) => {
                if let Some(list) = v.get("outbounds").and_then(|o| o.as_array()) {
                    let mut pending: Vec<Value> = vec![];
                    let mut pending_tags: BTreeSet<String> = BTreeSet::new();
                    let mut conflict: Option<String> = None;
                    for item in list {
                        let ty = item.get("type").and_then(|t| t.as_str()).unwrap_or("");
                        if matches!(ty, "selector" | "urltest" | "direct" | "block" | "dns") {
                            continue;
                        }
                        let Some(t) = item
                            .get("tag")
                            .and_then(|t| t.as_str())
                            .map(str::trim)
                            .filter(|t| !t.is_empty())
                        else {
                            conflict = Some(
                                "导入配置里有 outbound 缺少 tag，整份导入已跳过。".to_string(),
                            );
                            break;
                        };
                        if used_tags.contains(t) || pending_tags.contains(t) {
                            conflict = Some(format!(
                                "导入配置的 outbound「{t}」与内置或已有名称冲突，整份导入已跳过。"
                            ));
                            break;
                        }
                        pending_tags.insert(t.to_string());
                        pending.push(item.clone());
                    }
                    if let Some(reason) = conflict {
                        warnings.push(reason);
                    } else {
                        for item in pending {
                            let t = item["tag"].as_str().unwrap_or("").trim().to_string();
                            if t.is_empty() {
                                continue;
                            }
                            used_tags.insert(t.clone());
                            node_tags.push(t);
                            outbounds.push(item);
                        }
                    }
                }
            }
            Err(_) => warnings
                .push("上传的配置不是 sing-box 的 JSON 格式，已忽略；只接受 JSON。".to_string()),
        }
    }

    // ---- 规则分层 ----
    let mut layers: Vec<Layer> = vec![];
    let mut raw_rules: Vec<String> = vec![];
    let push_layer =
        |name: &str, items: Vec<String>, raw: &mut Vec<String>, layers: &mut Vec<Layer>| {
            let before = raw.len();
            for item in items {
                let item = item.trim().to_string();
                if item.is_empty() || raw.iter().any(|r| r == &item) {
                    continue;
                }
                raw.push(item);
            }
            layers.push(Layer { name: name.to_string(), count: raw.len() - before });
        };

    let mut baseline = vec!["GEOSITE,private,DIRECT".to_string()];
    for c in PRIVATE_CIDRS {
        baseline.push(format!("IP-CIDR,{c},DIRECT,no-resolve"));
    }
    for c in PRIVATE_CIDRS6 {
        baseline.push(format!("IP-CIDR6,{c},DIRECT,no-resolve"));
    }
    baseline.push("DOMAIN-SUFFIX,local,DIRECT".to_string());
    push_layer("局域网与保留地址", baseline, &mut raw_rules, &mut layers);

    let mut fix_rules = vec![];
    for fix in &profile.fixes {
        if let Some(def) = fix_def(*fix) {
            for r in def.rules {
                fix_rules.push(expand(r));
            }
        }
    }
    push_layer("问题修复", fix_rules, &mut raw_rules, &mut layers);

    let scene = scene_def(profile.scene);
    push_layer(
        scene.name_zh,
        scene.rules.iter().map(|r| expand(r)).collect(),
        &mut raw_rules,
        &mut layers,
    );

    let mut set_rules = vec![];
    for RuleSetChoice { id, target } in &profile.rule_sets {
        match rule_set_def(id) {
            Some(def) => {
                let t = target.unwrap_or(def.default_target);
                for r in def.rules {
                    set_rules.push(r.replace("{}", tag(t)));
                }
            }
            None => warnings.push(format!("未知的规则集：{id}")),
        }
    }
    push_layer("规则集", set_rules, &mut raw_rules, &mut layers);

    let mut custom_rules = vec![];
    for set in &profile.custom_rule_sets {
        if !set.enabled {
            continue;
        }
        let set_target = set.target.unwrap_or(PolicyTarget::Auto);
        for rule in &set.rules {
            if rule.value.trim().is_empty() {
                continue;
            }
            let ty = match rule.kind {
                CustomRuleKind::Domain => "DOMAIN",
                CustomRuleKind::DomainSuffix => "DOMAIN-SUFFIX",
                CustomRuleKind::DomainKeyword => "DOMAIN-KEYWORD",
                CustomRuleKind::IpCidr => "IP-CIDR",
                CustomRuleKind::Geosite => "GEOSITE",
                CustomRuleKind::Geoip => "GEOIP",
            };
            let target = rule.target.unwrap_or(set_target);
            custom_rules.push(format!("{ty},{},{}", rule.value.trim(), tag(target)));
        }
    }
    push_layer("自定义规则", custom_rules, &mut raw_rules, &mut layers);

    let fallback = tag(scene.fallback);
    push_layer("兜底", vec![format!("MATCH,{fallback}")], &mut raw_rules, &mut layers);

    // ---- 渲染 ----
    let mut sets = RuleSets::new();
    let mut route_rules: Vec<Value> = vec![];
    for line in &raw_rules {
        if line.starts_with("MATCH,") {
            continue;
        }
        match parse_rule(line) {
            Some(rule) => {
                route_rules.push(render(&rule.matcher, tag(rule.target), &mut sets));
            }
            None => warnings.push(format!("规则未能转换：{line}")),
        }
    }

    // 兜底单独处理（sing-box 用 route.final）
    let final_out = fallback;

    // DNS 入口的报文必须走 direct，不能被用户规则或兜底送进代理：否则本机
    // 解析域名会绕一圈出口，节点挂掉时连自己的 DNS 都解析不出来。
    route_rules.insert(0, json!({"inbound": [SB_DNS_TAG, SB_DNS_TCP_TAG], "outbound": "direct"}));

    let mut all_outbounds: Vec<Value> = vec![json!({
        "type": "selector",
        "tag": SB_PROXY,
        "outbounds": [SB_AUTO, "direct"],
        "default": SB_AUTO,
    })];
    all_outbounds.push(json!({
        "type": "urltest",
        "tag": SB_AUTO,
        // 没有代理节点时不能回落 direct：那等于用户以为没生效、流量却已经从本机直出。
        // 用 block 兜住默认路径；用户仍可在策略组里手动选 direct。
        "outbounds": if node_tags.is_empty() { vec!["block".to_string()] } else { node_tags.clone() },
        "url": "http://www.gstatic.com/generate_204",
        "interval": "5m",
    }));
    for g in [SB_MEDIA, SB_AI] {
        all_outbounds.push(json!({
            "type": "selector",
            "tag": g,
            "outbounds": [SB_PROXY, "direct"],
            "default": SB_PROXY,
        }));
    }
    all_outbounds.push(json!({"type": "direct", "tag": "direct"}));
    all_outbounds.push(json!({"type": "block", "tag": "block"}));
    all_outbounds.extend(outbounds);

    let mut inbounds = vec![json!({
        "type": "mixed",
        "tag": "land-in",
        "listen": "127.0.0.1",
        "listen_port": SB_MIXED_PORT,
    })];
    // DNS 入口。`override_address/override_port` 让这个入站的报文改投
    // `dns_upstream`，等价于一个只对本机开放的 DNS 前置。
    //
    // `network` 必须显式写：direct 入站留空时 UDP/TCP 都不监听（220 实测
    // 1.14.8，`check` 仍然通过，但 `run` 起来端口是空的）。UDP 与 TCP 各建
    // 一个入站、共用 1054，和 mihomo 的 1053 一样同时支持两种传输。
    for (tag, network) in [(SB_DNS_TAG, "udp"), (SB_DNS_TCP_TAG, "tcp")] {
        inbounds.push(json!({
            "type": "direct",
            "tag": tag,
            "listen": "127.0.0.1",
            "listen_port": SB_DNS_PORT,
            "network": network,
            "override_address": SB_DNS_UPSTREAM,
            "override_port": SB_DNS_UPSTREAM_PORT,
        }));
    }
    if profile.tun_enabled {
        // `auto_route=false` 是硬约束：让内核自己接管整机路由会把远程管理
        // 连接一起劫进代理。TUN 只作为 Landscape 流量规则的一个出口。
        // `stack=system` 让 sing-box 用内核协议栈收发，避免 gvisor 在
        // 198.19.0.0/30 的小网段上做额外 NAT。
        inbounds.push(json!({
            "type": "tun",
            "tag": "land-tun",
            "interface_name": SB_TUN_IFACE,
            "address": [SB_TUN_ADDR],
            "mtu": 1500,
            "auto_route": false,
            "strict_route": false,
            "stack": "system",
        }));
    }

    let mut config = json!({
        "log": {"level": "warn", "timestamp": true},
        "inbounds": inbounds,
        "outbounds": all_outbounds,
        "route": {
            "rules": route_rules,
            "final": final_out,
            "auto_detect_interface": false,
        },
    });
    if !sets.used.is_empty() {
        config["route"]["rule_set"] = sets.to_json();
    }

    // 运行态页（insight）全靠 clash_api 读。控制器只听回环，端口与 mihomo 分开；
    // 密钥跟着 profile 走，没设就不带 secret，面板读配置时按同一路径取。
    let secret = profile.controller_secret.trim();
    config["experimental"] = if secret.is_empty() {
        json!({"clash_api": {"external_controller": format!("127.0.0.1:{SB_CTRL_PORT}")}})
    } else {
        json!({"clash_api": {
            "external_controller": format!("127.0.0.1:{SB_CTRL_PORT}"),
            "secret": secret,
        }})
    };

    let ready = !node_tags.is_empty();
    if !ready {
        warnings.push("还没有可用的节点，sing-box 默认不会转发任何流量。".to_string());
    }

    SingBoxOutput {
        json: serde_json::to_string_pretty(&config).unwrap_or_default(),
        layers,
        warnings,
        rules: raw_rules,
        proxy_count: node_tags.len(),
        ready,
        rule_sets: sets.used.clone(),
    }
}

fn expand(rule: &str) -> String {
    rule.replace("{ai}", SB_AI).replace("{media}", SB_MEDIA).replace("{}", SB_PROXY)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p() -> MihomoProfile {
        MihomoProfile {
            subscription: Subscription::Nodes {
                links: vec!["trojan://pass@example.com:443?sni=example.com#节点A".into()],
            },
            ..Default::default()
        }
    }

    #[test]
    fn inbounds_never_expose_lan() {
        let out = compile_singbox(&p());
        let v: Value = serde_json::from_str(&out.json).unwrap();
        assert_eq!(v["inbounds"][0]["listen"], "127.0.0.1");
        assert_eq!(v["inbounds"][0]["listen_port"], 7892);
        assert!(v.get("tun").is_none());
    }

    #[test]
    fn tun_inbound_is_opt_in_and_never_takes_over_routes() {
        let profile = MihomoProfile { tun_enabled: true, ..p() };
        let out = compile_singbox(&profile);
        let v: Value = serde_json::from_str(&out.json).unwrap();
        let tun = v["inbounds"]
            .as_array()
            .unwrap()
            .iter()
            .find(|i| i["type"] == "tun")
            .expect("tun_enabled 必须生成 tun 入站");
        assert_eq!(tun["interface_name"], SB_TUN_IFACE);
        assert_eq!(tun["address"], json!([SB_TUN_ADDR]));
        assert_eq!(tun["auto_route"], false);
        // sing-box 1.14 的 tun 入站没有 `auto_detect_interface` 和 `sniff`
        // 字段，写进去会 decode 失败、整个内核起不来。后者属于 route action。
        assert!(tun.get("auto_detect_interface").is_none());
        assert!(tun.get("sniff").is_none());
    }

    #[test]
    fn dns_inbound_forwards_to_local_resolver_only() {
        let out = compile_singbox(&p());
        let v: Value = serde_json::from_str(&out.json).unwrap();
        let dns = v["inbounds"]
            .as_array()
            .unwrap()
            .iter()
            .find(|i| i["tag"] == SB_DNS_TAG)
            .expect("必须生成 DNS 入站");
        assert_eq!(dns["type"], "direct");
        assert_eq!(dns["listen"], "127.0.0.1");
        assert_eq!(dns["listen_port"], 1054);
        assert_eq!(dns["override_address"], "127.0.0.1");
        assert_eq!(dns["override_port"], 53);
        // `network` 留空时 direct 入站 UDP/TCP 都不监听（1.14.8 实测），
        // 所以两种传输必须各自显式声明，并共用 1054。
        assert_eq!(dns["network"], "udp");
        let tcp = v["inbounds"]
            .as_array()
            .unwrap()
            .iter()
            .find(|i| i["tag"] == SB_DNS_TCP_TAG)
            .expect("必须生成 TCP DNS 入站");
        assert_eq!(tcp["type"], "direct");
        assert_eq!(tcp["listen_port"], 1054);
        assert_eq!(tcp["network"], "tcp");
        // DNS 报文不能被用户规则或兜底带进代理；这条规则必须在最前面。
        let first = &v["route"]["rules"][0];
        assert_eq!(first["inbound"], json!([SB_DNS_TAG, SB_DNS_TCP_TAG]));
        assert_eq!(first["outbound"], "direct");
    }

    #[test]
    fn nodes_become_outbounds() {
        let out = compile_singbox(&p());
        let v: Value = serde_json::from_str(&out.json).unwrap();
        let list = v["outbounds"].as_array().unwrap();
        assert!(list.iter().any(|o| o["tag"] == "节点A" && o["type"] == "trojan"));
    }

    #[test]
    fn duplicate_node_tags_are_renamed() {
        let profile = MihomoProfile {
            subscription: Subscription::Nodes {
                links: vec![
                    "trojan://pass@a.example:443#A".into(),
                    "trojan://pass@b.example:443#A".into(),
                ],
            },
            ..Default::default()
        };
        let out = compile_singbox(&profile);
        let v: Value = serde_json::from_str(&out.json).unwrap();
        let tags: Vec<&str> = v["outbounds"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|o| o["type"] == "trojan")
            .filter_map(|o| o["tag"].as_str())
            .collect();
        assert_eq!(tags, ["A", "A-2"]);
        let auto =
            v["outbounds"].as_array().unwrap().iter().find(|o| o["tag"] == "LAND-AUTO").unwrap();
        assert_eq!(auto["outbounds"], json!(["A", "A-2"]));
        assert_eq!(out.proxy_count, 2);
        assert!(out.warnings.iter().any(|w| w.contains("已重命名")));
    }

    #[test]
    fn node_tag_colliding_with_builtin_is_renamed() {
        let profile = MihomoProfile {
            subscription: Subscription::Nodes {
                links: vec!["trojan://pass@direct.example:443#direct".into()],
            },
            ..Default::default()
        };
        let out = compile_singbox(&profile);
        let v: Value = serde_json::from_str(&out.json).unwrap();
        let tags: Vec<&str> = v["outbounds"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|o| o["type"] == "trojan")
            .filter_map(|o| o["tag"].as_str())
            .collect();
        assert_eq!(tags, ["direct-2"]);
        let auto =
            v["outbounds"].as_array().unwrap().iter().find(|o| o["tag"] == "LAND-AUTO").unwrap();
        assert_eq!(auto["outbounds"], json!(["direct-2"]));
    }

    #[test]
    fn imported_outbounds_are_all_or_nothing_on_tag_conflict() {
        let raw = json!({
            "outbounds": [
                {
                    "type": "trojan",
                    "tag": "direct",
                    "server": "b.example",
                    "server_port": 443,
                    "password": "p"
                },
                {
                    "type": "trojan",
                    "tag": "B",
                    "server": "c.example",
                    "server_port": 443,
                    "password": "p",
                    "detour": "direct"
                }
            ]
        })
        .to_string();
        let profile: MihomoProfile = serde_json::from_value(json!({
            "subscription": {
                "kind": "nodes",
                "links": ["trojan://pass@a.example:443#direct"]
            },
            "imports": [{ "id": "x", "raw": raw }]
        }))
        .unwrap();
        let out = compile_singbox(&profile);
        let v: Value = serde_json::from_str(&out.json).unwrap();
        assert!(!v["outbounds"].as_array().unwrap().iter().any(|o| o["tag"] == "B"));
        assert!(out.warnings.iter().any(|w| w.contains("整份导入已跳过")));
    }

    #[test]
    fn smart_scene_final_is_proxy() {
        let out = compile_singbox(&p());
        let v: Value = serde_json::from_str(&out.json).unwrap();
        assert_eq!(v["route"]["final"], SB_PROXY);
    }

    #[test]
    fn geosite_rules_include_rule_set() {
        let out = compile_singbox(&p());
        let v: Value = serde_json::from_str(&out.json).unwrap();
        let sets = v["route"]["rule_set"].as_array().unwrap();
        assert!(sets.iter().any(|s| s["tag"] == "geosite-cn"
            && s["type"] == "local"
            && s["path"] == "rule-sets/geosite-cn.srs"));
        assert!(
            out.rule_sets
                .iter()
                .any(|(tag, url)| tag == "geosite-cn" && url.ends_with("geosite-cn.srs"))
        );
    }

    #[test]
    fn clash_api_is_loopback_and_secret_bound() {
        let profile = MihomoProfile { controller_secret: "sb-secret".into(), ..p() };
        let out = compile_singbox(&profile);
        let v: Value = serde_json::from_str(&out.json).unwrap();
        assert_eq!(
            v["experimental"]["clash_api"]["external_controller"],
            format!("127.0.0.1:{SB_CTRL_PORT}")
        );
        assert_eq!(v["experimental"]["clash_api"]["secret"], "sb-secret");
        assert_eq!(v["experimental"]["clash_api"]["external_controller"], "127.0.0.1:9096");
    }

    #[test]
    fn provider_subscription_is_rejected_for_singbox() {
        let profile = MihomoProfile {
            subscription: Subscription::Provider {
                url: "https://x/sub".into(),
                interval_hours: 12,
            },
            ..Default::default()
        };
        let out = compile_singbox(&profile);
        assert!(!out.ready);
        assert!(out.warnings.iter().any(|w| w.contains("Clash 订阅")));
    }

    #[test]
    fn no_nodes_fall_back_to_block() {
        let out = compile_singbox(&MihomoProfile::default());
        let v: Value = serde_json::from_str(&out.json).unwrap();
        let auto = v["outbounds"]
            .as_array()
            .unwrap()
            .iter()
            .find(|o| o["tag"] == "LAND-AUTO")
            .expect("LAND-AUTO 必须存在");
        assert_eq!(auto["outbounds"], json!(["block"]));
        assert!(!out.ready);
        assert!(out.warnings.iter().any(|w| w.contains("默认不会转发任何流量")));
    }
}
