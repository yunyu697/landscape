-- Landscape Phase 1 参考迁移脚本
--
-- 用途：给 m20261206_000000_app_wiring 做 SQL 级对照与测试。
-- 状态：设计稿，不是已接入 sea-orm-migration 的迁移文件。
-- 前置：数据库里已有 flow_configs(id) 表。
-- 兼容：SQLite。MySQL/PostgreSQL 落地时需替换 UUID、BOOLEAN、REAL 的等价类型。
--
-- 重要：Phase 1 只建表，不创建真实 flow_configs 行。
-- system_flow.flow_id / flow_config_id 在 Phase 1 必须保持 NULL。

PRAGMA foreign_keys = ON;

BEGIN;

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
);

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
);

CREATE UNIQUE INDEX ux_scope_ref
  ON scope_ownership(scope_kind, COALESCE(scope_ref, ''));

CREATE UNIQUE INDEX ux_scope_default_lan
  ON scope_ownership(scope_kind) WHERE scope_kind = 'default_lan';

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
);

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
);

CREATE INDEX ix_app_wiring_state
  ON app_wiring(state);

CREATE INDEX ix_scope_state
  ON scope_ownership(state);

CREATE INDEX ix_system_flow_state
  ON system_flow(state);

CREATE INDEX ix_failover_scope_time
  ON failover_event(scope_id, occurred_at DESC);

CREATE INDEX ix_failover_type_time
  ON failover_event(event_type, occurred_at DESC);

COMMIT;

-- 回滚（手工执行，按依赖顺序）：
-- DROP INDEX ix_failover_type_time;
-- DROP INDEX ix_failover_scope_time;
-- DROP INDEX ix_system_flow_state;
-- DROP INDEX ix_scope_state;
-- DROP INDEX ix_app_wiring_state;
-- DROP TABLE failover_event;
-- DROP TABLE system_flow;
-- DROP INDEX ux_scope_default_lan;
-- DROP INDEX ux_scope_ref;
-- DROP TABLE scope_ownership;
-- DROP TABLE app_wiring;
