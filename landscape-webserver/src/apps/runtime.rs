//! 应用的进程托管：下载二进制、写 systemd 单元、启停、回读状态、跑探测。
//!
//! 判断标准只有一条：**用户点一下「启用」之后，链路真的能用**。
//! 所以这里把「安装 → 起服务 → 探测 → 报告」串成一次动作，
//! 失败就当场说清楚卡在哪一步，而不是让用户去翻 journal。

use std::path::PathBuf;
use std::time::Duration;

use landscape_apps::runtime::{self as rt, Archive, RuntimeSpec};
use landscape_apps::AppId;
use landscape_common::args::LAND_HOME_PATH;
use serde_json::json;
use tokio::process::Command;

pub fn spec(id: AppId) -> RuntimeSpec {
    rt::spec(id)
}

pub fn app_dir(id: AppId) -> PathBuf {
    LAND_HOME_PATH.join("apps").join(id.key())
}

fn bin_dir(id: AppId) -> PathBuf {
    app_dir(id).join("bin")
}

fn bin_path(id: AppId) -> PathBuf {
    bin_dir(id).join(spec(id).binary)
}

fn unit_path(id: AppId) -> PathBuf {
    PathBuf::from("/etc/systemd/system").join(spec(id).service)
}

/// 让内核自己读一遍新写出来的配置，返回第一个错误（None = 通过）。
///
/// 这一步只回答「内核认不认这份文件」，不回答「这台机器能不能起」——
/// 所以它不能替代启动自检，但能在写盘当场就把坏配置拦下来，
/// 不至于先写坏、再重启、再靠人回滚（DP-07）。
/// 二进制还没装时不校验：允许用户先把配置配好，之后才启用。
pub async fn validate_config(id: AppId, config: &std::path::Path) -> Option<String> {
    let bin = bin_path(id);
    if !bin.is_file() {
        return None;
    }
    let cfg = config.to_string_lossy().to_string();
    let dir = app_dir(id).to_string_lossy().to_string();
    let bin_s = bin.to_string_lossy().to_string();
    let args: Vec<&str> = match id {
        AppId::Mihomo => vec!["-t", "-f", &cfg, "-d", &dir],
        AppId::SingBox => vec!["check", "-c", &cfg, "-D", &dir],
        _ => return None,
    };
    let (code, out, err) = match run_timeout(&bin_s, &args, 20).await {
        Ok(v) => v,
        Err(e) => return Some(e),
    };
    if code == 0 {
        return None;
    }
    // 内核的诊断都在 stdout / stderr 里，取最后几行就够定位，别整段塞给界面
    let raw = if err.trim().is_empty() { out } else { err };
    let tail: Vec<&str> = raw.lines().filter(|l| !l.trim().is_empty()).collect();
    let keep = tail.len().saturating_sub(4);
    Some(tail[keep..].join(" / "))
}

// ---------------------------------------------------------------- 命令执行

async fn run_timeout(
    program: &str,
    args: &[&str],
    secs: u64,
) -> Result<(i32, String, String), String> {
    let fut = Command::new(program).args(args).output();
    let out = tokio::time::timeout(Duration::from_secs(secs), fut)
        .await
        .map_err(|_| format!("{program} 执行超时（{secs}s）"))?
        .map_err(|e| format!("{program} 无法执行：{e}"))?;
    Ok((
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    ))
}

async fn run(program: &str, args: &[&str]) -> Result<(i32, String, String), String> {
    run_timeout(program, args, 60).await
}

/// 走 shell 的分支只用于解压这类固定字符串，路径全部由服务端拼，不拼用户输入。
async fn sh(script: &str) -> Result<(i32, String, String), String> {
    let fut = Command::new("sh").arg("-c").arg(script).output();
    let out = tokio::time::timeout(Duration::from_secs(180), fut)
        .await
        .map_err(|_| "解压超时".to_string())?
        .map_err(|e| format!("shell 无法执行：{e}"))?;
    Ok((
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    ))
}

// ---------------------------------------------------------------- 安装

/// 已装就跳过；没装就按官方来源下载并解出可执行文件。
pub async fn ensure_binary(id: AppId) -> Result<serde_json::Value, String> {
    let s = spec(id);
    let bin = bin_path(id);
    if bin.exists() {
        return Ok(json!({
            "installed": true,
            "skipped": true,
            "binary": bin,
            "version": binary_version(id).await,
        }));
    }
    std::fs::create_dir_all(bin_dir(id)).map_err(|e| format!("创建目录失败：{e}"))?;
    let tmp = std::env::temp_dir().join(format!("landscape-app-{}", id.key()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).map_err(|e| format!("创建临时目录失败：{e}"))?;

    let builtin_arch = std::env::consts::ARCH;
    let (pkg_file, url, archive) = match id {
        AppId::Tailscale => {
            let html = curl_text("https://pkgs.tailscale.com/stable/", 30).await?;
            let (ver, url) = rt::pick_tailscale_tarball(&html, builtin_arch)
                .ok_or_else(|| "Tailscale 下载页里没找到可用的 linux 包".to_string())?;
            let file = tmp.join(format!("tailscale_{ver}.tgz"));
            (file, url, Archive::TarGz)
        }
        _ => {
            let repo = s.github_repo.ok_or_else(|| "缺少下载来源".to_string())?;
            let api = format!("https://api.github.com/repos/{repo}/releases/latest");
            let body = curl_text(&api, 30).await?;
            let v: serde_json::Value =
                serde_json::from_str(&body).map_err(|e| format!("解析 release 失败：{e}"))?;
            let assets: Vec<(String, String)> = v["assets"]
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .filter_map(|a| {
                            Some((
                                a["name"].as_str()?.to_string(),
                                a["browser_download_url"].as_str()?.to_string(),
                            ))
                        })
                        .collect()
                })
                .unwrap_or_default();
            let (url, name, kind) = rt::pick_github_asset(id, builtin_arch, &assets)
                .ok_or_else(|| format!("release 里没有匹配 {builtin_arch} 的包"))?;
            (tmp.join(name), url, kind)
        }
    };

    let dest = pkg_file.to_string_lossy().to_string();
    let (code, _, err) = run_timeout("curl", &["-L", "--fail", "-s", "-S", "-o", &dest, &url], 300)
        .await?;
    if code != 0 {
        return Err(format!("下载失败（curl {code}）：{}", err.trim()));
    }

    let bin_s = bin.to_string_lossy().to_string();
    let pkg_s = pkg_file.to_string_lossy().to_string();
    let script = match archive {
        Archive::Gz => format!("gzip -dc '{pkg_s}' > '{bin_s}' && chmod +x '{bin_s}'"),
        Archive::Raw => format!("cp '{pkg_s}' '{bin_s}' && chmod +x '{bin_s}'"),
        Archive::TarGz => {
            let dir_s = tmp.to_string_lossy().to_string();
            let mut extra = String::new();
            if let Some(e) = s.extra_binary {
                let e_path = bin_dir(id).join(e).to_string_lossy().to_string();
                extra = format!(
                    " && cp \"$(find '{dir_s}' -type f -name '{e}' -print -quit)\" '{e_path}' && chmod +x '{e_path}'"
                );
            }
            format!(
                "tar -xzf '{pkg_s}' -C '{dir_s}' && cp \"$(find '{dir_s}' -type f -name '{binary}' -print -quit)\" '{bin_s}' && chmod +x '{bin_s}'{extra}",
                binary = s.binary
            )
        }
    };
    let (code, _, err) = sh(&script).await?;
    if code != 0 || !bin.exists() {
        return Err(format!("解包失败：{}", err.trim()));
    }
    let _ = std::fs::remove_dir_all(&tmp);

    Ok(json!({
        "installed": true,
        "skipped": false,
        "binary": bin,
        "source": url,
        "version": binary_version(id).await,
    }))
}

async fn curl_text(url: &str, secs: u64) -> Result<String, String> {
    let (code, out, err) =
        run_timeout("curl", &["-L", "-s", "-S", "-m", &secs.to_string(), url], secs + 5).await?;
    if code != 0 {
        return Err(format!("请求 {url} 失败（curl {code}）：{}", err.trim()));
    }
    Ok(out)
}

async fn binary_version(id: AppId) -> Option<String> {
    let bin = bin_path(id).to_string_lossy().to_string();
    let args: &[&str] = match id {
        AppId::Mihomo => &["-v"],
        AppId::SingBox => &["version"],
        AppId::Tailscale => &["--version"],
    };
    let (code, out, err) = run(&bin, args).await.ok()?;
    if code != 0 {
        return None;
    }
    rt::parse_version_line(&out).or_else(|| rt::parse_version_line(&err))
}

// ---------------------------------------------------------------- 状态

async fn tcp_ok(host: &str, port: u16) -> bool {
    let addr = format!("{host}:{port}");
    matches!(
        tokio::time::timeout(Duration::from_millis(1200), tokio::net::TcpStream::connect(&addr)).await,
        Ok(Ok(_))
    )
}

pub async fn status(id: AppId) -> serde_json::Value {
    let s = spec(id);
    let bin = bin_path(id);
    let installed = bin.exists();
    let (_, active_out, _) = run("systemctl", &["is-active", s.service])
        .await
        .unwrap_or((-1, String::new(), String::new()));
    let active = rt::parse_active(&active_out);
    let (_, enabled_out, _) = run("systemctl", &["is-enabled", s.service])
        .await
        .unwrap_or((-1, String::new(), String::new()));
    let enabled = enabled_out.trim() == "enabled";
    let listening = match s.listen {
        Some((h, p)) => tcp_ok(h, p).await,
        None => false,
    };
    json!({
        "kind": id.key(),
        "service": s.service,
        "installed": installed,
        "binary": bin,
        "version": if installed { binary_version(id).await } else { None },
        "active": active,
        "enabled": enabled,
        "listening": listening,
        "listen": s.listen.map(|(h, p)| format!("{h}:{p}")),
    })
}

/// 端口起来之前不算启动成功，最多等 `secs` 秒。
async fn wait_listening(id: AppId, secs: u64) -> bool {
    let Some((h, p)) = spec(id).listen else {
        tokio::time::sleep(Duration::from_secs(2)).await;
        return true;
    };
    for _ in 0..(secs * 2) {
        if tcp_ok(h, p).await {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    false
}

// ---------------------------------------------------------------- 启停

/// 写单元 → reload → enable → restart，并等端口真的在听。
pub async fn start(id: AppId) -> Result<serde_json::Value, String> {
    let s = spec(id);
    let dir = app_dir(id);
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建目录失败：{e}"))?;
    let unit = rt::unit_file(&s, &dir.to_string_lossy());
    let unit_file_path = unit_path(id);
    std::fs::write(&unit_file_path, unit)
        .map_err(|e| format!("写 {} 失败：{e}", unit_file_path.display()))?;

    let svc = s.service;
    let (code, _, err) = run("systemctl", &["daemon-reload"]).await?;
    if code != 0 {
        return Err(format!("daemon-reload 失败：{}", err.trim()));
    }
    let (_, _, _) = run("systemctl", &["enable", svc]).await?;
    let (code, _, err) = run("systemctl", &["restart", svc]).await?;
    if code != 0 {
        return Err(format!("启动失败：{}", err.trim()));
    }
    // 首次启动要下 GeoSite.dat / MMDB，实测 24 秒左右，这里给足 60 秒。
    let listening = wait_listening(id, 60).await;
    if !listening && matches!(id, AppId::Mihomo | AppId::SingBox) {
        // 进程还活着就当成「在初始化」，进程死了才是配置有错。
        let st = status(id).await;
        if !st["active"].as_bool().unwrap_or(false) {
            let tail = logs(id, 20).await;
            return Err(format!("服务没起来，通常是配置有错。最近日志：\n{tail}"));
        }
    }
    // Tailscale 还差最后一步：真正登录。命令是 argv 形式，不经 shell。
    // 登录属于「跑起来」的一部分，所以放在 start 里，而不是启用时。
    let login = if id == AppId::Tailscale {
        Some(match run_tailscale_login().await {
            Ok(detail) => json!({ "ok": true, "detail": detail }),
            Err(e) => json!({ "ok": false, "detail": e }),
        })
    } else {
        None
    };
    Ok(json!({ "started": true, "listening": listening, "login": login }))
}

pub async fn stop(id: AppId) -> Result<serde_json::Value, String> {
    let (code, _, err) = run("systemctl", &["stop", spec(id).service]).await?;
    if code != 0 {
        return Err(format!("停止失败：{}", err.trim()));
    }
    Ok(json!({ "stopped": true }))
}

pub async fn disable(id: AppId) -> Result<serde_json::Value, String> {
    let (code, _, err) = run("systemctl", &["disable", "--now", spec(id).service]).await?;
    if code != 0 {
        return Err(format!("关闭失败：{}", err.trim()));
    }
    Ok(json!({ "disabled": true }))
}

pub async fn logs(id: AppId, lines: usize) -> String {
    let n = format!("-n{lines}");
    let (_, out, _) = run(
        "journalctl",
        &["-u", spec(id).service, &n, "--no-pager", "-o", "cat"],
    )
    .await
    .unwrap_or((-1, String::new(), String::new()));
    out
}

// ---------------------------------------------------------------- 探测

/// 通过代理访问一个地址，返回 (是否成功, 细节, 毫秒)。
async fn curl_via_proxy(port: u16, url: &str) -> (bool, String, u64) {
    let proxy = format!("http://127.0.0.1:{port}");
    let fmt = "\n__META__%{http_code} %{time_total}";
    let (code, out, err) = run_timeout(
        "curl",
        &["-s", "-m", "10", "-x", &proxy, "-w", fmt, url],
        "15".parse::<u64>().unwrap_or(15),
    )
    .await
    .unwrap_or((-1, String::new(), String::new()));

    let (body, meta) = match out.rsplit_once("__META__") {
        Some((b, m)) => (b.trim().to_string(), m.trim().to_string()),
        None => (out.trim().to_string(), String::new()),
    };
    let mut parts = meta.split_whitespace();
    let http: u16 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let secs: f64 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
    let ok = code == 0 && http != 0 && http < 400;
    let ms = (secs * 1000.0).round() as u64;
    let detail = if ok {
        format!("HTTP {http} · {ms} ms")
    } else if code != 0 {
        format!("失败：{}", err.lines().next().unwrap_or("连接不上代理").trim())
    } else {
        format!("HTTP {http}")
    };
    let _ = body;
    (ok, detail, ms)
}

/// 跑完一个应用声明的全部探测。`running` 为假时直接给出明确的失败原因。
pub async fn probes(id: AppId) -> Vec<serde_json::Value> {
    let s = spec(id);
    let defs = rt::probe_defs(id);
    let st = status(id).await;
    let active = st["active"].as_bool().unwrap_or(false);

    let mut out = vec![];
    for d in defs {
        let value = match (s.listen, d.url) {
            (Some((_, port)), None) => {
                let ok = tcp_ok("127.0.0.1", port).await;
                json!({
                    "key": d.key, "label": d.label, "ok": ok,
                    "detail": if ok { format!("127.0.0.1:{port} 在听") } else { format!("127.0.0.1:{port} 没有响应") },
                })
            }
            (Some((_, port)), Some(url)) => {
                if !active {
                    json!({ "key": d.key, "label": d.label, "ok": false, "detail": "服务未运行" })
                } else if d.key == "location" {
                    let proxy = format!("http://127.0.0.1:{port}");
                    let (code, body, _) =
                        run_timeout("curl", &["-s", "-m", "10", "-x", &proxy, url], 15)
                            .await
                            .unwrap_or((-1, String::new(), String::new()));
                    if code != 0 {
                        json!({ "key": d.key, "label": d.label, "ok": false, "detail": "取不到出口信息" })
                    } else {
                        let v: serde_json::Value =
                            serde_json::from_str(&body).unwrap_or(serde_json::Value::Null);
                        let country = v["country"].as_str().unwrap_or("");
                        let city = v["city"].as_str().unwrap_or("");
                        let ip = v["ip"].as_str().unwrap_or("");
                        let ok = !ip.is_empty();
                        let detail = if ok {
                            [country, city, ip]
                                .iter()
                                .filter(|s| !s.is_empty())
                                .cloned()
                                .collect::<Vec<_>>()
                                .join(" · ")
                        } else {
                            "取不到出口信息".to_string()
                        };
                        json!({ "key": d.key, "label": d.label, "ok": ok, "detail": detail })
                    }
                } else {
                    let (ok, detail, ms) = curl_via_proxy(port, url).await;
                    json!({ "key": d.key, "label": d.label, "ok": ok, "detail": detail, "ms": ms })
                }
            }
            (None, _) => {
                json!({ "key": d.key, "label": d.label, "ok": active, "detail": if active { "在跑" } else { "未运行" } })
            }
        };
        out.push(value);
    }
    out
}

// ---------------------------------------------------------------- 启用与卸载

/// 只登记、不启动：装本体 → 写单元 → daemon-reload。
///
/// 不 `systemctl enable`，也不 restart：开机自启只在「真正启动成功过」之后由 start() 写，
/// 没跑过的应用不该出现在开机自启里。
pub async fn activate(id: AppId) -> Result<serde_json::Value, String> {
    let mut steps = vec![];
    let installed = ensure_binary(id).await?;
    steps.push(json!({
        "name": "安装",
        "ok": true,
        "detail": if installed["skipped"].as_bool().unwrap_or(false) {
            format!("已存在：{}", installed["version"].as_str().unwrap_or("未知版本"))
        } else {
            "已下载并解出可执行文件".to_string()
        },
    }));

    // Tailscale 走命令行计划，没有常驻单元文件。
    if id != AppId::Tailscale {
        let s = spec(id);
        let dir = app_dir(id);
        std::fs::create_dir_all(&dir).map_err(|e| format!("创建目录失败：{e}"))?;
        let unit = rt::unit_file(&s, &dir.to_string_lossy());
        let unit_file_path = unit_path(id);
        std::fs::write(&unit_file_path, unit)
            .map_err(|e| format!("写 {} 失败：{e}", unit_file_path.display()))?;
        let (code, _, err) = run("systemctl", &["daemon-reload"]).await?;
        if code != 0 {
            return Err(format!("daemon-reload 失败：{}", err.trim()));
        }
        steps.push(json!({ "name": "登记", "ok": true, "detail": "单元文件已就位，等待手动启动" }));
    }

    Ok(json!({
        "steps": steps,
        "activated": true,
        "running": status(id).await["active"],
    }))
}

/// 卸载：先停，再删这个应用自己的目录（配置、原件、state 都在里面）。
/// 停失败也继续删——用户要的是「它不在了」，卡在停这一步反而删不掉。
pub async fn uninstall(id: AppId) -> Result<serde_json::Value, String> {
    let _ = disable(id).await;
    let dir = app_dir(id);
    let existed = dir.exists();
    if existed {
        std::fs::remove_dir_all(&dir).map_err(|e| format!("删除 {} 失败：{e}", dir.display()))?;
    }
    // 单元文件不属于 app 目录，单独收掉，否则 systemctl 里还留一个死单元。
    let unit_file_path = unit_path(id);
    if unit_file_path.exists() {
        let _ = std::fs::remove_file(&unit_file_path);
        let _ = run("systemctl", &["daemon-reload"]).await;
    }
    Ok(json!({ "removed": existed, "dir": dir.to_string_lossy() }))
}

// ---------------------------------------------------------------- Tailscale 登录

async fn run_tailscale_login() -> Result<String, String> {
    let raw = std::fs::read_to_string(app_dir(AppId::Tailscale).join("profile.json"))
        .map_err(|_| "还没有保存 Tailscale 配置".to_string())?;
    let profile: landscape_apps::TailscaleProfile =
        serde_json::from_str(&raw).map_err(|e| format!("配置无法解析：{e}"))?;
    let plan = landscape_apps::tailscale_plan(&profile);

    let cli = bin_dir(AppId::Tailscale).join("tailscale");
    let cli_s = cli.to_string_lossy().to_string();
    let socket = app_dir(AppId::Tailscale).join("tailscaled.sock");
    let socket_s = socket.to_string_lossy().to_string();

    let mut notes = vec![];
    for cmd in plan.commands {
        let mut args: Vec<String> = cmd.args.clone();
        // 让 CLI 连到我们自己起的 tailscaled，而不是系统的默认 socket
        args.insert(0, format!("--socket={socket_s}"));
        let refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
        let (code, out, err) = run_timeout(&cli_s, &refs, 60).await?;
        if code != 0 {
            return Err(format!("{} 失败：{}", cmd.program, err.trim()));
        }
        let line = out.lines().find(|l| !l.trim().is_empty()).unwrap_or("").trim().to_string();
        if !line.is_empty() {
            notes.push(line);
        }
    }
    Ok(if notes.is_empty() { "已执行登录命令".into() } else { notes.join(" / ") })
}
