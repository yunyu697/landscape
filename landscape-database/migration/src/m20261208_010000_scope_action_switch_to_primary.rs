use sea_orm_migration::prelude::*;

/// `update_scope_actions.action_kind` 原先只有 `switch_to_standby` /
/// `fallback_direct` / `fallback_drop` / `noop` 四值，维护接管里“切回 preferred
/// primary”只能借用 `switch_to_standby`，靠 `switched_to` 反推方向。审计上分不清
/// “升级时切到备位”和“升级时切回主用”，这里给枚举加第五个值。
///
/// SQLite 不支持改 CHECK，只能按重建表处理：建新表 → 拷行 → 删旧表 → 改名 →
/// 重建两个索引。回滚时把 `switch_to_primary` 折回 `switch_to_standby`，
/// 否则旧 CHECK 会拒掉已有行、down 直接失败。
#[derive(DeriveMigrationName)]
pub struct Migration;

const CREATE_WITH_PRIMARY: &str = r#"
CREATE TABLE update_scope_actions_new (
  job_id              TEXT NOT NULL,
  scope_id            TEXT NOT NULL,
  action_kind         TEXT NOT NULL,
  before_active       TEXT,
  before_active_app   TEXT,
  switched_to         TEXT,
  switched_to_app     TEXT,
  fallback_action     TEXT,
  restore_active      INTEGER NOT NULL DEFAULT 0,
  result              TEXT NOT NULL DEFAULT 'pending',
  error               TEXT,
  created_at          INTEGER NOT NULL,
  updated_at          INTEGER NOT NULL,
  PRIMARY KEY (job_id, scope_id),
  FOREIGN KEY (job_id) REFERENCES update_jobs(job_id) ON DELETE CASCADE,
  CHECK (action_kind IN ('switch_to_standby', 'switch_to_primary', 'fallback_direct', 'fallback_drop', 'noop')),
  CHECK (fallback_action IS NULL OR fallback_action IN ('direct', 'drop')),
  CHECK (restore_active IN (0, 1)),
  CHECK (result IN ('pending', 'success', 'failed', 'skipped', 'reverted')),
  CHECK (result <> 'reverted' OR action_kind <> 'noop'),
  CHECK (
    (action_kind IN ('switch_to_standby', 'switch_to_primary') AND switched_to IS NOT NULL)
    OR (action_kind NOT IN ('switch_to_standby', 'switch_to_primary') AND switched_to IS NULL)
  ),
  CHECK (
    (action_kind = 'fallback_direct' AND fallback_action = 'direct')
    OR (action_kind = 'fallback_drop' AND fallback_action = 'drop')
    OR (action_kind IN ('switch_to_standby', 'switch_to_primary', 'noop'))
  ),
  CHECK (
    (action_kind IN ('switch_to_standby', 'switch_to_primary', 'noop') AND fallback_action IS NULL)
    OR (action_kind IN ('fallback_direct', 'fallback_drop'))
  ),
  CHECK (restore_active = 0 OR action_kind IN ('fallback_direct', 'fallback_drop'))
)
"#;

const CREATE_WITHOUT_PRIMARY: &str = r#"
CREATE TABLE update_scope_actions_old (
  job_id              TEXT NOT NULL,
  scope_id            TEXT NOT NULL,
  action_kind         TEXT NOT NULL,
  before_active       TEXT,
  before_active_app   TEXT,
  switched_to         TEXT,
  switched_to_app     TEXT,
  fallback_action     TEXT,
  restore_active      INTEGER NOT NULL DEFAULT 0,
  result              TEXT NOT NULL DEFAULT 'pending',
  error               TEXT,
  created_at          INTEGER NOT NULL,
  updated_at          INTEGER NOT NULL,
  PRIMARY KEY (job_id, scope_id),
  FOREIGN KEY (job_id) REFERENCES update_jobs(job_id) ON DELETE CASCADE,
  CHECK (action_kind IN ('switch_to_standby', 'fallback_direct', 'fallback_drop', 'noop')),
  CHECK (fallback_action IS NULL OR fallback_action IN ('direct', 'drop')),
  CHECK (restore_active IN (0, 1)),
  CHECK (result IN ('pending', 'success', 'failed', 'skipped', 'reverted')),
  CHECK (result <> 'reverted' OR action_kind <> 'noop'),
  CHECK (
    (action_kind = 'switch_to_standby' AND switched_to IS NOT NULL)
    OR (action_kind <> 'switch_to_standby' AND switched_to IS NULL)
  ),
  CHECK (
    (action_kind = 'fallback_direct' AND fallback_action = 'direct')
    OR (action_kind = 'fallback_drop' AND fallback_action = 'drop')
    OR (action_kind IN ('switch_to_standby', 'noop'))
  ),
  CHECK (
    (action_kind IN ('switch_to_standby', 'noop') AND fallback_action IS NULL)
    OR (action_kind IN ('fallback_direct', 'fallback_drop'))
  ),
  CHECK (restore_active = 0 OR action_kind IN ('fallback_direct', 'fallback_drop'))
)
"#;

const COLUMNS: &str = "job_id, scope_id, action_kind, before_active, before_active_app,
    switched_to, switched_to_app, fallback_action, restore_active, result, error,
    created_at, updated_at";

const CREATE_INDEXES: &[&str] = &[
    "CREATE INDEX ix_update_scope_actions_result ON update_scope_actions(job_id, result)",
    "CREATE INDEX ix_update_scope_actions_scope_time ON update_scope_actions(scope_id, created_at DESC)",
];

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        db.execute_unprepared(CREATE_WITH_PRIMARY).await?;
        db.execute_unprepared(&format!(
            "INSERT INTO update_scope_actions_new ({COLUMNS}) SELECT {COLUMNS} FROM update_scope_actions"
        ))
        .await?;
        db.execute_unprepared("DROP TABLE update_scope_actions").await?;
        db.execute_unprepared(
            "ALTER TABLE update_scope_actions_new RENAME TO update_scope_actions",
        )
        .await?;
        for sql in CREATE_INDEXES {
            db.execute_unprepared(sql).await?;
        }
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        db.execute_unprepared(CREATE_WITHOUT_PRIMARY).await?;
        db.execute_unprepared(
            "INSERT INTO update_scope_actions_old (job_id, scope_id, action_kind, before_active,
                before_active_app, switched_to, switched_to_app, fallback_action, restore_active,
                result, error, created_at, updated_at)
             SELECT job_id, scope_id,
                CASE action_kind WHEN 'switch_to_primary' THEN 'switch_to_standby' ELSE action_kind END,
                before_active, before_active_app, switched_to, switched_to_app, fallback_action,
                restore_active, result, error, created_at, updated_at
             FROM update_scope_actions",
        )
        .await?;
        db.execute_unprepared("DROP TABLE update_scope_actions").await?;
        db.execute_unprepared(
            "ALTER TABLE update_scope_actions_old RENAME TO update_scope_actions",
        )
        .await?;
        for sql in CREATE_INDEXES {
            db.execute_unprepared(sql).await?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sea_orm_migration::sea_orm::{ConnectionTrait, Database, DbBackend, Statement};

    async fn seed(db: &sea_orm_migration::sea_orm::DatabaseConnection) {
        db.execute_unprepared("CREATE TABLE update_jobs (job_id TEXT PRIMARY KEY)").await.unwrap();
        db.execute_unprepared(
            "CREATE TABLE update_scope_actions (
                job_id TEXT NOT NULL,
                scope_id TEXT NOT NULL,
                action_kind TEXT NOT NULL,
                before_active TEXT,
                before_active_app TEXT,
                switched_to TEXT,
                switched_to_app TEXT,
                fallback_action TEXT,
                restore_active INTEGER NOT NULL DEFAULT 0,
                result TEXT NOT NULL DEFAULT 'pending',
                error TEXT,
                created_at INTEGER NOT NULL,
                updated_at INTEGER NOT NULL,
                PRIMARY KEY (job_id, scope_id),
                FOREIGN KEY (job_id) REFERENCES update_jobs(job_id) ON DELETE CASCADE,
                CHECK (action_kind IN ('switch_to_standby', 'fallback_direct', 'fallback_drop', 'noop')),
                CHECK (
                    (action_kind = 'switch_to_standby' AND switched_to IS NOT NULL)
                    OR (action_kind <> 'switch_to_standby' AND switched_to IS NULL)
                )
            )",
        )
        .await
        .unwrap();
        db.execute_unprepared("INSERT INTO update_jobs VALUES ('j1')").await.unwrap();
        db.execute_unprepared(
            "INSERT INTO update_scope_actions (job_id, scope_id, action_kind, switched_to,
                result, created_at, updated_at) VALUES ('j1', 's1', 'switch_to_standby', 'e1',
                'success', 1, 1)",
        )
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn primary_switch_is_rejected_before_and_allowed_after() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        db.execute_unprepared("PRAGMA foreign_keys = ON").await.unwrap();
        seed(&db).await;

        db.execute_unprepared(
            "INSERT INTO update_scope_actions (job_id, scope_id, action_kind, switched_to,
                result, created_at, updated_at) VALUES ('j1', 's2', 'switch_to_primary', 'e2',
                'pending', 1, 1)",
        )
        .await
        .expect_err("switch_to_primary must violate the old CHECK");

        Migration.up(&SchemaManager::new(&db)).await.unwrap();

        db.execute_unprepared(
            "INSERT INTO update_scope_actions (job_id, scope_id, action_kind, switched_to,
                result, created_at, updated_at) VALUES ('j1', 's2', 'switch_to_primary', 'e2',
                'pending', 1, 1)",
        )
        .await
        .unwrap();

        // 旧行必须原样保留
        let rows = db
            .query_all(Statement::from_string(
                DbBackend::Sqlite,
                "SELECT action_kind, switched_to FROM update_scope_actions ORDER BY scope_id",
            ))
            .await
            .unwrap();
        assert_eq!(rows.len(), 2);
        let first: String = rows[0].try_get("", "action_kind").unwrap();
        assert_eq!(first, "switch_to_standby");
    }

    #[tokio::test]
    async fn down_folds_primary_back_to_standby() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        db.execute_unprepared("PRAGMA foreign_keys = ON").await.unwrap();
        seed(&db).await;

        Migration.up(&SchemaManager::new(&db)).await.unwrap();
        db.execute_unprepared(
            "INSERT INTO update_scope_actions (job_id, scope_id, action_kind, switched_to,
                result, created_at, updated_at) VALUES ('j1', 's2', 'switch_to_primary', 'e2',
                'success', 1, 1)",
        )
        .await
        .unwrap();

        Migration.down(&SchemaManager::new(&db)).await.unwrap();

        let rows = db
            .query_all(Statement::from_string(
                DbBackend::Sqlite,
                "SELECT action_kind FROM update_scope_actions ORDER BY scope_id",
            ))
            .await
            .unwrap();
        assert_eq!(rows.len(), 2);
        let folded: String = rows[1].try_get("", "action_kind").unwrap();
        assert_eq!(folded, "switch_to_standby");
    }
}
