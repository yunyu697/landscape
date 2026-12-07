//! 节点链接解析：把 ss / trojan / vless / hysteria2 链接解析成中立的 `Node`，
//! 再由各个应用各自渲染成 mihomo YAML 或 sing-box JSON。
//!
//! 刻意只做「链接 → 一个节点」的最小转换，不猜用户没写的参数；转换不了的
//! 链接带着原因返回，由上层提示改用订阅链接。

use std::fmt::Write as _;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    pub name: String,
    pub server: String,
    pub port: u16,
    pub protocol: Protocol,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reality {
    pub public_key: String,
    pub short_id: Option<String>,
    pub fingerprint: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Protocol {
    Shadowsocks {
        cipher: String,
        password: String,
    },
    Trojan {
        password: String,
        sni: Option<String>,
        skip_verify: bool,
        reality: Option<Reality>,
    },
    Vless {
        uuid: String,
        tls: bool,
        sni: Option<String>,
        network: String,
        path: Option<String>,
        host: Option<String>,
        reality: Option<Reality>,
        flow: Option<String>,
    },
    Hysteria2 {
        password: String,
        sni: Option<String>,
        skip_verify: bool,
    },
}

impl Node {
    /// mihomo 的 proxies 列表项（两空格缩进）
    pub fn to_mihomo_yaml(&self) -> String {
        let mut y = String::new();
        let _ = writeln!(y, "  - name: {}", q(&self.name));
        let _ = writeln!(y, "    server: {}", q(&self.server));
        let _ = writeln!(y, "    port: {}", self.port);
        match &self.protocol {
            Protocol::Shadowsocks { cipher, password } => {
                let _ = writeln!(y, "    type: ss");
                let _ = writeln!(y, "    cipher: {}", q(cipher));
                let _ = writeln!(y, "    password: {}", q(password));
                let _ = writeln!(y, "    udp: true");
            }
            Protocol::Trojan { password, sni, skip_verify, reality } => {
                let _ = writeln!(y, "    type: trojan");
                let _ = writeln!(y, "    password: {}", q(password));
                let _ = writeln!(y, "    udp: true");
                if let Some(sni) = sni {
                    let _ = writeln!(y, "    sni: {}", q(sni));
                }
                if *skip_verify {
                    let _ = writeln!(y, "    skip-cert-verify: true");
                }
                write_mihomo_reality(&mut y, reality);
            }
            Protocol::Vless { uuid, tls, sni, network, path, host, reality, flow } => {
                let _ = writeln!(y, "    type: vless");
                let _ = writeln!(y, "    uuid: {}", q(uuid));
                let _ = writeln!(y, "    udp: true");
                let _ = writeln!(y, "    network: {}", q(network));
                if let Some(f) = flow {
                    let _ = writeln!(y, "    flow: {}", q(f));
                }
                if *tls {
                    let _ = writeln!(y, "    tls: true");
                    if let Some(sni) = sni {
                        let _ = writeln!(y, "    servername: {}", q(sni));
                    }
                }
                if network == "ws" {
                    let _ = writeln!(y, "    ws-opts:");
                    let _ = writeln!(y, "      path: {}", q(path.as_deref().unwrap_or("/")));
                    if let Some(h) = host {
                        let _ = writeln!(y, "      headers:");
                        let _ = writeln!(y, "        Host: {}", q(h));
                    }
                }
                write_mihomo_reality(&mut y, reality);
            }
            Protocol::Hysteria2 { password, sni, skip_verify } => {
                let _ = writeln!(y, "    type: hysteria2");
                let _ = writeln!(y, "    password: {}", q(password));
                if let Some(sni) = sni {
                    let _ = writeln!(y, "    sni: {}", q(sni));
                }
                if *skip_verify {
                    let _ = writeln!(y, "    skip-cert-verify: true");
                }
            }
        }
        y
    }

    /// sing-box 的 outbound 对象
    pub fn to_singbox_outbound(&self) -> serde_json::Value {
        let ty = match self.protocol {
            Protocol::Shadowsocks { .. } => "shadowsocks",
            Protocol::Trojan { .. } => "trojan",
            Protocol::Vless { .. } => "vless",
            Protocol::Hysteria2 { .. } => "hysteria2",
        };
        let mut o = serde_json::json!({
            "type": ty,
            "tag": self.name,
            "server": self.server,
            "server_port": self.port,
        });
        let obj = o.as_object_mut().expect("json object");
        match &self.protocol {
            Protocol::Shadowsocks { cipher, password } => {
                obj.insert("method".into(), cipher.clone().into());
                obj.insert("password".into(), password.clone().into());
            }
            Protocol::Trojan { password, sni, skip_verify, reality } => {
                obj.insert("password".into(), password.clone().into());
                let mut tls = serde_json::json!({"enabled": true});
                if let Some(s) = sni {
                    tls["server_name"] = s.clone().into();
                }
                if *skip_verify {
                    tls["insecure"] = true.into();
                }
                apply_singbox_reality(&mut tls, reality);
                obj.insert("tls".into(), tls);
            }
            Protocol::Vless { uuid, tls, sni, network, path, host, reality, flow } => {
                obj.insert("uuid".into(), uuid.clone().into());
                if let Some(f) = flow {
                    obj.insert("flow".into(), f.clone().into());
                }
                if *tls || reality.is_some() {
                    let mut t = match sni {
                        Some(s) => serde_json::json!({"enabled": true, "server_name": s}),
                        None => serde_json::json!({"enabled": true}),
                    };
                    apply_singbox_reality(&mut t, reality);
                    obj.insert("tls".into(), t);
                }
                if let Some(t) = transport(network, path.clone(), host.clone()) {
                    obj.insert("transport".into(), t);
                }
            }
            Protocol::Hysteria2 { password, sni, skip_verify } => {
                obj.insert("password".into(), password.clone().into());
                // Hysteria2 基于 QUIC + TLS，TLS 段不能省；缺 sni 时交给
                // sing-box 用 server 地址做校验名，不能生成一个裸 UDP outbound。
                let mut tls = serde_json::json!({"enabled": true});
                if let Some(s) = sni {
                    tls["server_name"] = s.clone().into();
                }
                if *skip_verify {
                    tls["insecure"] = true.into();
                }
                obj.insert("tls".into(), tls);
            }
        }
        o
    }
}

fn write_mihomo_reality(y: &mut String, reality: &Option<Reality>) {
    let Some(r) = reality else { return };
    let _ = writeln!(y, "    reality-opts:");
    let _ = writeln!(y, "      public-key: {}", q(&r.public_key));
    if let Some(sid) = &r.short_id {
        let _ = writeln!(y, "      short-id: {}", q(sid));
    }
    if let Some(fp) = &r.fingerprint {
        let _ = writeln!(y, "    client-fingerprint: {}", q(fp));
    }
}

fn apply_singbox_reality(tls: &mut serde_json::Value, reality: &Option<Reality>) {
    let Some(r) = reality else { return };
    if let Some(fp) = &r.fingerprint {
        tls["utls"] = serde_json::json!({"enabled": true, "fingerprint": fp});
    }
    let mut obj = serde_json::json!({"enabled": true, "public_key": r.public_key});
    if let Some(sid) = &r.short_id {
        obj["short_id"] = sid.clone().into();
    }
    tls["reality"] = obj;
}

fn transport(
    network: &str,
    path: Option<String>,
    host: Option<String>,
) -> Option<serde_json::Value> {
    match network {
        "ws" => Some(serde_json::json!({
            "type": "ws",
            "path": path.unwrap_or_else(|| "/".into()),
            "headers": match host {
                Some(h) => serde_json::json!({"Host": h}),
                None => serde_json::json!({}),
            },
        })),
        // sing-box 的 TCP 传输是「不写 transport」，写成 {"type":"tcp"} 会
        // 在 1.14 直接 decode 失败（unknown transport type: tcp）。
        _ => None,
    }
}

pub fn parse_link(link: &str) -> Result<Node, String> {
    let link = link.trim();
    let (scheme, rest) = link.split_once("://").ok_or_else(|| "不是有效的链接".to_string())?;
    match scheme {
        "ss" => parse_ss(rest),
        "trojan" => parse_trojan(rest),
        "vless" => parse_vless(rest),
        "hysteria2" | "hy2" => parse_hysteria2(rest),
        "vmess" => Err("vmess 链接暂不支持，请改用订阅链接导入".to_string()),
        other => Err(format!("不支持的协议：{other}")),
    }
}

fn split_fragment(s: &str) -> (&str, String) {
    match s.split_once('#') {
        Some((body, frag)) => (body, percent_decode(frag)),
        None => (s, String::new()),
    }
}

fn split_query(s: &str) -> (&str, Vec<(String, String)>) {
    let (body, query) = match s.split_once('?') {
        Some((b, q)) => (b, q),
        None => (s, ""),
    };
    let params = query
        .split('&')
        .filter(|p| !p.is_empty())
        .map(|p| {
            let (k, v) = p.split_once('=').unwrap_or((p, ""));
            (percent_decode(k), percent_decode(v))
        })
        .collect();
    (body, params)
}

fn param<'a>(params: &'a [(String, String)], key: &str) -> Option<&'a str> {
    params.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
}

fn truthy(v: Option<&str>) -> bool {
    matches!(v, Some("1") | Some("true") | Some("yes"))
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16)
        {
            out.push(v);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

fn parse_host_port(s: &str) -> Result<(String, u16), String> {
    let (host, port) = s.rsplit_once(':').ok_or_else(|| "缺少端口".to_string())?;
    let port: u16 = port.parse().map_err(|_| "端口不是数字".to_string())?;
    let host = host.trim_start_matches('[').trim_end_matches(']').to_string();
    if host.is_empty() {
        return Err("缺少服务器地址".to_string());
    }
    Ok((host, port))
}

fn q(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

fn parse_ss(rest: &str) -> Result<Node, String> {
    let (body, name) = split_fragment(rest);
    if let Some((userinfo, hostport)) = body.rsplit_once('@') {
        let decoded = base64_decode(userinfo).ok_or_else(|| "无法解码加密信息".to_string())?;
        let (method, password) =
            decoded.split_once(':').ok_or_else(|| "加密信息格式不正确".to_string())?;
        let (server, port) = parse_host_port(hostport)?;
        return Ok(Node {
            name: display_name(name, &server, port),
            server,
            port,
            protocol: Protocol::Shadowsocks { cipher: method.into(), password: password.into() },
        });
    }
    let decoded = base64_decode(body).ok_or_else(|| "无法解码节点信息".to_string())?;
    let (creds, hostport) =
        decoded.rsplit_once('@').ok_or_else(|| "节点信息格式不正确".to_string())?;
    let (method, password) =
        creds.split_once(':').ok_or_else(|| "加密信息格式不正确".to_string())?;
    let (server, port) = parse_host_port(hostport)?;
    Ok(Node {
        name: display_name(name, &server, port),
        server,
        port,
        protocol: Protocol::Shadowsocks { cipher: method.into(), password: password.into() },
    })
}

fn parse_trojan(rest: &str) -> Result<Node, String> {
    let (rest, frag) = split_fragment(rest);
    let (body, params) = split_query(rest);
    let (password, hostport) = body.rsplit_once('@').ok_or_else(|| "缺少密码".to_string())?;
    let (server, port) = parse_host_port(hostport)?;
    let reality = parse_reality(&params)?;
    Ok(Node {
        name: display_name(frag, &server, port),
        server,
        port,
        protocol: Protocol::Trojan {
            password: percent_decode(password),
            sni: param(&params, "sni").or_else(|| param(&params, "peer")).map(|s| s.to_string()),
            skip_verify: truthy(param(&params, "allowInsecure")),
            reality,
        },
    })
}

fn parse_vless(rest: &str) -> Result<Node, String> {
    let (rest, frag) = split_fragment(rest);
    let (body, params) = split_query(rest);
    let (uuid, hostport) = body.rsplit_once('@').ok_or_else(|| "缺少用户 ID".to_string())?;
    let (server, port) = parse_host_port(hostport)?;
    let security = param(&params, "security").unwrap_or("none");
    let reality = parse_reality(&params)?;
    Ok(Node {
        name: display_name(frag, &server, port),
        server,
        port,
        protocol: Protocol::Vless {
            uuid: uuid.to_string(),
            tls: security == "tls" || security == "reality",
            sni: param(&params, "sni").map(|s| s.to_string()),
            network: param(&params, "type").unwrap_or("tcp").to_string(),
            path: param(&params, "path").map(|s| s.to_string()),
            host: param(&params, "host").map(|s| s.to_string()),
            reality,
            flow: param(&params, "flow").map(|s| s.to_string()),
        },
    })
}

fn parse_reality(params: &[(String, String)]) -> Result<Option<Reality>, String> {
    if param(params, "security") != Some("reality") {
        return Ok(None);
    }
    let public_key = param(params, "pbk")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Reality 链接缺少 pbk".to_string())?;
    Ok(Some(Reality {
        public_key: public_key.to_string(),
        short_id: param(params, "sid").map(|s| s.to_string()),
        fingerprint: param(params, "fp").map(|s| s.to_string()),
    }))
}

fn parse_hysteria2(rest: &str) -> Result<Node, String> {
    let (rest, frag) = split_fragment(rest);
    let (body, params) = split_query(rest);
    let (password, hostport) = body.rsplit_once('@').ok_or_else(|| "缺少密码".to_string())?;
    let (server, port) = parse_host_port(hostport)?;
    Ok(Node {
        name: display_name(frag, &server, port),
        server,
        port,
        protocol: Protocol::Hysteria2 {
            password: percent_decode(password),
            sni: param(&params, "sni").map(|s| s.to_string()),
            skip_verify: truthy(param(&params, "insecure")),
        },
    })
}

fn display_name(frag: String, host: &str, port: u16) -> String {
    let frag = frag.trim().to_string();
    if frag.is_empty() { format!("{host}:{port}") } else { frag }
}

/// 标准 + URL-safe base64 解码，允许缺失填充。
pub fn base64_decode(input: &str) -> Option<String> {
    fn val(c: u8) -> Option<u8> {
        match c {
            b'A'..=b'Z' => Some(c - b'A'),
            b'a'..=b'z' => Some(c - b'a' + 26),
            b'0'..=b'9' => Some(c - b'0' + 52),
            b'+' | b'-' => Some(62),
            b'/' | b'_' => Some(63),
            _ => None,
        }
    }
    let mut out = Vec::new();
    let mut buf: u32 = 0;
    let mut bits = 0;
    for c in input.bytes() {
        if c == b'=' || c.is_ascii_whitespace() {
            continue;
        }
        let v = val(c)?;
        buf = (buf << 6) | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
        }
    }
    String::from_utf8(out).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_roundtrip_known() {
        assert_eq!(base64_decode("YWVzLTI1Ni1nY206c2VjcmV0").unwrap(), "aes-256-gcm:secret");
    }

    #[test]
    fn parse_trojan_link() {
        let n = parse_link("trojan://pass123@example.com:443?sni=example.com#香港 01").unwrap();
        assert_eq!(n.name, "香港 01");
        let y = n.to_mihomo_yaml();
        assert!(y.contains("type: trojan"));
        assert!(y.contains("sni: \"example.com\""));
    }

    #[test]
    fn parse_ss_sip002() {
        let n = parse_link("ss://YWVzLTI1Ni1nY206c2VjcmV0@1.2.3.4:8388#节点A").unwrap();
        let y = n.to_mihomo_yaml();
        assert!(y.contains("cipher: \"aes-256-gcm\""));
        assert!(y.contains("port: 8388"));
    }

    #[test]
    fn vmess_is_rejected_with_reason() {
        let err = parse_link("vmess://abcdef").unwrap_err();
        assert!(err.contains("订阅链接"));
    }

    #[test]
    fn renders_singbox_outbound() {
        let n = parse_link("trojan://pass@example.com:443?sni=example.com#A").unwrap();
        let o = n.to_singbox_outbound();
        assert_eq!(o["type"], "trojan");
        assert_eq!(o["server_port"], 443);
        assert_eq!(o["tls"]["server_name"], "example.com");
    }

    #[test]
    fn trojan_skip_verify_is_nested_in_tls() {
        let n = parse_link("trojan://pass@example.com:443?allowInsecure=1#A").unwrap();
        let o = n.to_singbox_outbound();
        assert_eq!(o["tls"]["enabled"], true);
        assert_eq!(o["tls"]["insecure"], true);
        assert!(o.get("tls_insecure").is_none());
    }

    #[test]
    fn hysteria2_always_has_tls_even_without_sni() {
        let n = parse_link("hysteria2://pass@example.com:443?insecure=1#HY").unwrap();
        let o = n.to_singbox_outbound();
        assert_eq!(o["type"], "hysteria2");
        assert_eq!(o["tls"]["enabled"], true);
        assert_eq!(o["tls"]["insecure"], true);
        assert!(o["tls"].get("server_name").is_none());
        assert!(o.get("tls_insecure").is_none());
    }

    #[test]
    fn vless_reality_keeps_pbk_sid_and_fingerprint() {
        let link = "vless://7f7ae7cd-44e9-4668-90ff-3b2d2f81602d@example.com:33330?encryption=none&security=reality&sni=nintendo.com&fp=chrome&pbk=uZExs6-nWPiO4_B4Bgf4hHak35F17FRbsME227INQSY&sid=0510471945e03c40&type=tcp&flow=xtls-rprx-vision#R";
        let n = parse_link(link).unwrap();
        let o = n.to_singbox_outbound();
        assert_eq!(o["type"], "vless");
        assert_eq!(o["flow"], "xtls-rprx-vision");
        assert_eq!(o["tls"]["enabled"], true);
        assert_eq!(o["tls"]["server_name"], "nintendo.com");
        assert_eq!(o["tls"]["utls"]["fingerprint"], "chrome");
        assert_eq!(
            o["tls"]["reality"]["public_key"],
            "uZExs6-nWPiO4_B4Bgf4hHak35F17FRbsME227INQSY"
        );
        assert_eq!(o["tls"]["reality"]["short_id"], "0510471945e03c40");
        assert!(o.get("transport").is_none(), "tcp 不能写出 transport.type=tcp");
    }

    #[test]
    fn trojan_reality_keeps_sni_and_pbk() {
        let link = "trojan://pass@example.com:33320?security=reality&sni=www.senecahwc.com&fp=chrome&pbk=mEWtdes45miAsgLEQXVKD2418XnAQH8BU7Ce2yDQDGk&sid=c79c834f#T";
        let n = parse_link(link).unwrap();
        let o = n.to_singbox_outbound();
        assert_eq!(o["type"], "trojan");
        assert_eq!(o["tls"]["server_name"], "www.senecahwc.com");
        assert_eq!(
            o["tls"]["reality"]["public_key"],
            "mEWtdes45miAsgLEQXVKD2418XnAQH8BU7Ce2yDQDGk"
        );
        assert_eq!(o["tls"]["reality"]["short_id"], "c79c834f");
    }

    #[test]
    fn reality_without_pbk_is_rejected_instead_of_plain_tls() {
        let err =
            parse_link("vless://uuid@example.com:443?security=reality&sni=a.com#R").unwrap_err();
        assert!(err.contains("pbk"));
    }
}
