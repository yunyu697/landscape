//! Phase 1 应用接线与 scope 的只读观测。
//!
//! 这里只做三件事：启动时按 mihomo 实际运行态幂等回填 `app_wiring` /
//! 默认 LAN `scope_ownership` / `system_flow` 影子行，提供只读 API，以及
//! 扫描旧用户 Flow 是否指向应用 TUN。不创建真实 `flow_configs`，不改任何
//! 现有流量路径；写接口一律 409。

use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use landscape::get_iface_by_name;
use landscape_apps::AppId;
use landscape_common::wan_link::{MIHOMO_TUN_IFACE, MIHOMO_TUN_LINK_ID};
use landscape_database::app_wiring::entity::{
    ActiveModel as WiringActive, Column as WiringColumn, Entity as WiringEntity,
};
use landscape_database::failover_event::entity::{
    ActiveModel as EventActive, Column as EventColumn, Entity as EventEntity,
};
use landscape_database::flow_rule::entity::{
    Column as FlowColumn, Entity as FlowEntity,
};
use landscape_database::scope_ownership::entity::{
    ActiveModel as ScopeActive, Column as ScopeColumn, Entity as ScopeEntity,
};
use landscape_database::system_flow::entity::{
    ActiveModel as SystemFlowActive, Column as SystemFlowColumn, Entity as SystemFlowEntity,
};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter, QueryOrder,
    TransactionTrait,
};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::apps::runtime;
use crate::LandscapeApp;

type ApiError = (StatusCode, Json<Value>);
type ApiResult<T> = Result<T, ApiError>;

static WIRING_DB: OnceLock<DatabaseConnection> = OnceLock::new();

const MIHOMO_APP: &str = "mihomo";
const MIHOMO_SUBNET: &str = "198.18.0.1/30";
const MIHOMO_MIXED_PORT: i32 = 7891;
const MIHOMO_CONTROLLER_PORT: i32 = 9095;
const MIHOMO_DNS_PORT: i32 = 1053;

fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn db() -> Option<DatabaseConnection> {
    WIRING_DB.get().cloned()
}

/// 注入连接池并在后台做一次启动回填。失败只记日志，不能让旧服务起不来。
///
/// 回填会查 `systemctl` 和内核二进制版本，最坏要等多个 60 秒超时。它只是
/// Phase 1 的影子观测数据，不能挡在面板 6443 前面；否则一次内核探测卡住
/// 就会被 `Restart=always` 放大成启动循环。
pub async fn init(db: DatabaseConnection) {
    let _ = WIRING_DB.set(db.clone());
    tokio::spawn(async move {
        match backfill(&db).await {
            Ok(report) => tracing::info!(report = %report, "app wiring shadow backfill done"),
            Err(e) => tracing::warn!("app wiring shadow backfill failed: {e}"),
        }
    });
}

/// mihomo 启动成功后补建/更新接线与默认 scope。只写影子元数据。
pub async fn on_app_started(id: AppId) {
    if id != AppId::Mihomo {
        return;
    }
    let Some(db) = db() else {
        return;
    };
    if let Err(e) = sync_mihomo(&db).await {
        tracing::warn!("app wiring update after start failed: {e}");
    }
}

/// mihomo 停止后把影子里的事实改成 detached / manual_hold，避免 API 继续显示
/// “active”。`system_flow` 在 Phase 1 仍是影子记录，不发布、不改流量。
pub async fn on_app_stopped(id: AppId) {
    if id != AppId::Mihomo {
        return;
    }
    let Some(db) = db() else {
        return;
    };
    if let Err(e) = mark_stopped(&db).await {
        tracing::warn!("app wiring update after stop failed: {e}");
    }
}

/// 卸载后把影子行标成 deleted，避免 API 继续显示一条已不存在的出口。
pub async fn on_app_uninstalled(id: AppId) {
    if id != AppId::Mihomo {
        return;
    }
    let Some(db) = db() else {
        return;
    };
    if let Err(e) = mark_inactive(&db, "deleted").await {
        tracing::warn!("app wiring update after uninstall failed: {e}");
    }
}

async fn mark_stopped(db: &DatabaseConnection) -> Result<(), String> {
    mark_inactive(db, "detached").await
}

async fn mark_inactive(db: &DatabaseConnection, wiring_state: &str) -> Result<(), String> {
    let Some(wiring) = WiringEntity::find()
        .filter(WiringColumn::AppId.eq(MIHOMO_APP))
        .one(db)
        .await
        .map_err(|e| e.to_string())?
    else {
        return Ok(());
    };
    let now = now_secs();
    let txn = db.begin().await.map_err(|e| e.to_string())?;
    WiringActive {
        wiring_id: sea_orm::Set(wiring.wiring_id.clone()),
        state: sea_orm::Set(wiring_state.to_string()),
        health_json: sea_orm::Set(json!({
            "process_alive": false,
            "tun_present": false,
            "checked_at": now,
        })),
        last_health_at: sea_orm::Set(Some(now)),
        updated_at: sea_orm::Set(now),
        ..Default::default()
    }
    .update(&txn)
    .await
    .map_err(|e| e.to_string())?;

    if let Some(scope) = ScopeEntity::find()
        .filter(ScopeColumn::ScopeKind.eq("default_lan"))
        .one(&txn)
        .await
        .map_err(|e| e.to_string())?
    {
        ScopeActive {
            scope_id: sea_orm::Set(scope.scope_id.clone()),
            active_egress: sea_orm::Set(None),
            state: sea_orm::Set("manual_hold".to_string()),
            last_reason: sea_orm::Set(Some("app_stop".to_string())),
            version: sea_orm::Set(scope.version + 1),
            updated_at: sea_orm::Set(now),
            ..Default::default()
        }
        .update(&txn)
        .await
        .map_err(|e| e.to_string())?;

        if let Some(flow) = SystemFlowEntity::find()
            .filter(SystemFlowColumn::ScopeId.eq(scope.scope_id))
            .one(&txn)
            .await
            .map_err(|e| e.to_string())?
        {
            SystemFlowActive {
                system_flow_id: sea_orm::Set(flow.system_flow_id),
                target_egress: sea_orm::Set(None),
                state: sea_orm::Set("disabled".to_string()),
                updated_at: sea_orm::Set(now),
                ..Default::default()
            }
            .update(&txn)
            .await
            .map_err(|e| e.to_string())?;
        }
    }
    txn.commit().await.map_err(|e| e.to_string())?;
    Ok(())
}

/// 启动回填入口：只回填 mihomo，未知应用不猜。
pub async fn backfill(db: &DatabaseConnection) -> Result<Value, String> {
    sync_mihomo(db).await
}

async fn sync_mihomo(db: &DatabaseConnection) -> Result<Value, String> {
    let status = runtime::status(AppId::Mihomo).await;
    let installed = status["installed"].as_bool().unwrap_or(false);
    if !installed {
        // 没有应用就清掉“还在提供出口”的假象；保留行做审计，不物理删除。
        mark_inactive(db, "deleted").await?;
        return Ok(json!({ "app_id": MIHOMO_APP, "state": "absent", "created": false }));
    }

    let running = status["active"].as_bool().unwrap_or(false);
    let listening = status["listening"].as_bool().unwrap_or(false);
    let iface = get_iface_by_name(MIHOMO_TUN_IFACE).await;
    let tun_present = iface.is_some();
    let state = if running && tun_present {
        "active"
    } else if running {
        "degraded"
    } else {
        "reserved"
    };
    let now = now_secs();
    let health = json!({
        "process_alive": running,
        "mixed_port_ok": listening,
        "controller_ok": Value::Null,
        "tun_present": tun_present,
        "ifindex": iface.as_ref().map(|i| i.index),
        "proxy_ready": Value::Null,
        "api_ready": Value::Null,
        "checked_at": now,
    });

    let existing = WiringEntity::find()
        .filter(WiringColumn::AppId.eq(MIHOMO_APP))
        .one(db)
        .await
        .map_err(|e| e.to_string())?;

    let (wiring_id, created) = match existing {
        Some(w) => {
            let active = WiringActive {
                wiring_id: sea_orm::Set(w.wiring_id.clone()),
                state: sea_orm::Set(state.to_string()),
                health_json: sea_orm::Set(health),
                last_ifindex: sea_orm::Set(iface.as_ref().map(|i| i.index as i32)),
                last_health_at: sea_orm::Set(Some(now)),
                materialized_at: sea_orm::Set(if state == "active" {
                    w.materialized_at.or(Some(now))
                } else {
                    w.materialized_at
                }),
                updated_at: sea_orm::Set(now),
                ..Default::default()
            };
            active.update(db).await.map_err(|e| e.to_string())?;
            (w.wiring_id, false)
        }
        None => {
            let id = uuid::Uuid::new_v4().to_string();
            WiringActive {
                wiring_id: sea_orm::Set(id.clone()),
                app_id: sea_orm::Set(MIHOMO_APP.to_string()),
                wiring_kind: sea_orm::Set("transparent_egress".to_string()),
                iface_name: sea_orm::Set(MIHOMO_TUN_IFACE.to_string()),
                subnet: sea_orm::Set(MIHOMO_SUBNET.to_string()),
                link_id: sea_orm::Set(MIHOMO_TUN_LINK_ID.to_string()),
                mtu: sea_orm::Set(1500),
                mixed_port: sea_orm::Set(MIHOMO_MIXED_PORT),
                controller_port: sea_orm::Set(MIHOMO_CONTROLLER_PORT),
                dns_port: sea_orm::Set(MIHOMO_DNS_PORT),
                dns_upstream: sea_orm::Set("127.0.0.1:53".to_string()),
                state: sea_orm::Set(state.to_string()),
                health_json: sea_orm::Set(health),
                last_ifindex: sea_orm::Set(iface.as_ref().map(|i| i.index as i32)),
                materialized_at: sea_orm::Set((state == "active").then_some(now)),
                last_health_at: sea_orm::Set(Some(now)),
                created_at: sea_orm::Set(now),
                updated_at: sea_orm::Set(now),
                readonly: sea_orm::Set(1),
                ..Default::default()
            }
            .insert(db)
            .await
            .map_err(|e| e.to_string())?;
            (id, true)
        }
    };

    let mut scope_created = false;
    if state == "active" {
        scope_created = ensure_default_scope(db, &wiring_id).await?;
    }

    Ok(json!({
        "app_id": MIHOMO_APP,
        "wiring_id": wiring_id,
        "state": state,
        "created": created,
        "scope_created": scope_created,
    }))
}

async fn ensure_default_scope(
    db: &DatabaseConnection,
    wiring_id: &str,
) -> Result<bool, String> {
    let scope = ScopeEntity::find()
        .filter(ScopeColumn::ScopeKind.eq("default_lan"))
        .one(db)
        .await
        .map_err(|e| e.to_string())?;
    let now = now_secs();

    if let Some(scope) = scope {
        let mut active = ScopeActive {
            scope_id: sea_orm::Set(scope.scope_id.clone()),
            preferred_primary_egress: sea_orm::Set(Some(wiring_id.to_string())),
            active_egress: sea_orm::Set(Some(wiring_id.to_string())),
            state: sea_orm::Set("normal".to_string()),
            last_reason: sea_orm::Set(Some("migration".to_string())),
            updated_at: sea_orm::Set(now),
            ..Default::default()
        };
        if scope.active_egress.as_deref() != Some(wiring_id) {
            active.version = sea_orm::Set(scope.version + 1);
        }
        active.update(db).await.map_err(|e| e.to_string())?;
        sync_system_flow(db, &scope.scope_id, wiring_id).await?;
        return Ok(false);
    }

    let txn = db.begin().await.map_err(|e| e.to_string())?;
    let scope_id = uuid::Uuid::new_v4().to_string();
    ScopeActive {
        scope_id: sea_orm::Set(scope_id.clone()),
        scope_kind: sea_orm::Set("default_lan".to_string()),
        preferred_primary_egress: sea_orm::Set(Some(wiring_id.to_string())),
        active_egress: sea_orm::Set(Some(wiring_id.to_string())),
        failover_policy: sea_orm::Set("on_unexpected_failure".to_string()),
        ipv6_policy: sea_orm::Set("direct".to_string()),
        state: sea_orm::Set("normal".to_string()),
        last_reason: sea_orm::Set(Some("migration".to_string())),
        created_at: sea_orm::Set(now),
        updated_at: sea_orm::Set(now),
        ..Default::default()
    }
    .insert(&txn)
    .await
    .map_err(|e| e.to_string())?;

    let match_summary = json!({
        "scope_kind": "default_lan",
        "description": "All LAN clients without a more specific scope",
    });
    let match_hash = Sha256::digest(match_summary.to_string().as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    SystemFlowActive {
        system_flow_id: sea_orm::Set(uuid::Uuid::new_v4().to_string()),
        scope_id: sea_orm::Set(scope_id.clone()),
        target_egress: sea_orm::Set(Some(wiring_id.to_string())),
        fallback_action: sea_orm::Set("direct".to_string()),
        match_summary_json: sea_orm::Set(match_summary),
        match_hash: sea_orm::Set(match_hash),
        compiled_revision: sea_orm::Set(0),
        state: sea_orm::Set("pending".to_string()),
        readonly: sea_orm::Set(1),
        created_at: sea_orm::Set(now),
        updated_at: sea_orm::Set(now),
        ..Default::default()
    }
    .insert(&txn)
    .await
    .map_err(|e| e.to_string())?;

    EventActive {
        event_id: sea_orm::Set(uuid::Uuid::new_v4().to_string()),
        scope_id: sea_orm::Set(scope_id),
        event_type: sea_orm::Set("migration".to_string()),
        from_egress: sea_orm::Set(None),
        to_egress: sea_orm::Set(Some(wiring_id.to_string())),
        reason: sea_orm::Set("migration".to_string()),
        actor: sea_orm::Set("migration".to_string()),
        result: sea_orm::Set("success".to_string()),
        occurred_at: sea_orm::Set(now),
        completed_at: sea_orm::Set(Some(now)),
        detail_json: sea_orm::Set(json!({"phase": "phase_1_backfill"})),
        ..Default::default()
    }
    .insert(&txn)
    .await
    .map_err(|e| e.to_string())?;

    txn.commit().await.map_err(|e| e.to_string())?;
    Ok(true)
}

async fn sync_system_flow(
    db: &DatabaseConnection,
    scope_id: &str,
    wiring_id: &str,
) -> Result<(), String> {
    let Some(flow) = SystemFlowEntity::find()
        .filter(SystemFlowColumn::ScopeId.eq(scope_id))
        .one(db)
        .await
        .map_err(|e| e.to_string())?
    else {
        return Ok(());
    };
    SystemFlowActive {
        system_flow_id: sea_orm::Set(flow.system_flow_id),
        target_egress: sea_orm::Set(Some(wiring_id.to_string())),
        state: sea_orm::Set("pending".to_string()),
        updated_at: sea_orm::Set(now_secs()),
        ..Default::default()
    }
    .update(db)
    .await
    .map_err(|e| e.to_string())?;
    Ok(())
}

// ---------------------------------------------------------------- 只读 API

fn readonly_error(code: &str, message: &str) -> ApiError {
    (
        StatusCode::CONFLICT,
        Json(json!({
            "code": code,
            "message": message,
            "detail": {},
        })),
    )
}

fn not_found(code: &str, message: &str) -> ApiError {
    (
        StatusCode::NOT_FOUND,
        Json(json!({
            "code": code,
            "message": message,
            "detail": {},
        })),
    )
}

fn db_state() -> ApiResult<DatabaseConnection> {
    db().ok_or_else(|| {
        (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({
                "code": "E_WIRING_STORE_UNAVAILABLE",
                "message": "接线观测库尚未初始化",
                "detail": {},
            })),
        )
    })
}

fn scope_json(scope: &landscape_database::scope_ownership::entity::Model, flow: Option<&landscape_database::system_flow::entity::Model>) -> Value {
    json!({
        "scope_id": scope.scope_id,
        "scope_kind": scope.scope_kind,
        "scope_ref": scope.scope_ref,
        "preferred_primary": scope.preferred_primary_egress,
        "standby": scope.standby_egress,
        "active": scope.active_egress,
        "preferred_primary_egress": scope.preferred_primary_egress,
        "standby_egress": scope.standby_egress,
        "active_egress": scope.active_egress,
        "failover_policy": scope.failover_policy,
        "ipv6_policy": scope.ipv6_policy,
        "state": scope.state,
        "maintenance": scope.maintenance == 1,
        "last_switch_at": scope.last_switch_at,
        "switch_count_1h": scope.switch_count_1h,
        "health_epoch": scope.health_epoch,
        "last_reason": scope.last_reason,
        "version": scope.version,
        "created_at": scope.created_at,
        "updated_at": scope.updated_at,
        "system_flow": flow.map(|f| json!({
            "system_flow_id": f.system_flow_id,
            "flow_id": f.flow_id,
            "flow_config_id": f.flow_config_id,
            "target_egress": f.target_egress,
            "fallback_action": f.fallback_action,
            "compiled_revision": f.compiled_revision,
            "state": f.state,
            "last_error": f.last_error,
        })),
    })
}

#[derive(Debug, Deserialize, Default)]
struct WiringListQuery {
    app: Option<String>,
    state: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
struct ScopeListQuery {
    kind: Option<String>,
    state: Option<String>,
    app: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
struct EventListQuery {
    scope_id: Option<String>,
}

#[utoipa::path(
    get,
    path = "/app-wirings",
    tag = "AppWiring",
    operation_id = "list_app_wirings",
    params(
        ("app" = Option<String>, Query, description = "应用标识"),
        ("state" = Option<String>, Query, description = "接线状态")
    ),
    responses((status = 200, description = "Success"))
)]
async fn list_app_wirings(
    State(_state): State<LandscapeApp>,
    Query(q): Query<WiringListQuery>,
) -> ApiResult<Json<Value>> {
    let db = db_state()?;
    let mut query = WiringEntity::find();
    if let Some(app) = q.app {
        query = query.filter(WiringColumn::AppId.eq(app));
    }
    if let Some(state) = q.state {
        query = query.filter(WiringColumn::State.eq(state));
    }
    let rows = query
        .order_by_asc(WiringColumn::AppId)
        .all(&db)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({"code":"E_DB","message":e.to_string(),"detail":{}}))))?;
    Ok(Json(json!({ "items": rows, "readonly": true })))
}

#[utoipa::path(
    get,
    path = "/app-wirings/{app_id}",
    tag = "AppWiring",
    operation_id = "get_app_wiring",
    params(("app_id" = String, Path, description = "应用标识")),
    responses((status = 200, description = "Success"), (status = 404, description = "Not found"))
)]
async fn get_app_wiring(
    State(_state): State<LandscapeApp>,
    Path(app_id): Path<String>,
) -> ApiResult<Json<Value>> {
    let db = db_state()?;
    let Some(wiring) = WiringEntity::find()
        .filter(WiringColumn::AppId.eq(app_id.clone()))
        .one(&db)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({"code":"E_DB","message":e.to_string(),"detail":{}}))))?
    else {
        return Err(not_found("E_APP_WIRING_NOT_FOUND", "该应用没有接线"));
    };
    let scopes = ScopeEntity::find()
        .all(&db)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({"code":"E_DB","message":e.to_string(),"detail":{}}))))?;
    let participating: Vec<Value> = scopes
        .iter()
        .filter(|s| {
            s.preferred_primary_egress.as_deref() == Some(wiring.wiring_id.as_str())
                || s.standby_egress.as_deref() == Some(wiring.wiring_id.as_str())
                || s.active_egress.as_deref() == Some(wiring.wiring_id.as_str())
        })
        .map(|s| json!({ "scope_id": s.scope_id, "state": s.state, "role": if s.active_egress.as_deref() == Some(wiring.wiring_id.as_str()) { "active" } else if s.standby_egress.as_deref() == Some(wiring.wiring_id.as_str()) { "standby" } else { "preferred_primary" } }))
        .collect();
    Ok(Json(json!({
        "wiring": wiring,
        "participating_scopes": participating,
        "readonly": true,
    })))
}

#[utoipa::path(
    get,
    path = "/scopes",
    tag = "AppWiring",
    operation_id = "list_scopes",
    params(
        ("kind" = Option<String>, Query, description = "scope 类型"),
        ("state" = Option<String>, Query, description = "scope 状态"),
        ("app" = Option<String>, Query, description = "参与应用")
    ),
    responses((status = 200, description = "Success"))
)]
async fn list_scopes(
    State(_state): State<LandscapeApp>,
    Query(q): Query<ScopeListQuery>,
) -> ApiResult<Json<Value>> {
    let db = db_state()?;
    let mut query = ScopeEntity::find();
    if let Some(kind) = q.kind {
        query = query.filter(ScopeColumn::ScopeKind.eq(kind));
    }
    if let Some(state) = q.state {
        query = query.filter(ScopeColumn::State.eq(state));
    }
    let rows = query
        .order_by_asc(ScopeColumn::ScopeKind)
        .all(&db)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({"code":"E_DB","message":e.to_string(),"detail":{}}))))?;
    let flows = SystemFlowEntity::find()
        .all(&db)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({"code":"E_DB","message":e.to_string(),"detail":{}}))))?;
    let app_filter = if let Some(app) = q.app {
        WiringEntity::find()
            .filter(WiringColumn::AppId.eq(app))
            .one(&db)
            .await
            .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({"code":"E_DB","message":e.to_string(),"detail":{}}))))?
            .map(|w| w.wiring_id)
    } else {
        None
    };
    let items: Vec<Value> = rows
        .iter()
        .filter(|s| {
            app_filter.as_ref().is_none_or(|wiring_id| {
                [&s.preferred_primary_egress, &s.standby_egress, &s.active_egress]
                    .into_iter()
                    .flatten()
                    .any(|w| w == wiring_id)
            })
        })
        .map(|s| {
            let flow = flows.iter().find(|f| f.scope_id == s.scope_id);
            scope_json(s, flow)
        })
        .collect();
    Ok(Json(json!({ "items": items, "readonly": true })))
}

#[utoipa::path(
    get,
    path = "/scopes/{scope_id}",
    tag = "AppWiring",
    operation_id = "get_scope",
    params(("scope_id" = String, Path, description = "scope ID")),
    responses((status = 200, description = "Success"), (status = 404, description = "Not found"))
)]
async fn get_scope(
    State(_state): State<LandscapeApp>,
    Path(scope_id): Path<String>,
) -> ApiResult<Json<Value>> {
    let db = db_state()?;
    let Some(scope) = ScopeEntity::find_by_id(scope_id.clone())
        .one(&db)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({"code":"E_DB","message":e.to_string(),"detail":{}}))))?
    else {
        return Err(not_found("E_SCOPE_NOT_FOUND", "scope 不存在"));
    };
    let flow = SystemFlowEntity::find()
        .filter(SystemFlowColumn::ScopeId.eq(scope_id.clone()))
        .one(&db)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({"code":"E_DB","message":e.to_string(),"detail":{}}))))?;
    let last_event = EventEntity::find()
        .filter(EventColumn::ScopeId.eq(scope_id))
        .order_by_desc(EventColumn::OccurredAt)
        .one(&db)
        .await
        .ok()
        .flatten();
    let mut value = scope_json(&scope, flow.as_ref());
    value["last_event"] = json!(last_event);
    Ok(Json(value))
}

#[utoipa::path(
    get,
    path = "/system-flows",
    tag = "AppWiring",
    operation_id = "list_system_flows",
    responses((status = 200, description = "Success"))
)]
async fn list_system_flows(State(_state): State<LandscapeApp>) -> ApiResult<Json<Value>> {
    let db = db_state()?;
    let rows = SystemFlowEntity::find()
        .order_by_asc(SystemFlowColumn::ScopeId)
        .all(&db)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({"code":"E_DB","message":e.to_string(),"detail":{}}))))?;
    Ok(Json(json!({ "items": rows, "readonly": true })))
}

#[utoipa::path(
    get,
    path = "/system-flows/{system_flow_id}",
    tag = "AppWiring",
    operation_id = "get_system_flow",
    params(("system_flow_id" = String, Path, description = "系统 Flow ID")),
    responses((status = 200, description = "Success"), (status = 404, description = "Not found"))
)]
async fn get_system_flow(
    State(_state): State<LandscapeApp>,
    Path(system_flow_id): Path<String>,
) -> ApiResult<Json<Value>> {
    let db = db_state()?;
    let Some(flow) = SystemFlowEntity::find_by_id(system_flow_id)
        .one(&db)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({"code":"E_DB","message":e.to_string(),"detail":{}}))))?
    else {
        return Err(not_found("E_SYSTEM_FLOW_NOT_FOUND", "系统 Flow 不存在"));
    };
    Ok(Json(json!(flow)))
}

#[utoipa::path(
    get,
    path = "/failover-events",
    tag = "AppWiring",
    operation_id = "list_failover_events",
    params(("scope_id" = Option<String>, Query, description = "scope ID")),
    responses((status = 200, description = "Success"))
)]
async fn list_failover_events(
    State(_state): State<LandscapeApp>,
    Query(q): Query<EventListQuery>,
) -> ApiResult<Json<Value>> {
    let db = db_state()?;
    let mut query = EventEntity::find();
    if let Some(scope_id) = q.scope_id {
        query = query.filter(EventColumn::ScopeId.eq(scope_id));
    }
    let rows = query
        .order_by_desc(EventColumn::OccurredAt)
        .all(&db)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({"code":"E_DB","message":e.to_string(),"detail":{}}))))?;
    Ok(Json(json!({ "items": rows, "readonly": true })))
}

#[utoipa::path(
    get,
    path = "/migration/legacy-flows",
    tag = "AppWiring",
    operation_id = "list_legacy_flows",
    responses((status = 200, description = "Success"))
)]
async fn list_legacy_flows(State(_state): State<LandscapeApp>) -> ApiResult<Json<Value>> {
    let db = db_state()?;
    let flows = FlowEntity::find()
        .filter(FlowColumn::Enable.eq(true))
        .all(&db)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({"code":"E_DB","message":e.to_string(),"detail":{}}))))?;
    let tun = MIHOMO_TUN_IFACE;
    let link = MIHOMO_TUN_LINK_ID.to_string();
    let items: Vec<Value> = flows
        .into_iter()
        .filter(|f| value_mentions(&f.packet_handle_iface_name, tun, &link))
        .map(|f| json!({
            "flow_id": f.flow_id,
            "name": f.name,
            "enable": f.enable,
            "target": f.packet_handle_iface_name,
            "reason": "app_egress_not_user_editable",
            "legacy_invalid": true,
        }))
        .collect();
    Ok(Json(json!({ "items": items, "readonly": true })))
}

fn value_mentions(value: &Value, tun: &str, link: &str) -> bool {
    match value {
        Value::String(s) => s == tun || s == link,
        Value::Array(items) => items.iter().any(|v| value_mentions(v, tun, link)),
        Value::Object(map) => map.values().any(|v| value_mentions(v, tun, link)),
        _ => false,
    }
}

#[utoipa::path(
    put,
    path = "/app-wirings/{app_id}",
    tag = "AppWiring",
    operation_id = "put_app_wiring",
    params(("app_id" = String, Path, description = "应用标识")),
    responses((status = 409, description = "Readonly"))
)]
async fn put_app_wiring(Path(_app_id): Path<String>) -> ApiResult<Json<Value>> {
    Err(readonly_error("E_SYSTEM_RESOURCE_READONLY", "接线由系统托管，不能直接修改"))
}

#[utoipa::path(
    delete,
    path = "/app-wirings/{app_id}",
    tag = "AppWiring",
    operation_id = "delete_app_wiring",
    params(("app_id" = String, Path, description = "应用标识")),
    responses((status = 409, description = "Use uninstall"))
)]
async fn delete_app_wiring(Path(_app_id): Path<String>) -> ApiResult<Json<Value>> {
    Err(readonly_error("E_USE_APP_UNINSTALL", "接线不能直接删除，请走应用卸载"))
}

#[utoipa::path(
    put,
    path = "/system-flows/{system_flow_id}",
    tag = "AppWiring",
    operation_id = "put_system_flow",
    params(("system_flow_id" = String, Path, description = "系统 Flow ID")),
    responses((status = 409, description = "Readonly"))
)]
async fn put_system_flow(Path(_system_flow_id): Path<String>) -> ApiResult<Json<Value>> {
    Err(readonly_error("E_SYSTEM_RESOURCE_READONLY", "系统 Flow 只读"))
}

#[utoipa::path(
    delete,
    path = "/system-flows/{system_flow_id}",
    tag = "AppWiring",
    operation_id = "delete_system_flow",
    params(("system_flow_id" = String, Path, description = "系统 Flow ID")),
    responses((status = 409, description = "Readonly"))
)]
async fn delete_system_flow(Path(_system_flow_id): Path<String>) -> ApiResult<Json<Value>> {
    Err(readonly_error("E_SYSTEM_RESOURCE_READONLY", "系统 Flow 只读"))
}

pub fn get_wiring_paths() -> OpenApiRouter<LandscapeApp> {
    OpenApiRouter::new()
        // `routes!` 把同一组里的所有 handler 注册到组内每个 path；列表和详情是
        // 两个 path，必须分组，否则 `/app-wirings` 会同时挂两个 GET 而 panic。
        .routes(routes!(list_app_wirings))
        .routes(routes!(get_app_wiring, put_app_wiring, delete_app_wiring))
        .routes(routes!(list_scopes))
        .routes(routes!(get_scope))
        .routes(routes!(list_system_flows))
        .routes(routes!(get_system_flow, put_system_flow, delete_system_flow))
        .routes(routes!(list_failover_events))
        .routes(routes!(list_legacy_flows))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn router_builds_without_overlapping_methods() {
        let _ = get_wiring_paths().split_for_parts();
    }

    #[test]
    fn legacy_flow_detects_tun_name_and_link_id() {
        let by_name = json!([
            { "target": { "t": "interface", "name": "eth0" }, "weight": 1 },
            { "target": { "t": "interface", "name": "landscape-tun" }, "weight": 2 }
        ]);
        assert!(value_mentions(
            &by_name,
            MIHOMO_TUN_IFACE,
            &MIHOMO_TUN_LINK_ID.to_string()
        ));

        let by_id = json!({ "target": { "t": "interface", "link_id": MIHOMO_TUN_LINK_ID.to_string() } });
        assert!(value_mentions(
            &by_id,
            MIHOMO_TUN_IFACE,
            &MIHOMO_TUN_LINK_ID.to_string()
        ));
    }

    #[test]
    fn legacy_flow_ignores_unrelated_targets() {
        let value = json!([
            { "target": { "t": "interface", "name": "eth0" } },
            { "target": { "t": "interface", "name": "landscape-tun0" } }
        ]);
        assert!(!value_mentions(
            &value,
            MIHOMO_TUN_IFACE,
            &MIHOMO_TUN_LINK_ID.to_string()
        ));
    }
}
