//! 代理内核的运行态快照：把控制器上的只读接口拼成一页界面能直接画的数据。
//!
//! 判断标准只有一条：**用户看完这一页能回答三个问题**——流量现在从哪个节点出去、
//! 哪个节点在拖后腿、规则把流量分到了哪里。
//! 所以这里只读不写：不碰配置、不碰策略组选择，改设置仍然走配置页。

use std::collections::BTreeMap;
use std::time::Duration;

use landscape_apps::AppId;
use landscape_apps::singbox::SB_MIXED_PORT;
use serde_json::{Value, json};
use tokio::process::Command;

use super::runtime;

/// 两个内核的控制器都只听本机回环，但端口必须分开：同时装、同时跑时撞端口，
/// 后起的那个起不来，面板还会把快照读成另一颗内核的。
fn ctrl_addr(id: AppId) -> String {
    // 端口只从能力清单取：这里曾经写死 `9095`，而清单里是 9095/9096 两个值，
    // 一旦换端口就会出现「清单说 9096、面板连 9095」的静默误判（DT-535 同族）。
    let port = landscape_apps::manifest::manifest(id).controller_port.unwrap_or(0);
    format!("127.0.0.1:{port}")
}
/// 只关心这三层出口：默认、流媒体、AI。其余组（如自动测速）不单独展示。
const GROUPS: [&str; 3] = ["LAND-PROXY", "LAND-MEDIA", "LAND-AI"];
/// 连接表只画最占带宽的那些，全量下去浏览器也画不完。
const MAX_CONNS: usize = 40;
/// 规则命中只排前几名，用来回答“谁在吃流量”。
const MAX_RULES: usize = 8;

fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// 节点名里可能有空格、中文、连字符，拼进 URL 前必须编码。
fn enc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// 控制器密钥写在生效配置里（`compile.rs` / `singbox.rs` 生成的那一段）。这里每次
/// 现读，不做缓存：改完配置会重启内核并可能换密钥，缓存一份旧的会让整页一直 401。
fn controller_secret(id: AppId) -> Option<String> {
    let name = if id == AppId::SingBox { "config.json" } else { "config.yaml" };
    let path = super::app_dir(id.key()).join(name);
    let text = std::fs::read_to_string(path).ok()?;
    if id == AppId::SingBox {
        let v: Value = serde_json::from_str(&text).ok()?;
        return v
            .get("experimental")?
            .get("clash_api")?
            .get("secret")?
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
    }
    text.lines().find_map(|line| {
        let v = line.strip_prefix("secret:")?.trim().trim_matches('"').trim();
        (!v.is_empty()).then(|| v.to_string())
    })
}

/// 「控制器能不能读」的唯一判据：`GET /proxies` 成功。
///
/// 面板快照（insight）与 15s 接线探针（wiring）都必须调这一个函数。历史上 insight 用
/// 「`/configs` 或 `/connections` 有一个通」兜底，探针只看 `/proxies`，于是同一个进程
/// 在两个接口上给出相反结论——用户看到的是「应用页说正常、出口页说异常」。
pub(crate) fn api_readable(proxies: &Result<Value, String>) -> bool {
    proxies.is_ok()
}

/// 控制器是 HTTP，但只走回环，用 curl 比引一个客户端库省事，也便于设短超时。
pub(crate) async fn ctrl_get(id: AppId, path: &str) -> Result<Value, String> {
    let url = format!("http://{}{path}", ctrl_addr(id));
    let mut cmd = Command::new("curl");
    cmd.args(["-s", "-S", "-m", "3"]);
    if let Some(secret) = controller_secret(id) {
        let header = format!("Authorization: Bearer {secret}");
        cmd.args(["-H", header.as_str()]);
    }
    let fut = cmd.arg(&url).output();
    let out = tokio::time::timeout(Duration::from_secs(5), fut)
        .await
        .map_err(|_| format!("{path} 超时"))?
        .map_err(|e| format!("curl 无法执行：{e}"))?;
    if !out.status.success() {
        return Err(format!(
            "{path} 返回 {}：{}",
            out.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    serde_json::from_slice(&out.stdout).map_err(|e| format!("{path} 不是 JSON：{e}"))
}

/// 一次健康检查的结果：通了给延迟，没通只留时间。
///
/// 内核的 `alive` 只是“上一次检查的结论”，它不会自己变旧；把陈旧的失败当
/// 成“现在不可连”，界面就会把一个 274ms 的节点报死。所以这里把「延迟」「上次
/// 检查的时刻」「这次是不是失败」三件事分开给，由界面按新鲜度决定怎么说。
struct LastTest {
    delay: Option<i64>,
    at: Option<i64>,
    failed: bool,
}

fn last_test(proxies: &Value, name: &str) -> LastTest {
    let last = proxies
        .get(name)
        .and_then(|p| p.get("history"))
        .and_then(|h| h.as_array())
        .and_then(|h| h.last());
    let Some(last) = last else {
        return LastTest { delay: None, at: None, failed: false };
    };
    let raw = last.get("delay").and_then(|x| x.as_i64()).unwrap_or(0);
    let at = last
        .get("time")
        .and_then(|x| x.as_str())
        .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
        .map(|d| d.timestamp());
    LastTest {
        delay: (raw > 0).then_some(raw),
        at,
        failed: raw <= 0,
    }
}

/// 只有真正承载流量的出口才叫「节点」。策略组和内建出口不是节点，混进列表会把
/// 「3 个出口里几个能用」变成「5 个条目里几个 alive」，分母永远读不出含义。
fn is_egress_node(kind: &str) -> bool {
    !matches!(
        kind,
        "" | "Direct"
            | "Reject"
            | "RejectDrop"
            | "Block"
            | "Compatible"
            | "Pass"
            | "PassRule"
            | "Selector"
            | "URLTest"
            | "Fallback"
            | "LoadBalance"
            | "Relay"
            | "Dns"
    )
}

/// 控制器里到底有几个真出口节点。健康探针要拿它给 `proxy_ready` 兜底：
/// 只有 DIRECT/REJECT 的配置照样能让 mixed 口接受 CONNECT，甚至因为
/// `geosite-cn` 把探测域名判直连而 200，但 LAN 流量送进来就是黑洞（DT-530）。
pub(crate) fn egress_node_count(proxies: &Value) -> usize {
    let map = match proxies.get("proxies").and_then(|v| v.as_object()) {
        Some(map) => map,
        None => match proxies.as_object() {
            Some(map) => map,
            None => return 0,
        },
    };
    map.values()
        .filter(|v| is_egress_node(v.get("type").and_then(|t| t.as_str()).unwrap_or("")))
        .count()
}

/// 顺着策略组往下收集真正的出口节点。sing-box 的组是嵌套的
/// （`LAND-PROXY → LAND-AUTO → 节点`），只看一层会把节点表读成空。
fn collect_egress_nodes(
    proxies: &Value,
    name: &str,
    out: &mut Vec<String>,
    seen: &mut BTreeMap<String, ()>,
    depth: usize,
) {
    if depth > 5 || seen.insert(name.to_string(), ()).is_some() {
        return;
    }
    let Some(o) = proxies.get(name) else { return };
    let kind = str_of(o, "type");
    if matches!(kind, "Selector" | "URLTest" | "Fallback" | "LoadBalance") {
        if let Some(all) = o.get("all").and_then(|a| a.as_array()) {
            for n in all.iter().filter_map(|x| x.as_str()) {
                collect_egress_nodes(proxies, n, out, seen, depth + 1);
            }
        }
        return;
    }
    if is_egress_node(kind) && !out.iter().any(|n| n == name) {
        out.push(name.to_string());
    }
}

fn str_of<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(|x| x.as_str()).unwrap_or("")
}

/// 策略组的 `now` 可能还是另一个组（sing-box 的 LAND-PROXY 默认指向 LAND-AUTO）。
/// 界面上的「当前出口」要的是真正承载流量的节点，顺着 now 往下走到第一个非组为止。
fn resolve_egress(proxies: &Value, start: &str) -> String {
    let mut name = start.to_string();
    for _ in 0..5 {
        let Some(o) = proxies.get(&name) else { break };
        if !matches!(str_of(o, "type"), "Selector" | "URLTest" | "Fallback" | "LoadBalance") {
            break;
        }
        let next = str_of(o, "now");
        if next.is_empty() || next == name {
            break;
        }
        name = next.to_string();
    }
    name
}

/// 内核自己的 DNS 段是不是开着。控制器不回这段，只能看生效的配置文件。
///
/// 只认顶层 `dns:` 下缩进的 `enable:`：导入件里的同名字段在编译时已被改写，
/// 所以这里读到的就是实际生效值，不是用户的原始写法。
fn mihomo_dns_enabled(text: &str) -> bool {
    let mut in_dns = false;
    for line in text.lines() {
        if !line.starts_with(' ') && !line.starts_with('\t') {
            in_dns = line.trim_end() == "dns:";
            continue;
        }
        if in_dns && let Some(v) = line.trim().strip_prefix("enable:") {
            return v.trim() == "true";
        }
    }
    false
}

fn dns_state(id: AppId) -> Value {
    if id == AppId::SingBox {
        // sing-box 编译时不写 dns 段：解析与记录都留给 Landscape，避免两套答案。
        // 1054 只是把报文改投 `127.0.0.1:53` 的前置入站，不是第二套解析器。
        return json!({
            "mihomo_enabled": false,
            "note": "DNS 由 Landscape 统一解析与记录；sing-box 不接管 DNS。",
        });
    }
    let path = super::app_dir(id.key()).join("config.yaml");
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let enabled = mihomo_dns_enabled(&text);
    json!({
        "mihomo_enabled": enabled,
        // 关掉是设计如此：解析和记录都在 Landscape 的 DNS 服务里做，
        // 两边同时劫持会让分流判定拿到两份答案。
        "note": if enabled {
            "内核自建 DNS 已开启；分流判定可能与 Landscape 的解析结果不一致。"
        } else {
            "DNS 由 Landscape 统一解析与记录，内核自建 DNS 关闭。"
        },
    })
}

/// 一页快照。进程没起来时不算错误，直接回一句能看懂的原因。
pub async fn snapshot(id: AppId) -> Value {
    let generated_at = now_secs();
    let st = runtime::status(id).await;
    let active = st["active"].as_bool().unwrap_or(false);
    if !active {
        let installed = st["installed"].as_bool().unwrap_or(false);
        return json!({
            "kind": id.key(),
            "active": false,
            "ready": false,
            "proxy_ready": false,
            "api_ready": false,
            "reason": if installed { "应用没有在运行" } else { "还没有安装这个应用" },
            "generated_at": generated_at,
        });
    }

    let (cfg, px, conns) = tokio::join!(
        ctrl_get(id, "/configs"),
        ctrl_get(id, "/proxies"),
        ctrl_get(id, "/connections"),
    );

    let mut errors: Vec<String> = vec![];
    for (label, r) in [("configs", &cfg), ("proxies", &px), ("connections", &conns)] {
        if let Err(e) = r {
            errors.push(format!("{label} 取不到：{e}"));
        }
    }

    let empty = json!({});
    let proxies = px.as_ref().ok().and_then(|v| v.get("proxies")).unwrap_or(&empty);

    // ---- 策略组与节点
    let mut groups: Vec<Value> = vec![];
    let mut node_names: Vec<String> = vec![];
    let mut selected = String::new();
    let mut selected_group = String::new();
    for g in GROUPS {
        let Some(o) = proxies.get(g) else { continue };
        if o.is_null() {
            continue;
        }
        let mut leaves: Vec<String> = vec![];
        let mut seen: BTreeMap<String, ()> = BTreeMap::new();
        collect_egress_nodes(proxies, g, &mut leaves, &mut seen, 0);
        let now = str_of(o, "now").to_string();
        // 组里选中的可能还是下一层组（sing-box 的 LAND-PROXY → LAND-AUTO）。
        // `now` 保留原值给排障，`now_leaf` 给界面直接显示真正承载流量的节点。
        let now_leaf = if now.is_empty() { String::new() } else { resolve_egress(proxies, &now) };
        if selected.is_empty() && !now.is_empty() {
            selected = now_leaf.clone();
            selected_group = g.to_string();
        }
        groups.push(json!({
            "name": g,
            "type": str_of(o, "type"),
            "now": now,
            "now_leaf": now_leaf,
            "nodes": leaves.len(),
        }));
        for n in leaves {
            if !node_names.contains(&n) {
                node_names.push(n);
            }
        }
    }

    // ---- 连接：同时用来算节点流量与规则命中
    let items: Vec<Value> = conns
        .as_ref()
        .ok()
        .and_then(|v| v.get("connections"))
        .and_then(|c| c.as_array())
        .cloned()
        .unwrap_or_default();

    let mut by_node: BTreeMap<String, (i64, i64, i64)> = BTreeMap::new();
    let mut by_rule: BTreeMap<(String, String), (i64, String)> = BTreeMap::new();
    let mut rows: Vec<Value> = Vec::with_capacity(items.len());

    for c in &items {
        let up = c.get("upload").and_then(|x| x.as_i64()).unwrap_or(0);
        let down = c.get("download").and_then(|x| x.as_i64()).unwrap_or(0);
        let chains: Vec<String> = c
            .get("chains")
            .and_then(|x| x.as_array())
            .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
            .unwrap_or_default();
        let node = chains.first().map(|n| resolve_egress(proxies, n)).unwrap_or_default();
        let target = chains.last().cloned().unwrap_or_default();
        let rule = str_of(c, "rule").to_string();
        let payload = str_of(c, "rulePayload").to_string();

        if !node.is_empty() {
            let e = by_node.entry(node.clone()).or_insert((0, 0, 0));
            e.0 += up;
            e.1 += down;
            e.2 += 1;
        }

        // 只统计真正被规则命中过的连接；空规则名是内建 DIRECT 直连，单独归一条。
        let key = if rule.is_empty() {
            ("DIRECT".to_string(), String::new())
        } else {
            (rule.clone(), payload.clone())
        };
        let e = by_rule.entry(key.clone()).or_insert((0, target.clone()));
        e.0 += 1;

        let meta = c.get("metadata").cloned().unwrap_or(empty.clone());
        let host = {
            let h = str_of(&meta, "host");
            if h.is_empty() { str_of(&meta, "destinationIP").to_string() } else { h.to_string() }
        };
        rows.push(json!({
            "host": host,
            "network": str_of(&meta, "network"),
            "dest": format!("{}:{}", str_of(&meta, "destinationIP"), meta.get("destinationPort").map(|p| p.to_string()).unwrap_or_default()).trim_matches(':').to_string(),
            "source": str_of(&meta, "sourceIP"),
            // 规则名和参数用逗号连起来是为了「Match,geosite:cn」这种可读形式；
            // 但 Match 这类没有参数的规则以前会拼成「Match,」——列表里就多一个逗号。
            "rule": if rule.is_empty() {
                "DIRECT".to_string()
            } else if payload.is_empty() {
                rule.clone()
            } else {
                format!("{rule},{payload}")
            },
            "node": node,
            "target": target,
            "upload": up,
            "download": down,
            "start": str_of(c, "start"),
        }));
    }

    rows.sort_by_key(|r| {
        let up = r["upload"].as_i64().unwrap_or(0);
        let down = r["download"].as_i64().unwrap_or(0);
        std::cmp::Reverse(up + down)
    });
    rows.truncate(MAX_CONNS);

    let mut rules: Vec<Value> = by_rule
        .into_iter()
        .map(|((rule, payload), (hits, target))| {
            json!({
                "rule": if payload.is_empty() { rule.clone() } else { format!("{rule},{payload}") },
                "hits": hits,
                "target": target,
            })
        })
        .collect();
    rules.sort_by_key(|r| std::cmp::Reverse(r["hits"].as_i64().unwrap_or(0)));
    rules.truncate(MAX_RULES);

    let nodes: Vec<Value> = node_names
        .iter()
        .filter_map(|n| {
            let o = proxies.get(n)?;
            if o.is_null() {
                return None;
            }
            let kind = str_of(o, "type");
            if !is_egress_node(kind) {
                return None;
            }
            let (up, down, cnt) = by_node.get(n).copied().unwrap_or((0, 0, 0));
            let t = last_test(proxies, n);
            Some(json!({
                "name": n,
                "type": kind,
                "alive": o.get("alive").and_then(|x| x.as_bool()).unwrap_or(true),
                "delay": t.delay,
                "tested_at": t.at,
                "last_failed": t.failed,
                "upload": up,
                "download": down,
                "connections": cnt,
            }))
        })
        .collect();

    // ---- 上游流量总量（内核自己统计的累计值，界面据此做差值算速率）
    let totals = json!({
        "connections": items.len(),
        "upload": conns.as_ref().ok().and_then(|v| v.get("uploadTotal")).and_then(|x| x.as_i64()).unwrap_or(0),
        "download": conns.as_ref().ok().and_then(|v| v.get("downloadTotal")).and_then(|x| x.as_i64()).unwrap_or(0),
        "memory": conns.as_ref().ok().and_then(|v| v.get("memory")).and_then(|x| x.as_i64()).unwrap_or(0),
    });

    // `ready` 历史上被两个问题共用：编译侧问“有没有代理节点”，这里问“控制器能不能读”。
    // 保留 `ready` 兼容旧调用，新增两个字段把语义拆开，避免空节点时同一进程给出相反结论。
    // `api_ready` 只认 `/proxies`：这是面板与 15s 探针唯一共用的判据。曾经用
    // 「/configs 或 /connections 有一个通」兜底，结果同一个进程里 insight 说 true、
    // 探针说 false——两处结论互否比报错更难查。
    let api_ready = api_readable(&px);
    // 只表示“配置里有没有代理出口”，不代表节点健康。
    let proxy_ready = !nodes.is_empty();

    json!({
        "kind": id.key(),
        "active": true,
        // 三个接口里只要有一个通，就说明内核在响应；全不通才算读不到。
        "ready": api_ready,
        "proxy_ready": proxy_ready,
        "api_ready": api_ready,
        "version": st["version"],
        "mode": cfg.as_ref().ok().map(|c| str_of(c, "mode").to_string()).unwrap_or_default(),
        // sing-box 的 `/configs` 回 `mixed-port: 0`（它的入站写在 inbounds 里），
        // 端口不能从控制器读，直接用编译时常量，免得界面显示成「127.0.0.1:0」。
        "listen": if id == AppId::SingBox {
            format!("127.0.0.1:{SB_MIXED_PORT}")
        } else {
            cfg.as_ref().ok().and_then(|c| {
                let m = c.get("mixed-port").and_then(|x| x.as_u64());
                let p = c.get("port").and_then(|x| x.as_u64());
                m.or(p).map(|p| format!("127.0.0.1:{p}"))
            }).unwrap_or_default()
        },
        "selected": selected,
        "selected_group": selected_group,
        "groups": groups,
        "nodes": nodes,
        "dns": dns_state(id),
        "totals": totals,
        "rules": rules,
        "connections": rows,
        "errors": errors,
        "generated_at": generated_at,
    })
}

/// 让内核把所有节点重新测一遍。控制器负责测速，这里只负责触发和收结果。
pub async fn speedtest(id: AppId) -> Value {
    let snap = snapshot(id).await;
    if !snap["active"].as_bool().unwrap_or(false) {
        return json!({ "ok": false, "reason": snap["reason"].clone(), "results": [] });
    }
    let names: Vec<String> = snap["nodes"]
        .as_array()
        .map(|a| a.iter().filter_map(|n| n["name"].as_str().map(str::to_string)).collect())
        .unwrap_or_default();

    let mut set = tokio::task::JoinSet::new();
    for name in names {
        set.spawn(async move {
            let path = format!(
                "/proxies/{}/delay?timeout=5000&url=http%3A%2F%2Fwww.gstatic.com%2Fgenerate_204",
                enc(&name)
            );
            let delay = match ctrl_get(id, &path).await {
                Ok(v) => v.get("delay").and_then(|x| x.as_i64()),
                Err(_) => None,
            };
            (name, delay)
        });
    }

    let mut results: Vec<Value> = vec![];
    while let Some(joined) = set.join_next().await {
        if let Ok((name, delay)) = joined {
            results.push(json!({ "name": name, "delay": delay }));
        }
    }
    results.sort_by(|a, b| {
        a["delay"].as_i64().unwrap_or(i64::MAX).cmp(&b["delay"].as_i64().unwrap_or(i64::MAX))
    });
    json!({ "ok": true, "results": results })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `api_ready` 的唯一判据：只有 `/proxies` 成功才算控制器可读。
    /// 空节点表（`proxies: {}`）也是「可读」——能不能读和有没有节点是两件事。
    #[test]
    fn api_readiness_only_counts_proxies() {
        assert!(api_readable(&Ok(json!({ "proxies": {} }))));
        assert!(api_readable(&Ok(json!({ "proxies": { "LAND-AUTO": {} } }))));
        // `/configs`、`/connections` 通而 `/proxies` 失败时，必须说“读不到”，
        // 否则面板与探针会互否。
        assert!(!api_readable(&Err("/proxies 返回 401".to_string())));
    }

    /// sing-box 的组可以嵌套两层：出口解析必须落到真正承载流量的叶子，
    /// 而不是停在中间那层 urltest 组名上。
    #[test]
    fn resolve_egress_walks_nested_groups_to_leaf() {
        let proxies = json!({
            "LAND-PROXY": { "type": "Selector", "now": "LAND-AUTO", "all": ["LAND-AUTO"] },
            "LAND-AUTO": { "type": "URLTest", "now": "probe", "all": ["probe"] },
            "probe": { "type": "Trojan", "alive": true }
        });
        assert_eq!(resolve_egress(&proxies, "LAND-PROXY"), "probe");
    }

    /// 健康探针的兜底判据：只有 DIRECT/REJECT 的配置必须算 0 个节点，
    /// 否则「节点全挂」会被报成可用（DT-530）。
    #[test]
    fn egress_node_count_ignores_builtin_outbounds() {
        let proxies = json!({
            "LAND-PROXY": { "type": "Selector", "now": "LAND-AUTO" },
            "LAND-AUTO": { "type": "URLTest", "now": "block" },
            "direct": { "type": "Direct" },
            "block": { "type": "Block" },
            "reject": { "type": "Reject" },
        });
        assert_eq!(egress_node_count(&proxies), 0);
        // 控制器原样回 enveloped 时也要认。
        assert_eq!(egress_node_count(&json!({ "proxies": proxies })), 0);

        let with_node = json!({
            "proxies": {
                "LAND-PROXY": { "type": "Selector", "now": "hk-1" },
                "hk-1": { "type": "Trojan" },
                "direct": { "type": "Direct" },
            }
        });
        assert_eq!(egress_node_count(&with_node), 1);
    }

    /// 组没有选中项或指向自己时不能死循环，原样返回起点。
    #[test]
    fn resolve_egress_keeps_start_when_chain_is_broken() {
        let proxies = json!({
            "LAND-PROXY": { "type": "Selector", "now": "LAND-PROXY" },
            "LAND-EMPTY": { "type": "Selector", "now": "" }
        });
        assert_eq!(resolve_egress(&proxies, "LAND-PROXY"), "LAND-PROXY");
        assert_eq!(resolve_egress(&proxies, "LAND-EMPTY"), "LAND-EMPTY");
    }
}
