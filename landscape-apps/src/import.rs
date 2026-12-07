//! 导入配置的「覆写件」：把用户拖进来的第三方配置按 Landscape 的 L0 基线
//! 归一化一次，落成一份可以反复直接使用的中间件。
//!
//! 为什么要有这一层：编译阶段每次都要从原文里剥 tun / dns / proxy-groups、
//! 改写端口、把规则出口兜底到 Landscape 的组；同一份原文每次编译都要重算一遍，
//! 结果还会随编译规则变化而漂移。这里把这一步提前到「导入」时刻，只做一次：
//!
//! - `origin`：用户原件，原样留档，只读，出问题时的唯一凭据；
//! - `effective`（本模块产物）：剥掉越界项、出口已兜底的中间件，编译直接吃它。
//!
//! 归一化只保留编译真正会用的块（proxies / proxy-providers / rule-providers / rules），
//! 其余块按 `compile` 里的同一套口径移除并逐条记录，保证「用的」和「说的」一致。

use serde::Serialize;

use crate::compile::{
    AI_GROUP, MEDIA_GROUP, Override, PROXY_GROUP, proxy_names, remap_rule_target, split_top_level,
};

/// 覆写规则版本。规则口径变化时 +1，老配置可以在界面上标「需重新覆写」。
pub const IMPORT_SCHEMA: u32 = 1;

#[derive(Debug, Clone, Serialize)]
pub struct NormalizedImport {
    /// 覆写件全文，可直接当作导入配置的内容参与编译
    pub effective: String,
    pub overrides: Vec<Override>,
    pub warnings: Vec<String>,
    pub schema: u32,
    pub rule_count: usize,
    pub proxy_count: usize,
}

fn override_row(field: &str, action: &str, reason: &str) -> Override {
    Override {
        field: field.to_string(),
        action: action.to_string(),
        reason: reason.to_string(),
    }
}

/// 把导入原文归一化成覆写件。幂等：对已归一化的内容再跑一次，结果不变。
pub fn normalize_mihomo(raw: &str) -> NormalizedImport {
    let mut overrides: Vec<Override> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();

    let mut proxies = String::new();
    let mut proxy_providers = String::new();
    let mut rule_providers = String::new();
    let mut rules: Vec<String> = Vec::new();
    let mut proxy_count = 0usize;

    for (key, body) in split_top_level(raw) {
        match key.as_str() {
            "proxies" => {
                proxy_count = proxy_names(&body).len();
                proxies.push_str(&body);
            }
            "proxy-providers" => proxy_providers.push_str(&body),
            "rule-providers" => rule_providers.push_str(&body),
            "rules" => {
                for line in body.lines() {
                    let line = line.trim().trim_start_matches('-').trim();
                    if !line.is_empty() && !line.starts_with('#') {
                        rules.push(line.to_string());
                    }
                }
            }
            "tun" => overrides.push(override_row(
                "tun",
                "已移除",
                "路由器上由 Landscape 的数据面转发，开启 TUN 会与现有路由冲突。",
            )),
            "dns" => overrides.push(override_row(
                "dns",
                "已移除",
                "DNS 由 Landscape 统一解析和记录，重复劫持会导致分流判定失效。",
            )),
            "port" | "socks-port" | "redir-port" | "tproxy-port" | "mixed-port" => {
                overrides.push(override_row(
                    &key,
                    "已覆写",
                    "统一由 Landscape 决定监听端口，只接受转发过来的连接。",
                ));
            }
            "allow-lan" | "bind-address" => overrides.push(override_row(
                &key,
                "已覆写",
                "不允许对局域网直接开放代理端口，避免被当成开放代理滥用。",
            )),
            "external-controller" | "external-ui" | "secret" => overrides.push(override_row(
                &key,
                "已覆写",
                "管理接口只保留 unix socket，不对网络暴露。",
            )),
            "interface-name" | "routing-mark" | "routing-mark-disable" => {
                overrides.push(override_row(
                    &key,
                    "已移除",
                    "网卡绑定与路由标记由 Landscape 负责，重复设置会互相打断。",
                ))
            }
            "proxy-groups" => overrides.push(override_row(
                "proxy-groups",
                "已替换",
                "策略组统一改用 Landscape 的自动选择 / 流媒体 / AI 三个出口。",
            )),
            "hosts" | "profile" | "geodata-mode" | "geo-auto-update" | "log-level" => {
                overrides.push(override_row(
                    &key,
                    "已覆写",
                    "统一按 Landscape 的基线设置，保证与其他功能行为一致。",
                ));
            }
            other => warnings.push(format!("配置里的 `{other}` 未被使用，已留在原件里。")),
        }
    }

    // 规则出口兜底：导入自带的 proxy-groups 已被替换，规则里指向它们的出口会整份启动失败
    if !rules.is_empty() {
        let names = proxy_names(&proxies);
        let mut remapped = 0usize;
        for rule in rules.iter_mut() {
            if let Some(new_rule) = remap_rule_target(rule, &names) {
                remapped += 1;
                *rule = new_rule;
            }
        }
        if remapped > 0 {
            warnings.push(format!(
                "{remapped} 条规则的出口在 Landscape 里没有对应策略组，已改走自动选择组 {PROXY_GROUP}。"
            ));
        }
    }

    let mut out = String::new();
    out.push_str(&format!("# Landscape 覆写件 · schema {IMPORT_SCHEMA}\n"));
    out.push_str(
        "# 原件另存为 origin.yaml；以下为导入时已完成的覆写，之后直接用这份，不再重算。\n",
    );
    for o in &overrides {
        out.push_str(&format!("#   - {} {}：{}\n", o.field, o.action, o.reason));
    }
    if !overrides.is_empty() {
        out.push_str(&format!(
            "# 出口策略：{} / {} / {}；改出口请在「规则集」「规则包」里改，不在这里改。\n",
            PROXY_GROUP, MEDIA_GROUP, AI_GROUP
        ));
    }
    if !proxies.is_empty() {
        out.push_str("proxies:\n");
        out.push_str(&proxies);
    }
    if !proxy_providers.is_empty() {
        out.push_str("proxy-providers:\n");
        out.push_str(&proxy_providers);
    }
    if !rule_providers.is_empty() {
        out.push_str("rule-providers:\n");
        out.push_str(&rule_providers);
    }
    if !rules.is_empty() {
        out.push_str("rules:\n");
        for r in &rules {
            out.push_str("  - ");
            out.push_str(r);
            out.push('\n');
        }
    }

    NormalizedImport {
        effective: out,
        overrides,
        warnings,
        schema: IMPORT_SCHEMA,
        rule_count: rules.len(),
        proxy_count,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compile::compile_mihomo;
    use crate::model::{ImportedConfig, MihomoProfile};

    const RAW: &str = r#"mixed-port: 7890
allow-lan: true
tun:
  enable: true
dns:
  enable: true
proxies:
  - name: hk-1
    type: ss
    server: 1.1.1.1
    port: 443
    cipher: aes-128-gcm
    password: x
proxy-groups:
  - name: 机场A
    type: select
    proxies: [hk-1]
rules:
  - DOMAIN-SUFFIX,google.com,机场A
  - MATCH,机场A
  - GEOIP,CN,DIRECT
"#;

    fn profile_with(raw: &str) -> MihomoProfile {
        MihomoProfile {
            imports: vec![ImportedConfig {
                id: "c1".into(),
                source_name: "t".into(),
                raw: raw.to_string(),
                imported_at: 0,
                source: "file".into(),
                schema: 1,
                overwrite_count: 0,
            }],
            active_import: Some("c1".into()),
            ..Default::default()
        }
    }

    #[test]
    fn effective_compiles_to_the_same_config_as_origin() {
        let from_origin = compile_mihomo(&profile_with(RAW));
        let eff = normalize_mihomo(RAW).effective;
        let from_effective = compile_mihomo(&profile_with(&eff));
        assert_eq!(from_origin.yaml, from_effective.yaml);
        assert_eq!(from_origin.rules, from_effective.rules);
    }

    #[test]
    fn normalize_is_idempotent() {
        // 头部的覆写记录只在第一次有，正文必须一模一样
        fn body(s: &str) -> String {
            s.lines().filter(|l| !l.trim_start().starts_with('#')).collect::<Vec<_>>().join("\n")
        }
        let once = normalize_mihomo(RAW).effective;
        let twice = normalize_mihomo(&once).effective;
        assert_eq!(body(&once), body(&twice));
    }

    #[test]
    fn overrides_are_recorded() {
        let n = normalize_mihomo(RAW);
        for f in ["tun", "dns", "proxy-groups", "allow-lan", "mixed-port"] {
            assert!(n.overrides.iter().any(|o| o.field == f), "missing {f}");
        }
        assert!(n.effective.contains("LAND-PROXY"));
        assert!(!n.effective.contains("tun:"));
    }
}
