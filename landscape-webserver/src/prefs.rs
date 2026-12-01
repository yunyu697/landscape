//! 界面偏好：`/api/v1/prefs/...`
//!
//! 面板是单机单用户，偏好只存一份 JSON，不做多租户。放文件而不是塞进
//! `profile.json`：配置是用户的内容，界面摆法是这台机器的观感，
//! 卸载应用、重装系统时两者的处理不一样。
//!
//! 现在只有概览卡片的摆法一个字段。前端仍保留 localStorage 做首屏缓存，
//! 但以后端这份为准——换浏览器、换机器都能拿到同一份摆法。

use std::path::PathBuf;

use axum::http::StatusCode;
use axum::routing::get;
use axum::{Json, Router};
use landscape_common::args::LAND_HOME_PATH;
use serde_json::{json, Value};

use crate::LandscapeApp;

type ApiResult = Result<Json<Value>, (StatusCode, String)>;

/// 卡片最多这么多个；正常只有五张，留余量是为了以后加卡不用改这里。
const MAX_CARDS: usize = 32;

fn prefs_file() -> PathBuf {
    LAND_HOME_PATH.join("ui_prefs.json")
}

fn read_all() -> Value {
    std::fs::read_to_string(prefs_file())
        .ok()
        .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
        .unwrap_or_else(|| json!({}))
}

/// 校验一份卡片列表：只认「短字符串数组」，具体 id 的合法性由前端决定
/// （前端遇到不认识的 id 会直接过滤掉，后端不需要维护一份镜像清单）。
fn normalize_cards(v: &Value) -> Result<Vec<String>, String> {
    let arr = v
        .as_array()
        .ok_or_else(|| "cards 必须是数组".to_string())?;
    if arr.len() > MAX_CARDS {
        return Err(format!("卡片太多，最多 {MAX_CARDS} 个"));
    }
    let mut out: Vec<String> = vec![];
    for item in arr {
        let id = item
            .as_str()
            .ok_or_else(|| "卡片的 id 必须是字符串".to_string())?
            .trim();
        if id.is_empty() || id.len() > 32 {
            return Err("卡片的 id 不能为空、也不能超过 32 个字符".to_string());
        }
        if !out.iter().any(|x| x == id) {
            out.push(id.to_string());
        }
    }
    Ok(out)
}

pub fn get_prefs_paths() -> Router<LandscapeApp> {
    Router::new().route("/overview", get(get_overview).put(put_overview))
}

/// 读概览卡片的摆法。没存过时 `cards` 为 null，前端据此保留自己的默认值。
async fn get_overview() -> ApiResult {
    let cards = read_all().get("overview_cards").cloned();
    Ok(Json(json!({ "cards": cards })))
}

/// 存概览卡片的摆法。顺序即渲染顺序，前端不发未启用的卡片。
async fn put_overview(Json(body): Json<Value>) -> ApiResult {
    let cards = normalize_cards(body.get("cards").unwrap_or(&Value::Null))
        .map_err(|e| (StatusCode::BAD_REQUEST, e))?;

    let mut all = read_all();
    if !all.is_object() {
        all = json!({});
    }
    all["overview_cards"] = json!(cards);

    let text = serde_json::to_string_pretty(&all).map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("序列化偏好失败：{e}"),
        )
    })?;
    let path = prefs_file();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Err(e) = std::fs::write(&path, text) {
        return Err((
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("写偏好失败：{e}"),
        ));
    }
    Ok(Json(json!({ "cards": cards, "saved": true })))
}
