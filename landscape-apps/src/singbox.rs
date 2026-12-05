//! sing-box 配置编译。
//!
//! 和 mihomo 共用同一份分层模型（场景 / 规则集 / 修复项 / 自定义规则），
//! 差别只在输出格式和运行时口径：
//! - 只开一个 mixed 入站，监听 127.0.0.1，流量由 Landscape 送进来；
//! - 不启用 TUN、不接管 DNS、不改路由；
//! - 规则统一走 selector / urltest 组，节点来自节点链接或已导入的 JSON。

use serde::Serialize;
use serde_json::{json, Value};

use crate::compile::Layer;
use crate::link::parse_link;
use crate::model::{CustomRuleKind, MihomoProfile, PolicyTarget, RuleSetChoice, Subscription};
use crate::presets::{fix_def, rule_set_def, scene_def};
use crate::rule::{parse_rule, Matcher, PRIVATE_CIDRS, PRIVATE_CIDRS6};

pub const SB_PROXY: &str = "LAND-PROXY";
pub const SB_AUTO: &str = "LAND-AUTO";
pub const SB_MEDIA: &str = "LAND-MEDIA";
pub const SB_AI: &str = "LAND-AI";
pub const SB_MIXED_PORT: u16 = 7892;
/// 控制器端口与 mihomo 的 9095 分开：两个内核可以同时装、同时跑，端口撞了
/// 后装的那个会起不来，而且面板会把快照读成另一颗内核的。
pub const SB_CTRL_PORT: u16 = 9096;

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
                format!(
                    "https://raw.githubusercontent.com/SagerNet/sing-geoip/rule-set/{tag}.srs"
                ),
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
                        node_tags.push(node.name.clone());
                        outbounds.push(node.to_singbox_outbound());
                    }
                    Err(err) => warnings.push(format!("有一条节点链接被跳过：{err}")),
                }
            }
        }
        Subscription::None => {}
    }

    // 导入的 JSON 配置：只取非内置的 outbounds
    if let Some(imported) = profile.active_imported() {
        match serde_json::from_str::<Value>(&imported.raw) {
            Ok(v) => {
                if let Some(list) = v.get("outbounds").and_then(|o| o.as_array()) {
                    for item in list {
                        let ty = item.get("type").and_then(|t| t.as_str()).unwrap_or("");
                        if matches!(ty, "selector" | "urltest" | "direct" | "block" | "dns") {
                            continue;
                        }
                        if let Some(t) = item.get("tag").and_then(|t| t.as_str()) {
                            node_tags.push(t.to_string());
                        }
                        outbounds.push(item.clone());
                    }
                }
            }
            Err(_) => warnings.push(
                "上传的配置不是 sing-box 的 JSON 格式，已忽略；只接受 JSON。".to_string(),
            ),
        }
    }

    // ---- 规则分层 ----
    let mut layers: Vec<Layer> = vec![];
    let mut raw_rules: Vec<String> = vec![];
    let push_layer = |name: &str, items: Vec<String>, raw: &mut Vec<String>, layers: &mut Vec<Layer>| {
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
    push_layer(
        "兜底",
        vec![format!("MATCH,{fallback}")],
        &mut raw_rules,
        &mut layers,
    );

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

    let mut config = json!({
        "log": {"level": "warn", "timestamp": true},
        "inbounds": [{
            "type": "mixed",
            "tag": "land-in",
            "listen": "127.0.0.1",
            "listen_port": SB_MIXED_PORT,
        }],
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
    rule.replace("{ai}", SB_AI)
        .replace("{media}", SB_MEDIA)
        .replace("{}", SB_PROXY)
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
    fn nodes_become_outbounds() {
        let out = compile_singbox(&p());
        let v: Value = serde_json::from_str(&out.json).unwrap();
        let list = v["outbounds"].as_array().unwrap();
        assert!(list.iter().any(|o| o["tag"] == "节点A" && o["type"] == "trojan"));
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
        assert!(sets
            .iter()
            .any(|s| s["tag"] == "geosite-cn"
                && s["type"] == "local"
                && s["path"] == "rule-sets/geosite-cn.srs"));
        assert!(out
            .rule_sets
            .iter()
            .any(|(tag, url)| tag == "geosite-cn" && url.ends_with("geosite-cn.srs")));
    }

    #[test]
    fn clash_api_is_loopback_and_secret_bound() {
        let profile = MihomoProfile {
            controller_secret: "sb-secret".into(),
            ..p()
        };
        let out = compile_singbox(&profile);
        let v: Value = serde_json::from_str(&out.json).unwrap();
        assert_eq!(
            v["experimental"]["clash_api"]["external_controller"],
            format!("127.0.0.1:{SB_CTRL_PORT}")
        );
        assert_eq!(v["experimental"]["clash_api"]["secret"], "sb-secret");
        assert_eq!(
            v["experimental"]["clash_api"]["external_controller"],
            "127.0.0.1:9096"
        );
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
        assert!(out
            .warnings
            .iter()
            .any(|w| w.contains("默认不会转发任何流量")));
    }
}
