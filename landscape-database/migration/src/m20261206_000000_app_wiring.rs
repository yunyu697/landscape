use sea_orm_migration::prelude::*;

/// Phase 1：应用接线、scope 归属、系统 Flow 影子行与切换审计。
///
/// 只建表和索引，不创建真实 `flow_configs` 行，也不改现有流量路径。
/// 语义以 `docs/design/phase-1-migration.sql` 与
/// `docs/design/app-wiring-contract.md` 为准。
#[derive(DeriveMigrationName)]
pub struct Migration;

const CREATE_APP_WIRING: &str = r#"
CREATE TABLE app_wiring (
  wiring_id            TEXT PRIMARY KEY,
  app_id               TEXT NOT NULL UNIQUE,
  wiring_kind          TEXT NOT NULL,
  iface_name           TEXT NOT NULL UNIQUE,
  subnet               TEXT NOT NULL UNIQUE,
  link_id              TEXT NOT NULL UNIQUE,
  mtu                  INTEGER NOT NULL DEFAULT 1500,
  mixed_port           INTEGER NOT NULL UNIQUE,
  controller_port      INTEGER NOT NULL UNIQUE,
  dns_port             INTEGER NOT NULL UNIQUE,
  dns_upstream         TEXT NOT NULL,
  state                TEXT NOT NULL,
  health_json          TEXT NOT NULL DEFAULT '{}',
  last_ifindex         INTEGER,
  managed_config_hash  TEXT,
  last_error           TEXT,
  materialized_at      INTEGER,
  last_health_at       INTEGER,
  created_at           INTEGER NOT NULL,
  updated_at           INTEGER NOT NULL,
  readonly             INTEGER NOT NULL DEFAULT 1,
  CHECK (wiring_kind IN ('transparent_egress')),
  CHECK (state IN ('reserved', 'materializing', 'active', 'detached', 'degraded', 'deleting', 'deleted')),
  CHECK (readonly = 1)
)
"#;

const CREATE_SCOPE_OWNERSHIP: &str = r#"
CREATE TABLE scope_ownership (
  scope_id                 TEXT PRIMARY KEY,
  scope_kind               TEXT NOT NULL,
  scope_ref                TEXT,
  preferred_primary_egress TEXT,
  standby_egress           TEXT,
  active_egress            TEXT,
  failover_policy          TEXT NOT NULL,
  ipv6_policy              TEXT NOT NULL DEFAULT 'direct',
  state                    TEXT NOT NULL,
  maintenance              INTEGER NOT NULL DEFAULT 0,
  last_switch_at           INTEGER,
  switch_count_1h          INTEGER NOT NULL DEFAULT 0,
  health_epoch             INTEGER NOT NULL DEFAULT 0,
  last_reason              TEXT,
  version                  INTEGER NOT NULL DEFAULT 1,
  created_at               INTEGER NOT NULL,
  updated_at               INTEGER NOT NULL,
  CHECK (scope_kind IN ('default_lan', 'group', 'device')),
  CHECK (failover_policy IN ('manual', 'on_unexpected_failure')),
  CHECK (ipv6_policy IN ('direct', 'drop', 'proxy')),
  CHECK (state IN ('normal', 'standby_active', 'manual_hold', 'both_down', 'flapping')),
  CHECK (maintenance IN (0, 1)),
  FOREIGN KEY (preferred_primary_egress) REFERENCES app_wiring(wiring_id) ON DELETE SET NULL,
  FOREIGN KEY (standby_egress) REFERENCES app_wiring(wiring_id) ON DELETE SET NULL,
  FOREIGN KEY (active_egress) REFERENCES app_wiring(wiring_id) ON DELETE SET NULL
)
"#;

const CREATE_SCOPE_INDEXES: &[&str] = &[
    "CREATE UNIQUE INDEX ux_scope_ref ON scope_ownership(scope_kind, COALESCE(scope_ref, ''))",
    "CREATE UNIQUE INDEX ux_scope_default_lan ON scope_ownership(scope_kind) WHERE scope_kind = 'default_lan'",
];

const CREATE_SYSTEM_FLOW: &str = r#"
CREATE TABLE system_flow (
  system_flow_id      TEXT PRIMARY KEY,
  flow_id             INTEGER UNIQUE,
  flow_config_id      TEXT UNIQUE,
  scope_id            TEXT NOT NULL UNIQUE,
  target_egress       TEXT,
  fallback_action     TEXT NOT NULL DEFAULT 'direct',
  match_summary_json  TEXT NOT NULL,
  match_hash          TEXT NOT NULL,
  compiled_revision   INTEGER NOT NULL DEFAULT 0,
  state               TEXT NOT NULL,
  readonly            INTEGER NOT NULL DEFAULT 1,
  last_compiled_at    INTEGER,
  last_error          TEXT,
  created_at          INTEGER NOT NULL,
  updated_at          INTEGER NOT NULL,
  CHECK (fallback_action IN ('direct', 'drop')),
  CHECK (state IN ('pending', 'active', 'disabled', 'error')),
  CHECK (readonly = 1),
  FOREIGN KEY (flow_config_id) REFERENCES flow_configs(id) ON DELETE CASCADE,
  FOREIGN KEY (scope_id) REFERENCES scope_ownership(scope_id) ON DELETE RESTRICT,
  FOREIGN KEY (target_egress) REFERENCES app_wiring(wiring_id) ON DELETE SET NULL
)
"#;

const CREATE_FAILOVER_EVENT: &str = r#"
CREATE TABLE failover_event (
  event_id       TEXT PRIMARY KEY,
  scope_id       TEXT NOT NULL,
  event_type     TEXT NOT NULL,
  from_egress    TEXT,
  to_egress      TEXT,
  reason         TEXT NOT NULL,
  actor          TEXT NOT NULL,
  result         TEXT NOT NULL,
  occurred_at    INTEGER NOT NULL,
  completed_at   INTEGER,
  duration_ms    INTEGER,
  detail_json    TEXT NOT NULL DEFAULT '{}',
  CHECK (actor IN ('system', 'user', 'migration')),
  CHECK (result IN ('success', 'failed', 'partial', 'skipped'))
)
"#;

const CREATE_INDEXES: &[&str] = &[
    "CREATE INDEX ix_failover_scope_time ON failover_event(scope_id, occurred_at DESC)",
    "CREATE INDEX ix_app_wiring_state ON app_wiring(state)",
    "CREATE INDEX ix_scope_state ON scope_ownership(state)",
    "CREATE INDEX ix_system_flow_state ON system_flow(state)",
    "CREATE INDEX ix_failover_type_time ON failover_event(event_type, occurred_at DESC)",
];

const DROP_OBJECTS: &[&str] = &[
    "DROP INDEX IF EXISTS ix_failover_type_time",
    "DROP INDEX IF EXISTS ix_system_flow_state",
    "DROP INDEX IF EXISTS ix_scope_state",
    "DROP INDEX IF EXISTS ix_app_wiring_state",
    "DROP INDEX IF EXISTS ix_failover_scope_time",
    "DROP INDEX IF EXISTS ux_scope_default_lan",
    "DROP INDEX IF EXISTS ux_scope_ref",
    "DROP TABLE IF EXISTS failover_event",
    "DROP TABLE IF EXISTS system_flow",
    "DROP TABLE IF EXISTS scope_ownership",
    "DROP TABLE IF EXISTS app_wiring",
];

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        db.execute_unprepared(CREATE_APP_WIRING).await?;
        db.execute_unprepared(CREATE_SCOPE_OWNERSHIP).await?;
        for stmt in CREATE_SCOPE_INDEXES {
            db.execute_unprepared(stmt).await?;
        }
        db.execute_unprepared(CREATE_SYSTEM_FLOW).await?;
        db.execute_unprepared(CREATE_FAILOVER_EVENT).await?;
        for stmt in CREATE_INDEXES {
            db.execute_unprepared(stmt).await?;
        }
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        for stmt in DROP_OBJECTS {
            db.execute_unprepared(stmt).await?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sea_orm_migration::sea_orm::{ConnectionTrait, Database};

    const WIRING: &str = "INSERT INTO app_wiring (
        wiring_id, app_id, wiring_kind, iface_name, subnet, link_id, mtu,
        mixed_port, controller_port, dns_port, dns_upstream, state, health_json,
        created_at, updated_at, readonly
    ) VALUES (
        'w1', 'mihomo', 'transparent_egress', 'landscape-tun', '198.18.0.1/30',
        'l1', 1500, 7891, 9095, 1053, '127.0.0.1:53', 'active', '{}', 1, 1, 1
    )";

    const SCOPE: &str = "INSERT INTO scope_ownership (
        scope_id, scope_kind, preferred_primary_egress, active_egress,
        failover_policy, ipv6_policy, state, created_at, updated_at
    ) VALUES ('s1', 'default_lan', 'w1', 'w1', 'on_unexpected_failure', 'direct', 'normal', 1, 1)";

    #[tokio::test]
    async fn migration_up_down_and_constraints() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        db.execute_unprepared("PRAGMA foreign_keys = ON").await.unwrap();
        // 正式迁移链里 flow_configs 已在更早的迁移建好；单测只补一个最小父表，
        // 否则 SQLite 在开启外键时拒绝创建引用不存在表的 system_flow。
        db.execute_unprepared("CREATE TABLE flow_configs (id TEXT PRIMARY KEY)")
            .await
            .unwrap();
        let manager = SchemaManager::new(&db);
        Migration.up(&manager).await.unwrap();
        let conn = manager.get_connection();

        conn.execute_unprepared(WIRING).await.unwrap();
        conn.execute_unprepared(SCOPE).await.unwrap();
        conn.execute_unprepared(
            "INSERT INTO system_flow (
                system_flow_id, scope_id, target_egress, fallback_action,
                match_summary_json, match_hash, state, created_at, updated_at
            ) VALUES ('f1', 's1', 'w1', 'direct', '{}', 'h', 'pending', 1, 1)",
        )
        .await
        .unwrap();
        conn.execute_unprepared(
            "INSERT INTO failover_event (
                event_id, scope_id, event_type, to_egress, reason, actor, result, occurred_at
            ) VALUES ('e1', 's1', 'migration', 'w1', 'migration', 'migration', 'success', 1)",
        )
        .await
        .unwrap();

        // 只允许一条 default_lan
        assert!(conn
            .execute_unprepared(
                "INSERT INTO scope_ownership (
                    scope_id, scope_kind, failover_policy, ipv6_policy, state, created_at, updated_at
                ) VALUES ('s2', 'default_lan', 'manual', 'direct', 'normal', 1, 1)"
            )
            .await
            .is_err());
        // readonly 固定为 1
        assert!(conn
            .execute_unprepared(
                "INSERT INTO app_wiring (
                    wiring_id, app_id, wiring_kind, iface_name, subnet, link_id,
                    mixed_port, controller_port, dns_port, dns_upstream, state,
                    created_at, updated_at, readonly
                ) VALUES ('w2', 'sing-box', 'transparent_egress', 'tun2', '198.18.0.2/30',
                    'l2', 7892, 9096, 1054, '127.0.0.1:53', 'reserved', 1, 1, 0)"
            )
            .await
            .is_err());
        // 未知状态拒绝
        assert!(conn
            .execute_unprepared(
                "UPDATE scope_ownership SET state = 'bogus' WHERE scope_id = 's1'"
            )
            .await
            .is_err());

        Migration.down(&manager).await.unwrap();
        assert!(conn
            .execute_unprepared(WIRING)
            .await
            .is_err());
    }
}
