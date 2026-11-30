//! 应用管理接口：`/api/v1/apps/{kind}/...`
//!
//! 三个应用共用同一套接口形状，区别只在 profile 的结构与编译产物：
//! - mihomo / sing-box：输出 config.yaml / config.json；
//! - Tailscale：输出要执行的命令序列（计划），没有配置文件。
//!
//! 所有接口都不碰系统网络，只做「保存选择 → 编译 → 回传结果与覆写清单」。

pub mod runtime;

use std::path::PathBuf;

use axum::extract::Path;
use axum::http::StatusCode;
use axum::Json;
use landscape_apps::model::MihomoProfile;
use landscape_apps::{presets, AppId, TailscaleProfile};
use landscape_apps::spec as app_spec;
use landscape_common::args::LAND_HOME_PATH;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::LandscapeApp;

type ApiResult = Result<Json<serde_json::Value>, (StatusCode, String)>;

pub fn get_apps_paths() -> OpenApiRouter<LandscapeApp> {
    OpenApiRouter::new()
        .routes(routes!(list_apps))
        .routes(routes!(get_app_catalog))
        .routes(routes!(get_app_profile))
        .routes(routes!(save_app_profile))
        .routes(routes!(preview_app_profile))
        .routes(routes!(app_status))
        .routes(routes!(app_install))
        .routes(routes!(app_start))
        .routes(routes!(app_stop))
        .routes(routes!(app_disable))
        .routes(routes!(app_logs))
        .routes(routes!(app_probes))
        .routes(routes!(app_enable))
}

fn app_dir(kind: &str) -> PathBuf {
    LAND_HOME_PATH.join("apps").join(kind)
}

fn profile_file(kind: &str) -> PathBuf {
    app_dir(kind).join("profile.json")
}

fn io_err<E: std::fmt::Display>(e: E) -> (StatusCode, String) {
    (StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
}

fn bad_req(msg: impl Into<String>) -> (StatusCode, String) {
    (StatusCode::BAD_REQUEST, msg.into())
}

fn resolve(kind: &str) -> Result<AppId, (StatusCode, String)> {
    AppId::from_key(kind).ok_or_else(|| bad_req(format!("未知的应用：{kind}")))
}

fn is_proxy_app(id: AppId) -> bool {
    matches!(id, AppId::Mihomo | AppId::SingBox)
}

/// 三个应用的总览：状态由 profile 是否存在 + 是否具备最小条件推导。
#[utoipa::path(
    get,
    path = "/",
    tag = "Apps",
    operation_id = "list_apps",
    responses((status = 200, description = "Success"))
)]
async fn list_apps() -> ApiResult {
    let mut items = vec![];
    for id in [AppId::Mihomo, AppId::SingBox, AppId::Tailscale] {
        let s = app_spec::spec(id);
        let path = profile_file(id.key());
        let configured = path.exists();
        let ready = if configured {
            let raw = std::fs::read_to_string(&path).unwrap_or_default();
            match id {
                AppId::Tailscale => serde_json::from_str::<TailscaleProfile>(&raw)
                    .map(|p| p.auth_key.as_ref().map(|k| !k.trim().is_empty()).unwrap_or(false))
                    .unwrap_or(false),
                _ => serde_json::from_str::<MihomoProfile>(&raw)
                    .map(|p| p.is_ready())
                    .unwrap_or(false),
            }
        } else {
            false
        };
        let st = runtime::status(id).await;
        items.push(serde_json::json!({
            "kind": id.key(),
            "name": s.name,
            "summary": s.summary,
            "configured": configured,
            "ready": ready,
            "installed": st["installed"],
            "running": st["active"],
            "listening": st["listening"],
            "version": st["version"],
            "minimal": s.minimal,
            "probes": s.probes,
        }));
    }
    Ok(Json(serde_json::json!({ "apps": items })))
}

/// 单个应用的规格与可选内容：场景、规则集、修复项都在这里下发。
#[utoipa::path(
    get,
    path = "/{kind}/catalog",
    tag = "Apps",
    operation_id = "get_app_catalog",
    params(("kind" = String, Path, description = "应用标识")),
    responses((status = 200, description = "Success"))
)]
async fn get_app_catalog(Path(kind): Path<String>) -> ApiResult {
    let id = resolve(&kind)?;
    let s = app_spec::spec(id);
    let (rule_sets, fixes) = if is_proxy_app(id) {
        let rs: Vec<_> = presets::rule_sets()
            .into_iter()
            .map(|d| {
                serde_json::json!({
                    "id": d.id,
                    "name": d.name_zh,
                    "note": d.note_zh,
                    "default_target": d.default_target,
                })
            })
            .collect();
        let fx: Vec<_> = presets::fixes()
            .into_iter()
            .map(|f| serde_json::json!({"id": f.id, "name": f.name_zh, "symptom": f.symptom_zh}))
            .collect();
        (rs, fx)
    } else {
        (vec![], vec![])
    };
    Ok(Json(serde_json::json!({
        "kind": id.key(),
        "spec": s,
        "rule_sets": rule_sets,
        "fixes": fixes,
        "config_path": if is_proxy_app(id) {
            serde_json::json!(app_dir(kind.as_str()).join(if id == AppId::Mihomo { "config.yaml" } else { "config.json" }))
        } else {
            serde_json::Value::Null
        },
    })))
}

#[utoipa::path(
    get,
    path = "/{kind}/profile",
    tag = "Apps",
    operation_id = "get_app_profile",
    params(("kind" = String, Path, description = "应用标识")),
    responses((status = 200, description = "Success"))
)]
async fn get_app_profile(Path(kind): Path<String>) -> ApiResult {
    let id = resolve(&kind)?;
    let raw = std::fs::read_to_string(profile_file(id.key())).ok();
    let (profile, ready) = match id {
        AppId::Tailscale => match raw.as_deref().map(|r| serde_json::from_str::<TailscaleProfile>(r)) {
            Some(Ok(p)) => {
                let ready = p.auth_key.as_ref().map(|k| !k.trim().is_empty()).unwrap_or(false);
                (serde_json::to_value(p).map_err(io_err)?, ready)
            }
            _ => (serde_json::to_value(TailscaleProfile::default()).map_err(io_err)?, false),
        },
        _ => match raw.as_deref().map(|r| serde_json::from_str::<MihomoProfile>(r)) {
            Some(Ok(p)) => {
                let ready = p.is_ready();
                (serde_json::to_value(p).map_err(io_err)?, ready)
            }
            _ => (serde_json::to_value(MihomoProfile::default()).map_err(io_err)?, false),
        },
    };
    Ok(Json(serde_json::json!({ "kind": id.key(), "profile": profile, "ready": ready })))
}

fn compile_proxy(id: AppId, profile: &MihomoProfile) -> serde_json::Value {
    match id {
        AppId::Mihomo => {
            let out = landscape_apps::compile_mihomo(profile);
            serde_json::json!({
                "ready": out.ready,
                "layers": out.layers,
                "overrides": out.overrides,
                "warnings": out.warnings,
                "total_rules": out.rules.len(),
                "proxy_count": out.proxy_count,
            })
        }
        _ => {
            let out = landscape_apps::compile_singbox(profile);
            serde_json::json!({
                "ready": out.ready,
                "layers": out.layers,
                "overrides": [],
                "warnings": out.warnings,
                "total_rules": out.rules.len(),
                "proxy_count": out.proxy_count,
            })
        }
    }
}

/// 只编译不落盘，界面用来做实时预览。
#[utoipa::path(
    post,
    path = "/{kind}/preview",
    tag = "Apps",
    operation_id = "preview_app_profile",
    params(("kind" = String, Path, description = "应用标识")),
    responses((status = 200, description = "Success"))
)]
async fn preview_app_profile(
    Path(kind): Path<String>,
    Json(body): Json<serde_json::Value>,
) -> ApiResult {
    let id = resolve(&kind)?;
    match id {
        AppId::Tailscale => {
            let p: TailscaleProfile =
                serde_json::from_value(body).map_err(|e| bad_req(e.to_string()))?;
            let plan = landscape_apps::tailscale_plan(&p);
            Ok(Json(serde_json::to_value(plan).map_err(io_err)?))
        }
        _ => {
            let p: MihomoProfile =
                serde_json::from_value(body).map_err(|e| bad_req(e.to_string()))?;
            Ok(Json(compile_proxy(id, &p)))
        }
    }
}

/// 保存选择并生成产物。返回编译结果与产物路径。
#[utoipa::path(
    put,
    path = "/{kind}/profile",
    tag = "Apps",
    operation_id = "save_app_profile",
    params(("kind" = String, Path, description = "应用标识")),
    responses((status = 200, description = "Success"))
)]
async fn save_app_profile(
    Path(kind): Path<String>,
    Json(body): Json<serde_json::Value>,
) -> ApiResult {
    let id = resolve(&kind)?;
    apply_profile(id, body).map(Json)
}

/// 保存 profile 并生成产物，供保存与「一键启用」共用。
fn apply_profile(id: AppId, body: serde_json::Value) -> Result<serde_json::Value, (StatusCode, String)> {
    let dir = app_dir(id.key());
    std::fs::create_dir_all(&dir).map_err(io_err)?;

    match id {
        AppId::Tailscale => {
            let p: TailscaleProfile =
                serde_json::from_value(body).map_err(|e| bad_req(e.to_string()))?;
            std::fs::write(
                profile_file(id.key()),
                serde_json::to_string_pretty(&p).map_err(io_err)?,
            )
            .map_err(io_err)?;
            let plan = landscape_apps::tailscale_plan(&p);
            let mut v = serde_json::to_value(&plan).map_err(io_err)?;
            v["profile_path"] = serde_json::json!(profile_file(id.key()));
            Ok(v)
        }
        _ => {
            let p: MihomoProfile =
                serde_json::from_value(body).map_err(|e| bad_req(e.to_string()))?;
            std::fs::write(
                profile_file(id.key()),
                serde_json::to_string_pretty(&p).map_err(io_err)?,
            )
            .map_err(io_err)?;

            let (content, file) = if id == AppId::Mihomo {
                (landscape_apps::compile_mihomo(&p).yaml, "config.yaml")
            } else {
                (landscape_apps::compile_singbox(&p).json, "config.json")
            };
            let out_path = dir.join(file);
            std::fs::write(&out_path, content).map_err(io_err)?;

            let mut v = compile_proxy(id, &p);
            v["config_path"] = serde_json::json!(out_path);
            v["profile_path"] = serde_json::json!(profile_file(id.key()));
            Ok(v)
        }
    }
}

// ---------------------------------------------------------------- 运行态

/// 装没装、跑没跑、端口在不在听。
#[utoipa::path(
    get,
    path = "/{kind}/status",
    tag = "Apps",
    operation_id = "get_app_status",
    params(("kind" = String, Path, description = "应用标识")),
    responses((status = 200, description = "Success"))
)]
async fn app_status(Path(kind): Path<String>) -> ApiResult {
    let id = resolve(&kind)?;
    Ok(Json(runtime::status(id).await))
}

/// 下载并安装应用本体（幂等，已装则跳过）。
#[utoipa::path(
    post,
    path = "/{kind}/install",
    tag = "Apps",
    operation_id = "install_app",
    params(("kind" = String, Path, description = "应用标识")),
    responses((status = 200, description = "Success"))
)]
async fn app_install(Path(kind): Path<String>) -> ApiResult {
    let id = resolve(&kind)?;
    let v = runtime::ensure_binary(id).await.map_err(io_err)?;
    Ok(Json(v))
}

/// 启动（幂等）。配置有错时会把日志尾巴一起返回。
#[utoipa::path(
    post,
    path = "/{kind}/start",
    tag = "Apps",
    operation_id = "start_app",
    params(("kind" = String, Path, description = "应用标识")),
    responses((status = 200, description = "Success"))
)]
async fn app_start(Path(kind): Path<String>) -> ApiResult {
    let id = resolve(&kind)?;
    runtime::start(id).await.map(Json).map_err(io_err)
}

#[utoipa::path(
    post,
    path = "/{kind}/stop",
    tag = "Apps",
    operation_id = "stop_app",
    params(("kind" = String, Path, description = "应用标识")),
    responses((status = 200, description = "Success"))
)]
async fn app_stop(Path(kind): Path<String>) -> ApiResult {
    let id = resolve(&kind)?;
    runtime::stop(id).await.map(Json).map_err(io_err)
}

/// 取消开机自启并停止。
#[utoipa::path(
    post,
    path = "/{kind}/disable",
    tag = "Apps",
    operation_id = "disable_app",
    params(("kind" = String, Path, description = "应用标识")),
    responses((status = 200, description = "Success"))
)]
async fn app_disable(Path(kind): Path<String>) -> ApiResult {
    let id = resolve(&kind)?;
    runtime::disable(id).await.map(Json).map_err(io_err)
}

/// 最近日志，默认 100 行。
#[utoipa::path(
    get,
    path = "/{kind}/logs",
    tag = "Apps",
    operation_id = "get_app_logs",
    params(("kind" = String, Path, description = "应用标识")),
    responses((status = 200, description = "Success"))
)]
async fn app_logs(
    Path(kind): Path<String>,
    axum::extract::Query(q): axum::extract::Query<std::collections::HashMap<String, String>>,
) -> ApiResult {
    let id = resolve(&kind)?;
    let lines = q
        .get("lines")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(100)
        .min(2000);
    let text = runtime::logs(id, lines).await;
    Ok(Json(serde_json::json!({ "lines": text })))
}

/// 只跑探测，不动服务。
#[utoipa::path(
    post,
    path = "/{kind}/probes",
    tag = "Apps",
    operation_id = "run_app_probes",
    params(("kind" = String, Path, description = "应用标识")),
    responses((status = 200, description = "Success"))
)]
async fn app_probes(Path(kind): Path<String>) -> ApiResult {
    let id = resolve(&kind)?;
    let list = runtime::probes(id).await;
    Ok(Json(serde_json::json!({ "probes": list })))
}

/// 一键启用：保存 → 安装 → 启动 → 探测，一步到位。
#[utoipa::path(
    post,
    path = "/{kind}/enable",
    tag = "Apps",
    operation_id = "enable_app",
    params(("kind" = String, Path, description = "应用标识")),
    responses((status = 200, description = "Success"))
)]
async fn app_enable(
    Path(kind): Path<String>,
    Json(body): Json<serde_json::Value>,
) -> ApiResult {
    let id = resolve(&kind)?;
    let compiled = apply_profile(id, body)?;
    let mut report = runtime::enable(id).await.map_err(io_err)?;
    report["compile"] = compiled;
    Ok(Json(report))
}
