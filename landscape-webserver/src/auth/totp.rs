//! 登录两步验证（TOTP，RFC 6238）。
//!
//! 只用一个文件存状态：`<LAND_HOME_PATH>/totp.json`，写入时权限 0600。
//! 登录时每次读盘，所以 SSH 应急重置就是删掉这个文件，不需要重启服务：
//!
//! ```sh
//! rm -f /root/.landscape-router/totp.json
//! ```

use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use hmac::{Hmac, KeyInit, Mac};
use once_cell::sync::Lazy;
use rand::RngExt;
use serde::{Deserialize, Serialize};
use sha1::Sha1;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

use landscape_common::args::LAND_HOME_PATH;

const TOTP_FILE: &str = "totp.json";
const STEP: u64 = 30;
const DIGITS: u32 = 6;
/// 允许的时钟漂移：前后各一个窗口。
const SKEW_STEPS: i64 = 1;
const RECOVERY_COUNT: usize = 10;
/// 待确认的 secret 只在内存里放 10 分钟，避免未完成的绑定覆盖已启用的状态。
const PENDING_TTL: u64 = 600;

type HmacSha1 = Hmac<Sha1>;

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct TotpStore {
    /// base32（无填充）
    pub secret: String,
    /// 恢复码的 sha256 十六进制，用掉一个删一个
    pub recovery: Vec<String>,
    pub enabled_at: u64,
}

static FILE_LOCK: Lazy<Mutex<()>> = Lazy::new(|| Mutex::new(()));
static PENDING: Lazy<Mutex<Option<(String, u64)>>> = Lazy::new(|| Mutex::new(None));

pub fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub fn store_path() -> PathBuf {
    LAND_HOME_PATH.join(TOTP_FILE)
}

pub fn load() -> Option<TotpStore> {
    let raw = fs::read_to_string(store_path()).ok()?;
    let store: TotpStore = serde_json::from_str(&raw).ok()?;
    if store.secret.is_empty() { None } else { Some(store) }
}

pub fn is_enabled() -> bool {
    load().is_some()
}

pub fn delete() -> std::io::Result<()> {
    match fs::remove_file(store_path()) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

fn write_store(store: &TotpStore) -> std::io::Result<()> {
    let path = store_path();
    let tmp = path.with_extension("json.tmp");
    let data = serde_json::to_vec_pretty(store)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    {
        let mut file = fs::OpenOptions::new().create(true).write(true).truncate(true).open(&tmp)?;
        file.set_permissions(fs::Permissions::from_mode(0o600))?;
        file.write_all(&data)?;
        file.sync_all()?;
    }
    fs::rename(&tmp, &path)?;
    Ok(())
}

// ---------------- base32 ----------------

const ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

pub fn base32_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity((data.len() * 8).div_ceil(5));
    let mut buffer: u32 = 0;
    let mut bits: u32 = 0;
    for &byte in data {
        buffer = (buffer << 8) | byte as u32;
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(ALPHABET[((buffer >> bits) & 0x1f) as usize] as char);
        }
    }
    if bits > 0 {
        out.push(ALPHABET[((buffer << (5 - bits)) & 0x1f) as usize] as char);
    }
    out
}

pub fn base32_decode(input: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut buffer: u32 = 0;
    let mut bits: u32 = 0;
    for ch in input.chars() {
        let ch = ch.to_ascii_uppercase();
        if ch == '=' || ch == ' ' || ch == '-' {
            continue;
        }
        let value = ALPHABET.iter().position(|&c| c as char == ch)? as u32;
        buffer = (buffer << 5) | value;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push(((buffer >> bits) & 0xff) as u8);
        }
    }
    Some(out)
}

fn random_bytes(len: usize) -> Vec<u8> {
    let mut buf = vec![0u8; len];
    let mut rng = rand::rng();
    for byte in buf.iter_mut() {
        *byte = rng.random::<u8>();
    }
    buf
}

fn random_base32(len_bytes: usize) -> String {
    base32_encode(&random_bytes(len_bytes))
}

fn sha256_hex(input: &str) -> String {
    let digest = Sha256::digest(input.as_bytes());
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

// ---------------- TOTP ----------------

pub fn code_at(secret_b32: &str, step: u64) -> Option<String> {
    let key = base32_decode(secret_b32)?;
    let mut mac = HmacSha1::new_from_slice(&key).ok()?;
    mac.update(&step.to_be_bytes());
    let tag = mac.finalize().into_bytes();
    let offset = (tag[19] & 0x0f) as usize;
    let binary = ((tag[offset] as u32 & 0x7f) << 24)
        | ((tag[offset + 1] as u32) << 16)
        | ((tag[offset + 2] as u32) << 8)
        | (tag[offset + 3] as u32);
    let modulo = 10u32.pow(DIGITS);
    Some(format!("{:0width$}", binary % modulo, width = DIGITS as usize))
}

fn digits_only(input: &str) -> String {
    input.chars().filter(|c| c.is_ascii_digit()).collect()
}

pub fn verify_code(secret_b32: &str, code: &str) -> bool {
    let code = digits_only(code);
    if code.len() != DIGITS as usize {
        return false;
    }
    let current = (now_secs() / STEP) as i64;
    for drift in -SKEW_STEPS..=SKEW_STEPS {
        let step = current + drift;
        if step < 0 {
            continue;
        }
        if let Some(expected) = code_at(secret_b32, step as u64)
            && bool::from(expected.as_bytes().ct_eq(code.as_bytes()))
        {
            return true;
        }
    }
    false
}

// ---------------- 绑定 / 恢复码 ----------------

/// 生成待确认的 secret 与 otpauth URI（只在内存里，确认后才落盘）。
pub fn start_setup(user: &str) -> (String, String) {
    let secret = random_base32(20);
    *PENDING.lock().unwrap_or_else(|e| e.into_inner()) = Some((secret.clone(), now_secs()));
    let label = format!("Landscape:{user}");
    let label = label.replace(':', "%3A").replace(' ', "%20");
    let uri = format!(
        "otpauth://totp/{label}?secret={secret}&issuer=Landscape&algorithm=SHA1&digits={DIGITS}&period={STEP}"
    );
    (secret, uri)
}

pub fn pending_secret() -> Option<String> {
    let mut guard = PENDING.lock().unwrap_or_else(|e| e.into_inner());
    match guard.as_ref() {
        Some((secret, created)) if now_secs().saturating_sub(*created) <= PENDING_TTL => {
            Some(secret.clone())
        }
        Some(_) => {
            *guard = None;
            None
        }
        None => None,
    }
}

pub fn discard_pending() {
    *PENDING.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

fn new_recovery_codes() -> Vec<String> {
    (0..RECOVERY_COUNT)
        .map(|_| {
            let raw = random_base32(5); // 8 个 base32 字符
            format!("{}-{}", &raw[..4], &raw[4..8])
        })
        .collect()
}

/// 用一次有效 6 位码确认绑定，返回明文的恢复码（只此一次）。
pub fn enable(code: &str) -> Result<Vec<String>, TotpError> {
    let secret = pending_secret().ok_or(TotpError::SetupExpired)?;
    if !verify_code(&secret, code) {
        return Err(TotpError::InvalidCode);
    }
    let codes = new_recovery_codes();
    let store = TotpStore {
        secret,
        recovery: codes.iter().map(|c| sha256_hex(c)).collect(),
        enabled_at: now_secs(),
    };
    write_store(&store).map_err(|_| TotpError::StoreFailed)?;
    discard_pending();
    Ok(codes)
}

pub fn disable() -> Result<(), TotpError> {
    delete().map_err(|_| TotpError::StoreFailed)?;
    discard_pending();
    Ok(())
}

/// 登录时校验收到的码：6 位数字走 TOTP，其它形态尝试一次性恢复码。
pub enum Redeem {
    None,
    Code,
    Recovery,
}

pub fn redeem(code: &str) -> Redeem {
    let Some(store) = load() else {
        return Redeem::None;
    };
    let digits = digits_only(code);
    if digits.len() == DIGITS as usize {
        return if verify_code(&store.secret, &digits) { Redeem::Code } else { Redeem::None };
    }

    let normalized: String =
        code.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_uppercase();
    if normalized.len() != 8 {
        return Redeem::None;
    }
    let shown = format!("{}-{}", &normalized[..4], &normalized[4..8]);
    let hash = sha256_hex(&shown);

    let _guard = FILE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let Some(mut current) = load() else {
        return Redeem::None;
    };
    if let Some(pos) = current.recovery.iter().position(|stored| stored == &hash) {
        current.recovery.remove(pos);
        let _ = write_store(&current);
        return Redeem::Recovery;
    }
    Redeem::None
}

#[derive(Debug)]
pub enum TotpError {
    SetupExpired,
    InvalidCode,
    StoreFailed,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base32_roundtrip() {
        let cases: [&[u8]; 4] = [b"", b"f", b"foobar", &[0u8, 1, 2, 254, 255]];
        for case in cases {
            let encoded = base32_encode(case);
            assert_eq!(base32_decode(&encoded).unwrap(), case);
        }
        assert_eq!(base32_encode(b"foobar"), "MZXW6YTBOI");
    }

    #[test]
    fn rfc6238_sha1_vector() {
        // RFC 6238 附录 B：secret "12345678901234567890"，T=59s → 94287082（8 位）
        let secret = base32_encode(b"12345678901234567890");
        let code = code_at(&secret, 59 / STEP).unwrap();
        assert_eq!(code, "287082");
    }
}
