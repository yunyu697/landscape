use sea_orm_migration::prelude::*;

/// Phase 3.5 更新作业与 scope 动作表。
///
/// 语义与约束以 `docs/design/phase-3.5-update-persistence.sql` 为准；这里用
/// SQLite DDL 原样落地，避免 SeaQuery 表达不了复合主键与多项 CHECK 时出现
/// 迁移文件和设计稿两套约束。迁移只建表，不改任何现有表或运行时行为。
#[derive(DeriveMigrationName)]
pub struct Migration;

const CREATE_UPDATE_JOBS: &str = r#"
CREATE TABLE update_jobs (
  job_id                       TEXT PRIMARY KEY,
  job_kind                     TEXT NOT NULL,
  app_id                       TEXT NOT NULL,
  channel                      TEXT,
  from_version                 TEXT,
  to_version                   TEXT,
  stage                        TEXT NOT NULL,
  interrupted_stage            TEXT,
  progress                     INTEGER NOT NULL DEFAULT 0,
  mirror                       TEXT,
  sha256                       TEXT,
  bytes                        INTEGER,
  downtime_ms                  INTEGER,
  egress_before                INTEGER,
  egress_after                 INTEGER,
  rolled_back                  INTEGER NOT NULL DEFAULT 0,
  restore_active_on_success    INTEGER NOT NULL DEFAULT 1,
  skipped                      INTEGER NOT NULL DEFAULT 0,
  message                      TEXT NOT NULL DEFAULT '',
  error                        TEXT,
  started_at                   INTEGER NOT NULL,
  finished_at                  INTEGER,
  created_at                   INTEGER NOT NULL,
  updated_at                   INTEGER NOT NULL,
  CHECK (job_kind IN ('upgrade', 'rollback', 'upload')),
  CHECK (
    (job_kind = 'upgrade' AND channel IS NOT NULL AND channel IN ('stable', 'preview'))
    OR (job_kind IN ('rollback', 'upload') AND channel IS NULL)
  ),
  CHECK (stage IN ('checking', 'downloading', 'verifying', 'backing_up', 'quiescing',
                   'installing', 'restarting', 'gating', 'rolling_back',
                   'reconciling', 'done', 'failed')),
  CHECK (interrupted_stage IS NULL OR interrupted_stage IN ('checking', 'downloading', 'verifying', 'backing_up', 'quiescing',
                   'installing', 'restarting', 'gating', 'rolling_back')),
  CHECK (stage <> 'reconciling' OR interrupted_stage IS NOT NULL),
  CHECK (progress BETWEEN 0 AND 100),
  CHECK (stage <> 'done' OR progress = 100),
  CHECK (
    (stage IN ('done', 'failed') AND finished_at IS NOT NULL)
    OR (stage NOT IN ('done', 'failed') AND finished_at IS NULL)
  ),
  CHECK (egress_before IS NULL OR egress_before IN (0, 1)),
  CHECK (egress_after IS NULL OR egress_after IN (0, 1)),
  CHECK (rolled_back IN (0, 1)),
  CHECK (restore_active_on_success IN (0, 1)),
  CHECK (skipped IN (0, 1))
)
"#;

const CREATE_UPDATE_SCOPE_ACTIONS: &str = r#"
CREATE TABLE update_scope_actions (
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

const CREATE_INDEXES: &[&str] = &[
    "CREATE INDEX ix_update_jobs_app_time ON update_jobs(app_id, started_at DESC)",
    "CREATE INDEX ix_update_jobs_stage ON update_jobs(stage)",
    "CREATE INDEX ix_update_scope_actions_result ON update_scope_actions(job_id, result)",
    "CREATE INDEX ix_update_scope_actions_scope_time ON update_scope_actions(scope_id, created_at DESC)",
];

const DROP_OBJECTS: &[&str] = &[
    "DROP INDEX IF EXISTS ix_update_scope_actions_scope_time",
    "DROP INDEX IF EXISTS ix_update_scope_actions_result",
    "DROP INDEX IF EXISTS ix_update_jobs_stage",
    "DROP INDEX IF EXISTS ix_update_jobs_app_time",
    "DROP TABLE IF EXISTS update_scope_actions",
    "DROP TABLE IF EXISTS update_jobs",
];

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        db.execute_unprepared(CREATE_UPDATE_JOBS).await?;
        db.execute_unprepared(CREATE_UPDATE_SCOPE_ACTIONS).await?;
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

    /// 测试用建行 SQL：参数与 `update_jobs` 的列一一对应，拆结构体反而更难对照。
    #[allow(clippy::too_many_arguments)]
    fn job_insert(
        id: &str,
        kind: &str,
        channel: &str,
        stage: &str,
        interrupted: &str,
        progress: i32,
        finished: &str,
        skipped: i32,
    ) -> String {
        format!(
            "INSERT INTO update_jobs (
                job_id, job_kind, app_id, channel, from_version, to_version, stage,
                interrupted_stage, progress, mirror, sha256, bytes, downtime_ms,
                egress_before, egress_after, rolled_back, restore_active_on_success,
                skipped, message, error, started_at, finished_at, created_at, updated_at
            ) VALUES (
                '{id}', '{kind}', 'mihomo', {channel}, NULL, '1.0.0', '{stage}',
                {interrupted}, {progress}, NULL, NULL, NULL, NULL, NULL, NULL, 0, 1,
                {skipped}, '', NULL, 1, {finished}, 1, 1
            )"
        )
    }

    async fn insert_job<C: ConnectionTrait>(db: &C, sql: &str) -> Result<(), DbErr> {
        db.execute_unprepared(sql).await.map(|_| ())
    }

    #[tokio::test]
    async fn migration_up_down_and_constraints() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        db.execute_unprepared("PRAGMA foreign_keys = ON").await.unwrap();

        let manager = SchemaManager::new(&db);
        Migration.up(&manager).await.unwrap();
        let conn = manager.get_connection();

        let valid = [
            job_insert("upgrade-stable", "upgrade", "'stable'", "checking", "NULL", 0, "NULL", 0),
            job_insert("upgrade-preview", "upgrade", "'preview'", "done", "NULL", 100, "2", 0),
            job_insert("rollback-ok", "rollback", "NULL", "installing", "NULL", 60, "NULL", 0),
            job_insert("upload-skipped", "upload", "NULL", "done", "NULL", 100, "2", 1),
            job_insert(
                "reconcile-quiescing",
                "upgrade",
                "'stable'",
                "reconciling",
                "'quiescing'",
                40,
                "NULL",
                0,
            ),
        ];
        for sql in valid {
            insert_job(conn, &sql).await.unwrap_or_else(|err| panic!("{err}\n{sql}"));
        }

        let invalid = [
            // rollback 不允许 channel
            job_insert(
                "bad-rollback-channel",
                "rollback",
                "'stable'",
                "checking",
                "NULL",
                0,
                "NULL",
                0,
            ),
            // upgrade 必须带 channel；NULL 不能让 CHECK 整体变 NULL 后放行
            job_insert("bad-upgrade-null", "upgrade", "NULL", "checking", "NULL", 0, "NULL", 0),
            // 未知 job_kind
            job_insert("bad-kind", "install", "NULL", "checking", "NULL", 0, "NULL", 0),
            // done 必须 progress=100
            job_insert("bad-done-progress", "rollback", "NULL", "done", "NULL", 99, "2", 0),
            // done 必须有 finished_at
            job_insert("bad-done-no-finished", "rollback", "NULL", "done", "NULL", 100, "NULL", 0),
            // failed 必须有 finished_at
            job_insert(
                "bad-failed-no-finished",
                "rollback",
                "NULL",
                "failed",
                "NULL",
                100,
                "NULL",
                0,
            ),
            // 非终态不能带 finished_at
            job_insert("bad-running-finished", "rollback", "NULL", "checking", "NULL", 0, "2", 0),
            // skipped 只能是 0/1
            job_insert("bad-skipped", "upload", "NULL", "done", "NULL", 100, "2", 2),
            // reconciling 必须记录 interrupted_stage
            job_insert(
                "bad-reconcile-missing",
                "rollback",
                "NULL",
                "reconciling",
                "NULL",
                50,
                "NULL",
                0,
            ),
            // interrupted_stage 不在允许枚举内
            job_insert(
                "bad-interrupted",
                "rollback",
                "NULL",
                "reconciling",
                "'queued'",
                50,
                "NULL",
                0,
            ),
            // stage 不在允许枚举内
            job_insert("bad-stage", "rollback", "NULL", "bogus", "NULL", 0, "NULL", 0),
        ];
        for sql in invalid {
            assert!(insert_job(conn, &sql).await.is_err(), "应被拒绝：\n{sql}");
        }

        let action_valid = [
            "INSERT INTO update_scope_actions (job_id, scope_id, action_kind, switched_to, result, created_at, updated_at)
             VALUES ('rollback-ok', 'lan', 'switch_to_standby', 'mihomo', 'success', 1, 1)",
            "INSERT INTO update_scope_actions (job_id, scope_id, action_kind, fallback_action, result, created_at, updated_at)
             VALUES ('rollback-ok', 'lan2', 'fallback_direct', 'direct', 'success', 1, 1)",
            "INSERT INTO update_scope_actions (job_id, scope_id, action_kind, result, created_at, updated_at)
             VALUES ('rollback-ok', 'lan3', 'noop', 'skipped', 1, 1)",
        ];
        for sql in action_valid {
            conn.execute_unprepared(sql).await.unwrap_or_else(|err| panic!("{err}\n{sql}"));
        }

        let action_invalid = [
            // noop 不能 reverted
            "INSERT INTO update_scope_actions (job_id, scope_id, action_kind, result, created_at, updated_at)
             VALUES ('rollback-ok', 'bad1', 'noop', 'reverted', 1, 1)",
            // 切备必须有 switched_to
            "INSERT INTO update_scope_actions (job_id, scope_id, action_kind, result, created_at, updated_at)
             VALUES ('rollback-ok', 'bad2', 'switch_to_standby', 'pending', 1, 1)",
            // fallback 类型必须匹配 fallback_action
            "INSERT INTO update_scope_actions (job_id, scope_id, action_kind, fallback_action, result, created_at, updated_at)
             VALUES ('rollback-ok', 'bad3', 'fallback_direct', 'drop', 'pending', 1, 1)",
            // restore_active 只允许 fallback 行
            "INSERT INTO update_scope_actions (job_id, scope_id, action_kind, restore_active, result, created_at, updated_at)
             VALUES ('rollback-ok', 'bad4', 'noop', 1, 'pending', 1, 1)",
            // 外键必须指向已有作业
            "INSERT INTO update_scope_actions (job_id, scope_id, action_kind, result, created_at, updated_at)
             VALUES ('missing-job', 'bad5', 'noop', 'pending', 1, 1)",
        ];
        for sql in action_invalid {
            assert!(conn.execute_unprepared(sql).await.is_err(), "应被拒绝：\n{sql}");
        }

        Migration.down(&manager).await.unwrap();
        assert!(
            conn.execute_unprepared(&job_insert(
                "after-down",
                "rollback",
                "NULL",
                "checking",
                "NULL",
                0,
                "NULL",
                0
            ))
            .await
            .is_err()
        );
    }
}
