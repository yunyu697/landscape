//! 内核版本管理：查上游版本、多镜像测速下载、校验、原子替换与回滚。
//!
//! 这个功能必须在真实网络里成立，所以有三条硬要求：
//! 1. **GitHub 直连并不可靠** —— 有一张镜像表，下载前并发测速，按实测挑最快的一条；
//!    失败自动换下一条，不把「下载失败」留给用户自己折腾。
//! 2. **下载下来的东西必须是对的** —— 大小、sha256（GitHub API 的 digest）、
//!    gzip 完整性、以及新二进制自己报的版本号，四道校验任何一道不过都丢弃重来。
//! 3. **换内核不能把链路弄断** —— 先下载并校验完再停服，替换后起不来自动回滚；
//!    服务本来没在跑就不替它启动。

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use landscape_apps::runtime::Archive;
use landscape_apps::AppId;
use once_cell::sync::Lazy;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use super::runtime;

/// 镜像表。空串代表官方直连。顺序只作兜底，真正用哪条由测速结果决定。
///
/// 这些镜像只影响「下载安装包」这一步，不参与任何业务流量。
const MIRRORS: &[(&str, &str)] = &[
    ("github", ""),
    ("ghfast.top", "https://ghfast.top/"),
    ("gh-proxy.com", "https://gh-proxy.com/"),
    ("ghproxy.net", "https://ghproxy.net/"),
    ("moeyy", "https://github.moeyy.xyz/"),
    ("llkk", "https://gh.llkk.cc/"),
    ("ghproxy.cfd", "https://ghproxy.cfd/"),
    ("gitmirror", "https://hub.gitmirror.com/"),
];

const STABLE_TTL: u64 = 600;
const PREVIEW_TTL: u64 = 300;

// ---------------------------------------------------------------- 数据结构

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    Stable,
    Preview,
}

impl Channel {
    pub fn as_str(self) -> &'static str {
        match self {
            Channel::Stable => "stable",
            Channel::Preview => "preview",
        }
    }
    pub fn parse(s: &str) -> Result<Self, String> {
        match s.trim().to_ascii_lowercase().as_str() {
            "" | "stable" | "release" => Ok(Channel::Stable),
            "preview" | "prerelease" | "beta" | "alpha" => Ok(Channel::Preview),
            other => Err(format!("未知的更新通道：{other}")),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Asset {
    pub name: String,
    pub url: String,
    pub size: u64,
    #[serde(default)]
    pub sha256: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Release {
    pub tag: String,
    /// 展示用版本号，从 tag 或资产名里取出来的数字部分
    pub version: String,
    #[serde(default)]
    pub published_at: String,
    #[serde(default)]
    pub prerelease: bool,
    #[serde(default)]
    pub assets: Vec<Asset>,
    #[serde(default)]
    pub fetched_at: u64,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct JobState {
    pub running: bool,
    pub ok: Option<bool>,
    pub stage: String,
    /// 0..=100
    pub progress: u32,
    pub message: String,
    pub channel: String,
    pub from: Option<String>,
    pub to: Option<String>,
    pub mirror: Option<String>,
    pub mirrors: Vec<Value>,
    pub bytes: Option<u64>,
    pub sha256: Option<String>,
    pub started_at: u64,
    pub finished_at: Option<u64>,
    pub downtime_ms: Option<u64>,
    pub error: Option<String>,
}

static JOBS: Lazy<Mutex<HashMap<&'static str, Arc<Mutex<JobState>>>>> =
    Lazy::new(|| Mutex::new(HashMap::new()));

fn handle(kind: &'static str) -> Arc<Mutex<JobState>> {
    let mut m = JOBS.lock().unwrap();
    m.entry(kind)
        .or_insert_with(|| Arc::new(Mutex::new(JobState::default())))
        .clone()
}

fn set(h: &Arc<Mutex<JobState>>, f: impl FnOnce(&mut JobState)) {
    if let Ok(mut g) = h.lock() {
        f(&mut g);
    }
}

pub fn job_snapshot(id: AppId) -> Value {
    let h = handle(id.key());
    match h.lock() {
        Ok(g) => serde_json::to_value(&*g).unwrap_or_else(|_| json!({})),
        Err(_) => json!({ "running": false }),
    }
}

// ---------------------------------------------------------------- 小工具

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn cache_file(id: AppId) -> PathBuf {
    runtime::app_dir(id).join("kernel-cache.json")
}

fn download_file(id: AppId) -> PathBuf {
    runtime::app_dir(id).join(".kernel-download")
}

/// 从任意字符串里挑第一个 `数字.数字.数字` 形态的版本号。
///
/// 后缀只吃预发布词（alpha/beta/rc…）和它后面的短哈希，遇到 `-linux-amd64`、
/// `.gz` 这类东西就停 —— 否则 `sing-box-1.12.0-linux-amd64.tar.gz` 会被解析成
/// `1.12.0-linux-amd64`，后面拿它去比对二进制自报的版本号必然对不上。
fn pick_version(s: &str) -> Option<String> {
    let bytes: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < bytes.len() {
        if !bytes[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let start = i;
        let mut j = i;
        let mut dots = 0;
        while j < bytes.len() {
            let c = bytes[j];
            if c.is_ascii_digit() {
                j += 1;
            } else if c == '.' && dots < 2 {
                dots += 1;
                j += 1;
            } else {
                break;
            }
        }
        if dots != 2 {
            i = j.max(start + 1);
            continue;
        }

        let mut end = j;
        let mut seen_pre = false;
        loop {
            if end >= bytes.len() || bytes[end] != '-' {
                break;
            }
            let ts = end + 1;
            let mut te = ts;
            while te < bytes.len() && bytes[te].is_ascii_alphanumeric() {
                te += 1;
            }
            let tok: String = bytes[ts.min(te)..te].iter().collect::<String>().to_ascii_lowercase();
            if tok.is_empty() {
                break;
            }
            let is_pre = matches!(
                tok.as_str(),
                "alpha" | "beta" | "rc" | "dev" | "pre" | "preview" | "test" | "nightly"
            );
            let is_hash = seen_pre && tok.len() >= 6 && tok.chars().all(|c| c.is_ascii_hexdigit());
            if is_pre && !seen_pre {
                seen_pre = true;
                end = te;
                // -beta.1 这种带序号的
                if end + 1 < bytes.len() && bytes[end] == '.' && bytes[end + 1].is_ascii_digit() {
                    let mut k = end + 1;
                    while k < bytes.len() && (bytes[k].is_ascii_digit() || bytes[k] == '.') {
                        k += 1;
                    }
                    end = k;
                }
                continue;
            }
            if is_hash {
                end = te;
                continue;
            }
            break;
        }
        return Some(bytes[start..end].iter().collect());
    }
    None
}

/// 比对用的版本键：数字段 + 预发布词。`1.19.34-alpha-abc123` → `1.19.34-alpha`。
fn version_key(s: &str) -> Option<String> {
    let v = pick_version(s)?;
    let mut it = v.splitn(2, '-');
    let num = it.next().unwrap_or("").to_string();
    match it.next() {
        Some(pre) => Some(format!("{num}-{}", pre.to_ascii_lowercase())),
        None => Some(num),
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    let d = h.finalize();
    let mut out = String::with_capacity(d.len() * 2);
    for b in d.iter() {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

// ---------------------------------------------------------------- 上游版本

async fn fetch_json(path: &str, secs: u64) -> Result<String, String> {
    let mut last = String::from("没有可用通道");
    let urls = [
        format!("https://api.github.com{path}"),
        format!("https://gh-proxy.com/https://api.github.com{path}"),
        format!("https://ghfast.top/https://api.github.com{path}"),
    ];
    for url in urls {
        match runtime::curl_text(&url, secs).await {
            Ok(body) => {
                let head = body.trim_start();
                if head.starts_with('{') || head.starts_with('[') {
                    return Ok(body);
                }
                last = format!("{} 返回的不是 JSON：{}", url, head.chars().take(100).collect::<String>());
            }
            Err(e) => last = e,
        }
    }
    Err(last)
}

fn parse_release(v: &Value) -> Option<Release> {
    let tag = v["tag_name"].as_str()?.to_string();
    let assets: Vec<Asset> = v["assets"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|a| {
                    Some(Asset {
                        name: a["name"].as_str()?.to_string(),
                        url: a["browser_download_url"].as_str()?.to_string(),
                        size: a["size"].as_u64().unwrap_or(0),
                        sha256: a["digest"]
                            .as_str()
                            .map(|d| d.trim_start_matches("sha256:").to_ascii_lowercase())
                            .filter(|d| d.len() == 64),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let version = pick_version(tag.trim_start_matches('v'))
        .or_else(|| assets.iter().find_map(|a| pick_version(&a.name)))
        .unwrap_or_else(|| tag.clone());
    Some(Release {
        tag,
        version,
        published_at: v["published_at"].as_str().unwrap_or("").to_string(),
        prerelease: v["prerelease"].as_bool().unwrap_or(false),
        assets,
        fetched_at: now_secs(),
    })
}

fn read_cache(id: AppId) -> serde_json::Map<String, Value> {
    std::fs::read_to_string(cache_file(id))
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default()
}

fn write_cache(id: AppId, ch: Channel, rel: &Release) {
    let mut m = read_cache(id);
    m.insert(
        ch.as_str().to_string(),
        serde_json::to_value(rel).unwrap_or(Value::Null),
    );
    let path = cache_file(id);
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(text) = serde_json::to_string(&Value::Object(m)) {
        let _ = std::fs::write(path, text);
    }
}

/// 查上游版本。缓存没过期就直接用；接口挂了就退回过期缓存，别让界面变成空白。
pub async fn fetch_release(id: AppId, ch: Channel) -> Result<Release, String> {
    let Some(repo) = runtime::spec(id).github_repo else {
        return Err("这个应用不走 GitHub 发布，没有在线升级".to_string());
    };
    let cached = read_cache(id)
        .get(ch.as_str())
        .and_then(|v| serde_json::from_value::<Release>(v.clone()).ok());
    let ttl = match ch {
        Channel::Stable => STABLE_TTL,
        Channel::Preview => PREVIEW_TTL,
    };
    if let Some(c) = &cached {
        if now_secs().saturating_sub(c.fetched_at) < ttl {
            return Ok(c.clone());
        }
    }

    let fetched = async {
        match ch {
            Channel::Stable => {
                let body = fetch_json(&format!("/repos/{repo}/releases/latest"), 30).await?;
                let v: Value = serde_json::from_str(&body).map_err(|e| format!("解析 release 失败：{e}"))?;
                parse_release(&v).ok_or_else(|| "release 结构不认识".to_string())
            }
            Channel::Preview => {
                let body = fetch_json(&format!("/repos/{repo}/releases?per_page=30"), 30).await?;
                let arr: Vec<Value> = serde_json::from_str(&body).map_err(|e| format!("解析 releases 失败：{e}"))?;
                arr.iter()
                    .find(|v| {
                        v["prerelease"].as_bool().unwrap_or(false)
                            && !v["draft"].as_bool().unwrap_or(false)
                            && v["assets"].as_array().map(|a| !a.is_empty()).unwrap_or(false)
                    })
                    .and_then(parse_release)
                    .ok_or_else(|| format!("{repo} 没有可用的预览版"))
            }
        }
    }
    .await;

    match fetched {
        Ok(rel) => {
            write_cache(id, ch, &rel);
            Ok(rel)
        }
        Err(e) => cached.ok_or(e),
    }
}

// ---------------------------------------------------------------- 选资产

fn arch_tag() -> &'static str {
    match std::env::consts::ARCH {
        "x86_64" | "amd64" => "amd64",
        "aarch64" | "arm64" => "arm64",
        other => other,
    }
}

/// 从发布资产里挑本机要下的那个。
///
/// 刻意做成分数制而不是 `find`：同一个版本会同时有 `-v1` / `-v2` / `-go123` /
/// `-compatible` 一堆变体，先命中的不一定是想要的那一份。
pub fn pick_asset(id: AppId, rel: &Release) -> Option<Asset> {
    let arch = arch_tag();
    let tag = rel.tag.as_str();
    let mut best: Option<(i32, Asset)> = None;
    for a in &rel.assets {
        let n = a.name.to_ascii_lowercase();
        let score = match id {
            AppId::Mihomo => {
                if !n.starts_with("mihomo-linux-")
                    || !n.contains(&format!("-{arch}-"))
                    || !n.ends_with(".gz")
                    || n.contains("compatible")
                    || n.contains("go1")
                {
                    continue;
                }
                if n == format!("mihomo-linux-{arch}-{tag}.gz").to_ascii_lowercase() {
                    100
                } else if n == format!("mihomo-linux-{arch}-v1-{tag}.gz").to_ascii_lowercase() {
                    90
                } else {
                    50
                }
            }
            AppId::SingBox => {
                if !n.starts_with("sing-box-")
                    || !n.contains(&format!("linux-{arch}"))
                    || !n.ends_with(".tar.gz")
                {
                    continue;
                }
                if n.contains(&format!("-linux-{arch}.tar.gz")) {
                    90
                } else {
                    50
                }
            }
            AppId::Tailscale => continue,
        };
        if best.as_ref().map(|(s, _)| score > *s).unwrap_or(true) {
            best = Some((score, a.clone()));
        }
    }
    best.map(|(_, a)| a)
}

fn archive_of(id: AppId) -> Archive {
    match id {
        AppId::SingBox => Archive::TarGz,
        _ => Archive::Gz,
    }
}

// ---------------------------------------------------------------- 镜像测速

struct Mirror {
    name: String,
    url: String,
    proxy: Option<String>,
}

fn mirrors_for(id: AppId, asset: &Asset) -> Vec<Mirror> {
    let mut out: Vec<Mirror> = MIRRORS
        .iter()
        .map(|(name, prefix)| Mirror {
            name: name.to_string(),
            url: format!("{prefix}{}", asset.url),
            proxy: None,
        })
        .collect();
    // 最后一手：本机内核自己就是代理，官方直连和镜像都挂了时还能从它出去。
    // 只在端口确实在听时加进来，避免白白多等一轮超时。
    if let Some((host, port)) = runtime::spec(id).listen {
        if runtime::tcp_ok_blocking(host, port) {
            out.push(Mirror {
                name: "local-proxy".to_string(),
                url: asset.url.clone(),
                proxy: Some(format!("socks5h://{host}:{port}")),
            });
        }
    }
    out
}

async fn probe_one(m: &Mirror) -> Value {
    let mut args: Vec<String> = vec![
        "-sL".into(),
        "-m".into(),
        "6".into(),
        "--connect-timeout".into(),
        "4".into(),
        "-r".into(),
        "0-131071".into(),
        "-o".into(),
        "/dev/null".into(),
        "-w".into(),
        "%{http_code} %{size_download} %{time_starttransfer} %{time_total}".into(),
    ];
    if let Some(p) = &m.proxy {
        args.push("-x".into());
        args.push(p.clone());
    }
    args.push(m.url.clone());
    let refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    let (_, out, _) = runtime::run_timeout("curl", &refs, 12)
        .await
        .unwrap_or((-1, String::new(), String::new()));
    let parts: Vec<&str> = out.split_whitespace().collect();
    let code: u16 = parts.first().and_then(|s| s.parse().ok()).unwrap_or(0);
    let size: u64 = parts.get(1).and_then(|s| s.parse().ok()).unwrap_or(0);
    let ttfb: f64 = parts.get(2).and_then(|s| s.parse().ok()).unwrap_or(0.0);
    let total: f64 = parts.get(3).and_then(|s| s.parse().ok()).unwrap_or(0.0);
    let ok = matches!(code, 200 | 206) && size > 0 && total > 0.0;
    let bps = if ok { (size as f64 / total.max(0.001)) as u64 } else { 0 };
    json!({
        "name": m.name,
        "ok": ok,
        "http": code,
        "bytes": size,
        "ms": (ttfb * 1000.0).round() as u64,
        "bps": bps,
    })
}

/// 并发打一遍镜像，按实测吞吐排序。全挂也返回原顺序，让下载阶段再试一次。
async fn probe_mirrors(mirrors: &[Mirror], job: Option<&Arc<Mutex<JobState>>>) -> Vec<usize> {
    let futs = mirrors.iter().map(probe_one);
    let results = futures::future::join_all(futs).await;
    if let Some(h) = job {
        set(h, |s| s.mirrors = results.clone());
    }
    let mut idx: Vec<usize> = (0..mirrors.len()).collect();
    idx.sort_by_key(|i| {
        let r = &results[*i];
        let ok = r["ok"].as_bool().unwrap_or(false);
        let bps = r["bps"].as_u64().unwrap_or(0);
        // ok 的排前面，再按吞吐降序
        (if ok { 0u8 } else { 1u8 }, u64::MAX - bps)
    });
    idx
}

// ---------------------------------------------------------------- 下载 + 校验

fn verify_size_sha(asset: &Asset, path: &Path) -> Result<(), String> {
    let n = std::fs::metadata(path)
        .map_err(|e| format!("读不到下载文件：{e}"))?
        .len();
    if asset.size > 0 && n != asset.size {
        return Err(format!("大小不符：期望 {} 字节，实际 {n} 字节", asset.size));
    }
    let want = asset.sha256.clone();
    let bytes = std::fs::read(path).map_err(|e| format!("读取下载文件失败：{e}"))?;
    let got = sha256_hex(&bytes);
    if let Some(want) = want {
        if got != want {
            return Err(format!("sha256 不符：期望 {want}，实际 {got}"));
        }
    }
    Ok(())
}

/// 下载一个镜像到临时文件，带进度回调。
async fn download_from(
    m: &Mirror,
    asset: &Asset,
    dest: &Path,
    job: Option<&Arc<Mutex<JobState>>>,
) -> Result<(), String> {
    let _ = std::fs::remove_file(dest);
    if let Some(dir) = dest.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("创建下载目录失败：{e}"))?;
    }
    let dest_s = dest.to_string_lossy().to_string();
    let mut args: Vec<String> = vec![
        "-L".into(),
        "--fail".into(),
        "--connect-timeout".into(),
        "10".into(),
        "-m".into(),
        "600".into(),
        // 之前实测过：卡住的镜像会一直挂着不报错，靠这两条把它踢掉
        "--speed-limit".into(),
        "4096".into(),
        "--speed-time".into(),
        "20".into(),
        "-o".into(),
        dest_s.clone(),
    ];
    if let Some(p) = &m.proxy {
        args.push("-x".into());
        args.push(p.clone());
    }
    args.push(m.url.clone());
    let refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();

    // 后台盯着文件大小，用来给界面报进度。curl 自己只在结束时回一行。
    let mon = job.cloned().map(|h| {
        let p = dest.to_path_buf();
        let total = asset.size;
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_millis(400)).await;
                if let Ok(meta) = tokio::fs::metadata(&p).await {
                    let n = meta.len();
                    let pct = if total > 0 {
                        ((n.saturating_mul(88)) / total).min(88) as u32
                    } else {
                        0
                    };
                    set(&h, |s| {
                        s.bytes = Some(n);
                        s.progress = 6 + pct;
                    });
                }
            }
        })
    });

    let res = runtime::run_timeout("curl", &refs, 620).await;
    if let Some(m) = mon {
        m.abort();
    }
    let (code, _, err) = res?;
    if code != 0 {
        let _ = std::fs::remove_file(dest);
        return Err(format!("下载失败（curl {code}）：{}", err.trim().lines().next().unwrap_or("")));
    }
    Ok(())
}

/// 依次尝试镜像，每下完一份就校验，不过就删掉换下一个。
async fn fetch_asset(
    id: AppId,
    asset: &Asset,
    job: Option<&Arc<Mutex<JobState>>>,
) -> Result<(PathBuf, String), String> {
    if let Some(h) = job {
        set(h, |s| {
            s.stage = "probing".into();
            s.progress = 4;
            s.message = "并发测速挑选下载镜像".into();
        });
    }
    let mirrors = mirrors_for(id, asset);
    let order = probe_mirrors(&mirrors, job).await;
    let dest = download_file(id);
    let mut errs: Vec<String> = vec![];

    for (rank, i) in order.iter().enumerate() {
        let m = &mirrors[*i];
        if let Some(h) = job {
            set(h, |s| {
                s.stage = "downloading".into();
                s.mirror = Some(m.name.clone());
                s.progress = 6;
                s.message = format!("从 {} 下载（第 {} 条通道）", m.name, rank + 1);
            });
        }
        match download_from(m, asset, &dest, job).await {
            Ok(()) => {}
            Err(e) => {
                errs.push(format!("{}：{e}", m.name));
                continue;
            }
        }
        if let Some(h) = job {
            set(h, |s| {
                s.stage = "verifying".into();
                s.progress = 94;
                s.message = "校验文件完整性".into();
            });
        }
        let check = {
            let asset = asset.clone();
            let dest = dest.clone();
            tokio::task::spawn_blocking(move || verify_size_sha(&asset, &dest))
                .await
                .map_err(|e| format!("校验任务异常：{e}"))?
        };
        match check {
            Ok(()) => {
                if let Some(h) = job {
                    set(h, |s| {
                        s.sha256 = asset.sha256.clone();
                        s.bytes = Some(asset.size);
                        s.progress = 96;
                    });
                }
                return Ok((dest, m.name.clone()));
            }
            Err(e) => {
                errs.push(format!("{}：{e}", m.name));
                let _ = std::fs::remove_file(&dest);
            }
        }
    }
    Err(format!(
        "所有下载通道都失败了：{}",
        if errs.is_empty() { "没有可用镜像".to_string() } else { errs.join("；") }
    ))
}

/// 把下载到的包解出可执行文件到 `dest`，并做「新二进制能不能跑、版本对不对」这一关。
async fn unpack_and_check(id: AppId, archive: Archive, src: &Path, dest: &Path, expect: &str) -> Result<String, String> {
    let s = runtime::spec(id);
    let bin_name = s.binary;
    let dest_s = dest.to_string_lossy().to_string();
    let src_s = src.to_string_lossy().to_string();

    let script = match archive {
        Archive::Gz => format!("gzip -dc '{src_s}' > '{dest_s}'"),
        Archive::Raw => format!("cp '{src_s}' '{dest_s}'"),
        Archive::TarGz => {
            let tmp = runtime::app_dir(id).join(".kernel-unpack");
            let _ = std::fs::remove_dir_all(&tmp);
            std::fs::create_dir_all(&tmp).map_err(|e| format!("创建解包目录失败：{e}"))?;
            let tmp_s = tmp.to_string_lossy().to_string();
            format!(
                "tar -xzf '{src_s}' -C '{tmp_s}' && cp \"$(find '{tmp_s}' -type f -name '{bin_name}' -print -quit)\" '{dest_s}'"
            )
        }
    };
    let (code, _, err) = runtime::sh(&script).await?;
    if code != 0 || !dest.exists() {
        return Err(format!("解包失败：{}", err.trim().lines().next().unwrap_or("")));
    }
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(dest, std::fs::Permissions::from_mode(0o755))
            .map_err(|e| format!("设置可执行权限失败：{e}"))?;
    }

    let dest_s = dest.to_string_lossy().to_string();
    let args: Vec<&str> = match id {
        AppId::Mihomo => vec!["-v"],
        AppId::SingBox => vec!["version"],
        AppId::Tailscale => vec!["--version"],
    };
    let (code, out, err) = runtime::run_timeout(&dest_s, &args, 20).await?;
    if code != 0 {
        return Err(format!(
            "新二进制无法运行：{}",
            err.trim().lines().next().unwrap_or("没有输出")
        ));
    }
    let line = out
        .lines()
        .chain(err.lines())
        .map(|l| l.trim())
        .find(|l| !l.is_empty())
        .unwrap_or("")
        .to_string();
    if !expect.is_empty() {
        let key = version_key(expect).unwrap_or_else(|| expect.to_string());
        let lower = line.to_ascii_lowercase();
        let mut parts = key.splitn(2, '-');
        let num = parts.next().unwrap_or("");
        if !num.is_empty() && !lower.contains(num) {
            return Err(format!("版本对不上：期望 {num}，实际「{line}」"));
        }
        if let Some(pre) = parts.next() {
            let word = pre.split('.').next().unwrap_or(pre);
            if !lower.contains(word) {
                return Err(format!("通道对不上：期望 {word} 版，实际「{line}」"));
            }
        }
    }
    Ok(line)
}

// ---------------------------------------------------------------- 落盘

fn prune_backups(dir: &Path, bin: &str) {
    let mut baks: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| {
                    p.file_name()
                        .and_then(|n| n.to_str())
                        .map(|n| n.starts_with(&format!("{bin}.bak-")))
                        .unwrap_or(false)
                })
                .collect()
        })
        .unwrap_or_default();
    baks.sort();
    while baks.len() > 2 {
        let old = baks.remove(0);
        let _ = std::fs::remove_file(old);
    }
}

/// 停服 → 备份 → 换新 → 启服；起不来就换回旧的那份再启。
async fn swap_in(id: AppId, new_bin: &Path, job: Option<&Arc<Mutex<JobState>>>) -> Result<u64, String> {
    let s = runtime::spec(id);
    let bin = runtime::bin_path(id);
    let dir = runtime::app_dir(id);
    let bin_dir = bin.parent().map(Path::to_path_buf).unwrap_or_else(|| dir.clone());

    let (_, act, _) = runtime::run_timeout("systemctl", &["is-active", s.service], 10)
        .await
        .unwrap_or((-1, String::new(), String::new()));
    let was_active = landscape_apps::runtime::parse_active(&act);

    if let Some(h) = job {
        set(h, |st| {
            st.stage = "installing".into();
            st.progress = 97;
            st.message = if was_active { "停服并替换内核" } else { "替换内核" }.into();
        });
    }

    let t0 = Instant::now();
    if was_active {
        let (code, _, err) = runtime::run_timeout("systemctl", &["stop", s.service], 30).await?;
        if code != 0 {
            return Err(format!("停止服务失败：{}", err.trim()));
        }
    }

    let mut backup: Option<PathBuf> = None;
    if bin.exists() {
        let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
        let bak = bin_dir.join(format!("{}.bak-{stamp}", s.binary));
        std::fs::rename(&bin, &bak).map_err(|e| format!("备份旧内核失败：{e}"))?;
        prune_backups(&bin_dir, s.binary);
        backup = Some(bak);
    }
    if let Err(e) = std::fs::rename(new_bin, &bin) {
        // 新文件都没放上去，先把旧的还回去
        if let Some(b) = &backup {
            let _ = std::fs::rename(b, &bin);
        }
        return Err(format!("替换内核失败：{e}"));
    }

    if !was_active {
        return Ok(0);
    }

    let (code, _, err) = runtime::run_timeout("systemctl", &["start", s.service], 60).await?;
    if code != 0 {
        return rollback(&s.service, &bin, backup.as_ref(), format!("启动失败：{}", err.trim())).await;
    }
    let listening = runtime::wait_listening(id, 60).await;
    let alive = runtime::status(id).await["active"].as_bool().unwrap_or(false);
    if !listening && !alive {
        let tail = runtime::logs(id, 15).await;
        return rollback(
            &s.service,
            &bin,
            backup.as_ref(),
            format!("新内核没起来，已回滚。最近日志：\n{tail}"),
        )
        .await;
    }
    Ok(t0.elapsed().as_millis() as u64)
}

async fn rollback(
    service: &str,
    bin: &Path,
    backup: Option<&PathBuf>,
    reason: String,
) -> Result<u64, String> {
    let _ = runtime::run_timeout("systemctl", &["stop", service], 30).await;
    let _ = std::fs::remove_file(bin);
    if let Some(b) = backup {
        let _ = std::fs::rename(b, bin);
        let _ = runtime::run_timeout("systemctl", &["start", service], 60).await;
        Err(format!("{reason}\n旧内核已恢复并重新启动。"))
    } else {
        Err(format!("{reason}\n没有可回滚的旧内核。"))
    }
}

// ---------------------------------------------------------------- 对外：信息

/// 界面上「检查更新」要的全部信息。缓存命中时是毫秒级的。
pub async fn info(id: AppId, refresh: bool) -> Value {
    let installed = runtime::binary_version(id).await;
    let bin = runtime::bin_path(id);
    let size = std::fs::metadata(&bin).ok().map(|m| m.len());

    let mut out = json!({
        "kind": id.key(),
        "installed": {
            "version": installed.clone(),
            "binary": bin.to_string_lossy(),
            "size": size,
        },
        "job": job_snapshot(id),
    });

    if runtime::spec(id).github_repo.is_none() {
        out["supported"] = json!(false);
        out["reason"] = json!("这个应用不走 GitHub 发布，没有在线升级");
        return out;
    }
    out["supported"] = json!(true);

    if refresh {
        // 用户主动点「检查更新」：清掉缓存重查
        let _ = std::fs::remove_file(cache_file(id));
    }

    for ch in [Channel::Stable, Channel::Preview] {
        match fetch_release(id, ch).await {
            Ok(rel) => {
                let asset = pick_asset(id, &rel);
                let to = asset
                    .as_ref()
                    .and_then(|a| pick_version(&a.name))
                    .unwrap_or_else(|| rel.version.clone());
                // 「有没有更新」= 数字更新，或者同号但通道不同（正式版↔预览版）
                let newer = match &installed {
                    Some(cur) => {
                        let numeric = pick_version(cur).map(|c| compare_version(&to, &c) > 0).unwrap_or(true);
                        let key_diff = version_key(&to) != version_key(cur);
                        numeric || key_diff
                    }
                    None => true,
                };
                out[ch.as_str()] = json!({
                    "tag": rel.tag,
                    "version": to,
                    "published_at": rel.published_at,
                    "prerelease": rel.prerelease,
                    "size": asset.as_ref().map(|a| a.size),
                    "asset": asset.as_ref().map(|a| a.name.clone()),
                    "newer": newer,
                });
            }
            Err(e) => {
                out[ch.as_str()] = json!({ "error": e });
            }
        }
    }
    out
}

/// 只看数字段的比较；带后缀的（-alpha）视为比同号正式版新。
fn compare_version(a: &str, b: &str) -> i32 {
    let nums = |s: &str| -> Vec<u64> {
        s.split(|c: char| !c.is_ascii_digit())
            .filter(|p| !p.is_empty())
            .filter_map(|p| p.parse::<u64>().ok())
            .collect()
    };
    let (va, vb) = (nums(a), nums(b));
    for i in 0..va.len().max(vb.len()) {
        let x = va.get(i).copied().unwrap_or(0);
        let y = vb.get(i).copied().unwrap_or(0);
        if x != y {
            return if x > y { 1 } else { -1 };
        }
    }
    0
}

// ---------------------------------------------------------------- 对外：升级

pub fn start_upgrade(id: AppId, ch: Channel, force: bool) -> Result<Value, String> {
    if !matches!(id, AppId::Mihomo | AppId::SingBox) {
        return Err("这个应用没有可升级的内核".to_string());
    }
    let h = handle(id.key());
    {
        let mut s = h.lock().map_err(|_| "状态锁异常".to_string())?;
        if s.running {
            return Err("已经有一个升级在进行中".to_string());
        }
        *s = JobState {
            running: true,
            stage: "queued".into(),
            progress: 1,
            message: "准备升级".into(),
            channel: ch.as_str().to_string(),
            started_at: now_secs(),
            ..Default::default()
        };
    }
    let h2 = h.clone();
    tokio::spawn(async move { run_job(id, ch, force, h2).await });
    Ok(job_snapshot(id))
}

async fn run_job(id: AppId, ch: Channel, force: bool, h: Arc<Mutex<JobState>>) {
    let started = Instant::now();
    let r = run_job_inner(id, ch, force, &h).await;
    let ms = started.elapsed().as_millis() as u64;
    match r {
        Ok(v) => set(&h, |s| {
            s.running = false;
            s.ok = Some(true);
            s.finished_at = Some(now_secs());
            s.error = None;
            s.progress = 100;
            s.stage = "done".into();
            if v["skipped"].as_bool().unwrap_or(false) {
                s.message = "已是最新版本".into();
            } else if s.message.is_empty() {
                s.message = format!("完成（{ms} ms）");
            }
        }),
        Err(e) => set(&h, |s| {
            s.running = false;
            s.ok = Some(false);
            s.finished_at = Some(now_secs());
            s.stage = "failed".into();
            s.error = Some(e.clone());
            s.message = e;
        }),
    }
}

async fn run_job_inner(
    id: AppId,
    ch: Channel,
    force: bool,
    h: &Arc<Mutex<JobState>>,
) -> Result<Value, String> {
    set(h, |s| {
        s.stage = "resolving".into();
        s.progress = 2;
        s.message = "查询上游最新版本".into();
    });
    let rel = fetch_release(id, ch).await?;
    let asset = pick_asset(id, &rel).ok_or_else(|| format!("{} 没有本机架构的可用包", rel.tag))?;
    let to = pick_version(&asset.name).unwrap_or_else(|| rel.version.clone());
    let from = runtime::binary_version(id).await;

    set(h, |s| {
        s.to = Some(to.clone());
        s.from = from.clone();
        s.message = format!("上游 {}（{}）", to, rel.published_at);
    });

    if !force {
        if let Some(cur) = &from {
            if version_key(cur).is_some() && version_key(cur) == version_key(&to) {
                let cv = pick_version(cur).unwrap_or_else(|| cur.clone());
                set(h, |s| {
                    s.stage = "done".into();
                    s.progress = 100;
                    s.message = format!("已是最新的 {cv}");
                });
                return Ok(json!({ "skipped": true, "reason": "already_latest", "version": cv }));
            }
        }
    }

    let (pkg, mirror) = fetch_asset(id, &asset, Some(h)).await?;

    set(h, |s| {
        s.stage = "installing".into();
        s.progress = 96;
        s.message = "解包并自检新内核".into();
    });
    let tmp_bin = runtime::app_dir(id).join("bin").join(".kernel-next");
    let real = unpack_and_check(id, archive_of(id), &pkg, &tmp_bin, &to).await?;
    let _ = std::fs::remove_file(&pkg);
    set(h, |s| s.message = format!("新内核自检通过：{real}"));

    let downtime = swap_in(id, &tmp_bin, Some(h)).await?;
    let now = runtime::binary_version(id).await;

    set(h, |s| {
        s.stage = "done".into();
        s.progress = 100;
        s.downtime_ms = Some(downtime);
        s.message = format!("已升级到 {to}");
    });
    Ok(json!({
        "from": from,
        "to": to,
        "version": now,
        "mirror": mirror,
        "downtime_ms": downtime,
        "sha256": asset.sha256,
    }))
}

// ---------------------------------------------------------------- 对外：首次安装

/// 首次安装：默认装最新稳定版，自动测速挑镜像，装完自检。
pub async fn install_latest(id: AppId) -> Result<Value, String> {
    let bin = runtime::bin_path(id);
    if bin.exists() {
        return Ok(json!({
            "installed": true,
            "skipped": true,
            "binary": bin,
            "version": runtime::binary_version(id).await,
        }));
    }
    let rel = fetch_release(id, Channel::Stable).await?;
    let asset = pick_asset(id, &rel).ok_or_else(|| format!("{} 没有本机架构的可用包", rel.tag))?;
    let to = pick_version(&asset.name).unwrap_or_else(|| rel.version.clone());

    let (pkg, mirror) = fetch_asset(id, &asset, None).await?;
    let dest = runtime::app_dir(id).join("bin").join(".kernel-first");
    let real = unpack_and_check(id, archive_of(id), &pkg, &dest, &to).await?;
    let _ = std::fs::remove_file(&pkg);

    if let Some(dir) = bin.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("创建 bin 目录失败：{e}"))?;
    }
    std::fs::rename(&dest, &bin).map_err(|e| format!("安装内核失败：{e}"))?;
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755));
    }

    Ok(json!({
        "installed": true,
        "skipped": false,
        "binary": bin,
        "version": real,
        "source": mirror,
        "channel": "stable",
        "tag": rel.tag,
        "sha256": asset.sha256,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asset(name: &str) -> Asset {
        Asset {
            name: name.to_string(),
            url: format!("https://example.invalid/{name}"),
            size: 1,
            sha256: None,
        }
    }

    #[test]
    fn version_from_binary_banner() {
        assert_eq!(
            pick_version("Mihomo Meta v1.19.34 linux amd64 with go1.23.12").as_deref(),
            Some("1.19.34")
        );
        assert_eq!(pick_version("sing-box version 1.12.0").as_deref(), Some("1.12.0"));
        assert_eq!(pick_version("no digits here"), None);
    }

    #[test]
    fn version_from_asset_name_carries_suffix() {
        assert_eq!(
            pick_version("mihomo-linux-amd64-v1.19.34-alpha-abc1234.gz").as_deref(),
            Some("1.19.34-alpha-abc1234")
        );
        assert_eq!(
            pick_version("sing-box-1.12.0-linux-amd64.tar.gz").as_deref(),
            Some("1.12.0")
        );
    }

    #[test]
    fn version_compare_is_numeric() {
        assert_eq!(compare_version("1.19.34", "1.19.33"), 1);
        assert_eq!(compare_version("1.19.33", "1.19.34"), -1);
        assert_eq!(compare_version("1.9.2", "1.10.0"), -1);
        assert_eq!(compare_version("1.19.34", "1.19.34"), 0);
    }

    #[test]
    fn asset_pick_prefers_exact_over_variants() {
        let rel = Release {
            tag: "v1.19.34".into(),
            version: "1.19.34".into(),
            published_at: String::new(),
            prerelease: false,
            assets: vec![
                asset("mihomo-linux-amd64-compatible-v1.19.34.gz"),
                asset("mihomo-linux-amd64-v1-go123-v1.19.34.gz"),
                asset("mihomo-linux-amd64-v1-v1.19.34.gz"),
                asset("mihomo-linux-amd64-v1.19.34.gz"),
                asset("mihomo-linux-arm64-v1.19.34.gz"),
                asset("mihomo-windows-amd64-v1.19.34.zip"),
            ],
            fetched_at: 0,
        };
        let picked = pick_asset(AppId::Mihomo, &rel).expect("should pick");
        assert_eq!(picked.name, "mihomo-linux-amd64-v1.19.34.gz");
    }

    #[test]
    fn asset_pick_skips_foreign_arch() {
        let rel = Release {
            tag: "v1.19.34".into(),
            version: "1.19.34".into(),
            published_at: String::new(),
            prerelease: false,
            assets: vec![asset("mihomo-linux-arm64-v1.19.34.gz")],
            fetched_at: 0,
        };
        // 本机若是 amd64，就不该挑到 arm64 的包
        if arch_tag() == "amd64" {
            assert!(pick_asset(AppId::Mihomo, &rel).is_none());
        }
    }

    #[test]
    fn sha256_matches_known_vector() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
