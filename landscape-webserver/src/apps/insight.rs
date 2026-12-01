//! 代理内核的运行态快照：把控制器上的只读接口拼成一页界面能直接画的数据。
//!
//! 判断标准只有一条：**用户看完这一页能回答三个问题**——流量现在从哪个节点出去、
//! 哪个节点在拖后腿、规则把流量分到了哪里。
//! 所以这里只读不写：不碰配置、不碰策略组选择，改设置仍然走配置页。

use std::collections::BTreeMap;
use std::time::Duration;

use landscape_apps::AppId;
use serde_json::{json, Value};
use tokio::process::Command;

use super::runtime;

/// mihomo 的控制器只监听本机回环，和 `compile.rs` 里写死的一致。
const CTRL: &str = "127.0.0.1:9095";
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

/// 控制器是 HTTP，但只走回环，用 curl 比引一个客户端库省事，也便于设短超时。
async fn ctrl_get(path: &str) -> Result<Value, String> {
    let url = format!("http://{CTRL}{path}");
    let fut = Command::new("curl")
        .args(["-s", "-S", "-m", "3", &url])
        .output();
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

/// 从 `/proxies` 里取某节点的最后一次延迟，没有历史就是没测过。
fn last_delay(proxies: &Value, name: &str) -> Option<i64> {
    let hist = proxies.get(name)?.get("history")?.as_array()?;
    hist.last()?.get("delay")?.as_i64()
}

fn str_of<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(|x| x.as_str()).unwrap_or("")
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
        if in_dns {
            if let Some(v) = line.trim().strip_prefix("enable:") {
                return v.trim() == "true";
            }
        }
    }
    false
}

fn dns_state(id: AppId) -> Value {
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
            "reason": if installed { "应用没有在运行" } else { "还没有安装这个应用" },
            "generated_at": generated_at,
        });
    }

    let (cfg, px, conns) = tokio::join!(
        ctrl_get("/configs"),
        ctrl_get("/proxies"),
        ctrl_get("/connections"),
    );

    let mut errors: Vec<String> = vec![];
    for (label, r) in [("configs", &cfg), ("proxies", &px), ("connections", &conns)] {
        if let Err(e) = r {
            errors.push(format!("{label} 取不到：{e}"));
        }
    }

    let empty = json!({});
    let proxies = px
        .as_ref()
        .ok()
        .and_then(|v| v.get("proxies"))
        .unwrap_or(&empty);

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
        let all: Vec<String> = o
            .get("all")
            .and_then(|a| a.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();
        let now = str_of(o, "now").to_string();
        if selected.is_empty() && !now.is_empty() {
            selected = now.clone();
            selected_group = g.to_string();
        }
        groups.push(json!({
            "name": g,
            "type": str_of(o, "type"),
            "now": now,
            "nodes": all.len(),
        }));
        for n in &all {
            if !node_names.contains(n) {
                node_names.push(n.clone());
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
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();
        let node = chains.first().cloned().unwrap_or_default();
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
        let e = by_rule
            .entry(key.clone())
            .or_insert((0, target.clone()));
        e.0 += 1;

        let meta = c.get("metadata").cloned().unwrap_or(empty.clone());
        let host = {
            let h = str_of(&meta, "host");
            if h.is_empty() {
                str_of(&meta, "destinationIP").to_string()
            } else {
                h.to_string()
            }
        };
        rows.push(json!({
            "host": host,
            "network": str_of(&meta, "network"),
            "dest": format!("{}:{}", str_of(&meta, "destinationIP"), meta.get("destinationPort").map(|p| p.to_string()).unwrap_or_default()).trim_matches(':').to_string(),
            "source": str_of(&meta, "sourceIP"),
            "rule": if rule.is_empty() { "DIRECT".to_string() } else { format!("{rule},{payload}") },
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
        .filter(|n| !proxies.get(*n).map(|v| v.is_null()).unwrap_or(true))
        .map(|n| {
            let o = proxies.get(n).unwrap_or(&empty);
            let (up, down, cnt) = by_node.get(n).copied().unwrap_or((0, 0, 0));
            json!({
                "name": n,
                "type": str_of(o, "type"),
                "alive": o.get("alive").and_then(|x| x.as_bool()).unwrap_or(true),
                "delay": last_delay(proxies, n),
                "upload": up,
                "download": down,
                "connections": cnt,
            })
        })
        .collect();

    // ---- 上游流量总量（内核自己统计的累计值，界面据此做差值算速率）
    let totals = json!({
        "connections": items.len(),
        "upload": conns.as_ref().ok().and_then(|v| v.get("uploadTotal")).and_then(|x| x.as_i64()).unwrap_or(0),
        "download": conns.as_ref().ok().and_then(|v| v.get("downloadTotal")).and_then(|x| x.as_i64()).unwrap_or(0),
        "memory": conns.as_ref().ok().and_then(|v| v.get("memory")).and_then(|x| x.as_i64()).unwrap_or(0),
    });

    json!({
        "kind": id.key(),
        "active": true,
        // 三个接口里只要有一个通，就说明内核在响应；全不通才算读不到。
        "ready": !groups.is_empty() || !items.is_empty() || cfg.is_ok(),
        "version": st["version"],
        "mode": cfg.as_ref().ok().map(|c| str_of(c, "mode").to_string()).unwrap_or_default(),
        "listen": cfg.as_ref().ok().and_then(|c| {
            let m = c.get("mixed-port").and_then(|x| x.as_u64());
            let p = c.get("port").and_then(|x| x.as_u64());
            m.or(p).map(|p| format!("127.0.0.1:{p}"))
        }).unwrap_or_default(),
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
        .map(|a| {
            a.iter()
                .filter_map(|n| n["name"].as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();

    let mut set = tokio::task::JoinSet::new();
    for name in names {
        set.spawn(async move {
            let path = format!(
                "/proxies/{}/delay?timeout=5000&url=http%3A%2F%2Fwww.gstatic.com%2Fgenerate_204",
                enc(&name)
            );
            let delay = match ctrl_get(&path).await {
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
        a["delay"]
            .as_i64()
            .unwrap_or(i64::MAX)
            .cmp(&b["delay"].as_i64().unwrap_or(i64::MAX))
    });
    json!({ "ok": true, "results": results })
}
