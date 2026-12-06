use sea_orm_migration::prelude::*;

/// `flow_configs.id` 是 SeaORM `Uuid`，SQLite 实际存 BLOB；而
/// `system_flow.flow_config_id` 是 TEXT，给前端和 UUID 查询用。两者字节相同
/// 但 SQLite 外键按存储类型比较，TEXT 永远匹配不到 BLOB，发布 SystemFlow 时
/// 必然 `FOREIGN KEY constraint failed`。
///
/// 这里只移除这一条错误外键，保留字段、唯一约束和另外两条外键。逻辑引用仍由
/// `flow_id` + `flow_config_id` 维护，删除 Flow 时的清理由发布器负责。
#[derive(DeriveMigrationName)]
pub struct Migration;

const CREATE_SYSTEM_FLOW_WITHOUT_FLOW_FK: &str = r#"
CREATE TABLE system_flow_new (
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
  FOREIGN KEY (scope_id) REFERENCES scope_ownership(scope_id) ON DELETE RESTRICT,
  FOREIGN KEY (target_egress) REFERENCES app_wiring(wiring_id) ON DELETE SET NULL
)
"#;

const CREATE_SYSTEM_FLOW_WITH_FLOW_FK: &str = r#"
CREATE TABLE system_flow_old (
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

const COLUMNS: &str = "system_flow_id, flow_id, flow_config_id, scope_id, target_egress,
    fallback_action, match_summary_json, match_hash, compiled_revision, state, readonly,
    last_compiled_at, last_error, created_at, updated_at";

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        db.execute_unprepared(CREATE_SYSTEM_FLOW_WITHOUT_FLOW_FK).await?;
        db.execute_unprepared(&format!(
            "INSERT INTO system_flow_new ({COLUMNS}) SELECT {COLUMNS} FROM system_flow"
        ))
        .await?;
        db.execute_unprepared("DROP TABLE system_flow").await?;
        db.execute_unprepared("ALTER TABLE system_flow_new RENAME TO system_flow").await?;
        db.execute_unprepared("CREATE INDEX ix_system_flow_state ON system_flow(state)")
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        db.execute_unprepared(CREATE_SYSTEM_FLOW_WITH_FLOW_FK).await?;
        // The old schema cannot store the TEXT pointer while its parent is BLOB.
        // Keep the row and drop only the pointer on rollback.
        db.execute_unprepared(&format!(
            "INSERT INTO system_flow_old ({COLUMNS}) SELECT system_flow_id, flow_id, NULL,
                scope_id, target_egress, fallback_action, match_summary_json, match_hash,
                compiled_revision, state, readonly, last_compiled_at, last_error,
                created_at, updated_at FROM system_flow"
        ))
        .await?;
        db.execute_unprepared("DROP TABLE system_flow").await?;
        db.execute_unprepared("ALTER TABLE system_flow_old RENAME TO system_flow")
            .await?;
        db.execute_unprepared("CREATE INDEX ix_system_flow_state ON system_flow(state)")
            .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sea_orm_migration::sea_orm::{ConnectionTrait, Database};

    #[tokio::test]
    async fn text_pointer_to_blob_flow_id_is_allowed() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        db.execute_unprepared("PRAGMA foreign_keys = ON").await.unwrap();
        db.execute_unprepared("CREATE TABLE flow_configs (id UUID PRIMARY KEY)")
            .await
            .unwrap();
        db.execute_unprepared(
            "CREATE TABLE app_wiring (
                wiring_id TEXT PRIMARY KEY
            )",
        )
        .await
        .unwrap();
        db.execute_unprepared(
            "CREATE TABLE scope_ownership (
                scope_id TEXT PRIMARY KEY
            )",
        )
        .await
        .unwrap();
        db.execute_unprepared(
            "CREATE TABLE system_flow (
                system_flow_id TEXT PRIMARY KEY,
                flow_id INTEGER UNIQUE,
                flow_config_id TEXT UNIQUE,
                scope_id TEXT NOT NULL UNIQUE,
                target_egress TEXT,
                fallback_action TEXT NOT NULL DEFAULT 'direct',
                match_summary_json TEXT NOT NULL,
                match_hash TEXT NOT NULL,
                compiled_revision INTEGER NOT NULL DEFAULT 0,
                state TEXT NOT NULL,
                readonly INTEGER NOT NULL DEFAULT 1,
                last_compiled_at INTEGER,
                last_error TEXT,
                created_at INTEGER NOT NULL,
                updated_at INTEGER NOT NULL,
                FOREIGN KEY (flow_config_id) REFERENCES flow_configs(id) ON DELETE CASCADE
            )",
        )
        .await
        .unwrap();
        db.execute_unprepared("INSERT INTO app_wiring VALUES ('w1')").await.unwrap();
        db.execute_unprepared("INSERT INTO scope_ownership VALUES ('s1')").await.unwrap();
        db.execute_unprepared(
            "INSERT INTO flow_configs VALUES (X'00112233445566778899AABBCCDDEEFF')",
        )
        .await
        .unwrap();
        db.execute_unprepared(
            "INSERT INTO system_flow (system_flow_id, flow_id, flow_config_id, scope_id,
                match_summary_json, match_hash, state, created_at, updated_at)
             VALUES ('f1', 1, '00112233-4455-6677-8899-aabbccddeeff', 's1', '{}', 'h', 'active', 1, 1)",
        )
        .await
        .expect_err("TEXT pointer must fail against BLOB parent before the fix");

        Migration.up(&SchemaManager::new(&db)).await.unwrap();
        db.execute_unprepared(
            "INSERT INTO system_flow (system_flow_id, flow_id, flow_config_id, scope_id,
                match_summary_json, match_hash, state, created_at, updated_at)
             VALUES ('f1', 1, '00112233-4455-6677-8899-aabbccddeeff', 's1', '{}', 'h', 'active', 1, 1)",
        )
        .await
        .unwrap();
    }
}
