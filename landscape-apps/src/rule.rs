//! 规则行的中立表示。
//!
//! 预设仍然用紧凑文本书写（`GEOSITE,cn,DIRECT`），但在编译到不同应用时先
//! 解析成 `Rule`，再各自渲染。这样 mihomo 与 sing-box 共享同一份预设内容，
//! 不需要为每个应用各写一遍规则表。

use crate::model::PolicyTarget;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Matcher {
    Geosite(String),
    Geoip(String),
    Domain(String),
    DomainSuffix(String),
    DomainKeyword(String),
    IpCidr(String),
    IpCidr6(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    pub matcher: Matcher,
    pub target: PolicyTarget,
    pub no_resolve: bool,
}

/// 解析 `TYPE,value,target[,no-resolve]`。无法识别的行返回 `None`，
/// 由调用方决定是告警还是忽略。
pub fn parse_rule(line: &str) -> Option<Rule> {
    let parts: Vec<&str> = line.split(',').map(|s| s.trim()).collect();
    if parts.len() < 3 {
        return None;
    }
    let no_resolve = parts.get(3).map(|s| *s == "no-resolve").unwrap_or(false);
    let matcher = match parts[0].to_ascii_uppercase().as_str() {
        "GEOSITE" => Matcher::Geosite(parts[1].to_string()),
        "GEOIP" => Matcher::Geoip(parts[1].to_string()),
        "DOMAIN" => Matcher::Domain(parts[1].to_string()),
        "DOMAIN-SUFFIX" => Matcher::DomainSuffix(parts[1].to_string()),
        "DOMAIN-KEYWORD" => Matcher::DomainKeyword(parts[1].to_string()),
        "IP-CIDR" => Matcher::IpCidr(parts[1].to_string()),
        "IP-CIDR6" => Matcher::IpCidr6(parts[1].to_string()),
        _ => return None,
    };
    let target = match parts[2].to_ascii_uppercase().as_str() {
        "DIRECT" => PolicyTarget::Direct,
        "REJECT" => PolicyTarget::Reject,
        "LAND-MEDIA" => PolicyTarget::Media,
        "LAND-AI" => PolicyTarget::Ai,
        "LAND-PROXY" => PolicyTarget::Proxy,
        _ => PolicyTarget::Auto,
    };
    Some(Rule { matcher, target, no_resolve })
}

/// 内网与保留地址，两个应用共用同一份展开结果。
pub const PRIVATE_CIDRS: &[&str] = &[
    "127.0.0.0/8",
    "10.0.0.0/8",
    "172.16.0.0/12",
    "192.168.0.0/16",
    "169.254.0.0/16",
];

pub const PRIVATE_CIDRS6: &[&str] = &["fe80::/10", "fc00::/7", "::1/128"];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_geosite_rule() {
        let r = parse_rule("GEOSITE,cn,DIRECT").unwrap();
        assert_eq!(r.matcher, Matcher::Geosite("cn".into()));
        assert_eq!(r.target, PolicyTarget::Direct);
        assert!(!r.no_resolve);
    }

    #[test]
    fn parses_cidr_with_no_resolve() {
        let r = parse_rule("IP-CIDR,10.0.0.0/8,DIRECT,no-resolve").unwrap();
        assert!(r.no_resolve);
        assert_eq!(r.matcher, Matcher::IpCidr("10.0.0.0/8".into()));
    }

    #[test]
    fn rejects_unknown_type() {
        assert!(parse_rule("PROCESS-NAME,foo,DIRECT").is_none());
    }
}
