-- Landscape Phase 3.5 参考迁移脚本：更新作业与 scope 动作
--
-- 用途：给 update_jobs / update_scope_actions 做 SQL 级对照与测试。
-- 状态：设计稿，不是已接入 sea-orm-migration 的迁移文件。
-- 迁移名暂定：m20261206_010000_update_jobs（按实际落地日期调整）。
--
-- 设计要点：
-- 1. update_jobs 不存 scope_actions_json；API 的 scope_actions_json 由 update_scope_actions 读模型拼出。
-- 2. 每个 scope 一行，切备/fallback 过程逐行更新，不整体重写 JSON。
-- 3. scope_id / wiring_id 不建外键，保留应用卸载后的历史快照。
-- 4. stage 迁移图见 update-and-maintenance.md 7.1；SQL 只保证枚举和终态字段，迁移用 Rust CAS 保证。
-- 5. result=reverted 表示动作已执行、又被中止补偿恢复；noop 不能 reverted。
-- 6. job_kind 决定作业语义；channel 只用于 upgrade；rollback/upload 的 channel 必须为空。
-- 7. interrupted_stage 记录进入 reconciling 前的阶段；没有它，quiescing 中止补偿和 rolling_back 失败判定都无从区分。
-- 8. job_kind/阶段路径/终态语义已冻结在 update-and-maintenance.md 7.5；本脚本只负责约束，不替代实现契约。

PRAGMA foreign_keys = ON;

BEGIN;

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
);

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
);

CREATE INDEX ix_update_jobs_app_time
  ON update_jobs(app_id, started_at DESC);

CREATE INDEX ix_update_jobs_stage
  ON update_jobs(stage);

CREATE INDEX ix_update_scope_actions_result
  ON update_scope_actions(job_id, result);

CREATE INDEX ix_update_scope_actions_scope_time
  ON update_scope_actions(scope_id, created_at DESC);

COMMIT;

-- 回滚（手工执行，按依赖顺序）：
-- DROP INDEX ix_update_scope_actions_scope_time;
-- DROP INDEX ix_update_scope_actions_result;
-- DROP INDEX ix_update_jobs_stage;
-- DROP INDEX ix_update_jobs_app_time;
-- DROP TABLE update_scope_actions;
-- DROP TABLE update_jobs;
