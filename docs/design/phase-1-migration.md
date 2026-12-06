# Phase 1：数据模型与只读观测

- 状态：Draft v1.0
- 目标：零行为变更，只建表、回填、开只读接口
- 关联文档：[app-wiring-contract.md](app-wiring-contract.md)、[lifecycle-safety.md](lifecycle-safety.md)

## 1. 目标

Phase 1 只做四件事：

1. 建四张核心表。
2. 回填 mihomo 现有接线。
3. 检测旧用户 Flow 指向应用 TUN 的情况。
4. 开只读 API，写接口统一 409。

旧流量路径完全不变。

## 2. 示意 DDL

只示意，不在本文执行。

```sql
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
  readonly             INTEGER NOT NULL DEFAULT 1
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
  updated_at               INTEGER NOT NULL
);

CREATE UNIQUE INDEX ux_scope_ref
  ON scope_ownership(scope_kind, COALESCE(scope_ref, ''));
CREATE UNIQUE INDEX ux_scope_default_lan
  ON scope_ownership(scope_kind) WHERE scope_kind = 'default_lan';

CREATE TABLE system_flow (
  flow_id             TEXT PRIMARY KEY,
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
  updated_at          INTEGER NOT NULL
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
  detail_json    TEXT NOT NULL DEFAULT '{}'
);

CREATE INDEX ix_failover_scope_time
  ON failover_event(scope_id, occurred_at DESC);
```

说明：

- `app_wiring.readonly` 固定 1。
- `app_wiring.subnet UNIQUE` 只防重复，不防包含；运行时必须做双向包含校验。
- `scope_ownership.maintenance` 为 Phase 2 预留。
- `scope_ownership.ipv6_policy` 默认 `direct`；v1 只允许 `direct`/`drop`，`proxy` 返回 422。
- `system_flow.target_egress` 允许为空，表示 direct/drop 保底。
- `failover_event` 不设更新入口。
- 增加 `schema_version`，Phase 1 写 1。

## 3. mihomo 回填

按现有运行态决定，不猜：

1. 读取 mihomo 是否安装、进程是否在跑、TUN 是否存在。
2. 插入 `app_wiring`：

| 字段 | 值 |
|---|---|
| `app_id` | `mihomo` |
| `wiring_kind` | `transparent_egress` |
| `iface_name` | `landscape-tun` |
| `subnet` | `198.18.0.1/30` |
| `link_id` | 现有固定值 |
| `mixed_port` | 7891 |
| `controller_port` | 9095 |
| `dns_port` | 1053 |
| `dns_upstream` | `127.0.0.1:53` |

3. 状态映射：

| 运行态 | AppWiringState |
|---|---|
| 进程在跑、TUN 存在 | `active` |
| 已安装但未启动 | `reserved` |
| 进程停了但资源还在 | `detached` |
| 进程在跑但 `proxy_ready=false` | `degraded` |

4. 只有 mihomo 为 `active` 时，才建默认 LAN scope：

- `scope_kind=default_lan`
- `preferred_primary_egress=mihomo`
- `active_egress=mihomo`
- `state=normal`
- `failover_policy=on_unexpected_failure`
- `ipv6_policy=direct`

5. 对应建一条 `system_flow`：

- `target_egress=mihomo`
- `fallback_action=direct`
- `state=active`
- `match_summary` 为默认 LAN
- `compiled_revision=1`

6. 写一条 `FailoverEvent`：

- `event_type=migration`
- `actor=migration`
- `from_egress=null`
- `to_egress=mihomo`

如果 mihomo 未运行，不建 scope；等首次启动时再自动接管。

tailscale 按 `wiring_kind=none` 处理：只登记 `tailscale0` 作为影响面，不建 `AppWiring` 的透明出口，不建 scope，不建 SystemFlow。

## 4. 旧用户 Flow 检测

Phase 1 只检测、不删除、不改变流量：

- 扫描用户 Flow 的 target。
- 如果 target 指向 mihomo 的 `link_id` 或应用 TUN：
  - 标记 `legacy_invalid`；
  - 记录原因 `app_egress_not_user_editable`；
  - 保留原配置。
- 在 `/api/v1/migration/legacy-flows` 返回清单。
- Phase 2 才真正禁止新建和保存。

不要静默删用户 Flow，也不要在 Phase 1 改它的启用状态。

## 5. 只读 API

Phase 1 只开读，写接口统一 409。

| 方法 | 路径 | 说明 |
|---|---|---|
| GET | `/api/v1/app-wirings` | 列表 |
| GET | `/api/v1/app-wirings/{app_id}` | 单应用接线 |
| GET | `/api/v1/scopes` | scope 列表 |
| GET | `/api/v1/scopes/{scope_id}` | scope 详情 |
| GET | `/api/v1/system-flows` | 系统 Flow 列表 |
| GET | `/api/v1/system-flows/{flow_id}` | 系统 Flow 详情 |
| GET | `/api/v1/failover-events?scope_id=` | 事件列表 |
| GET | `/api/v1/migration/legacy-flows` | 旧 Flow 诊断 |

写接口示例：

- `PUT /api/v1/system-flows/{id}` → `409 E_SYSTEM_RESOURCE_READONLY`
- `PUT /api/v1/app-wirings/{id}` → `409 E_SYSTEM_RESOURCE_READONLY`
- `DELETE /api/v1/app-wirings/{id}` → `409 E_USE_APP_UNINSTALL`

返回要点：

- `readonly: true`
- 接线带 `app_id`、`iface_name`、`state`、`health`
- scope 带 `preferred_primary`、`standby`、`active`、`state`、`last_event`
- 系统 Flow 带 `scope_id`、`target_egress`、`fallback_action`、`compiled_revision`
- 迁移清单带 `flow_id`、`target`、`reason`

## 6. 任务清单

1. 增加 `schema_version` 和迁移执行器。
2. 建四张表及索引。
3. 实现 mihomo 回填。
4. 实现旧用户 Flow 检测清单。
5. 实现只读 API 和只读错误码。
6. 增加内部诊断页或 JSON 输出，先不做正式 UI。
7. 加 feature flag：`wiring_shadow=true`，`wiring_enforce=false`。
8. 写迁移回滚脚本。
9. 补测试。

## 7. 验收门禁

- 旧数据库启动后自动迁移，二次执行不重复插入。
- mihomo 运行中：`AppWiring=active`，默认 scope `normal`，SystemFlow `active`。
- mihomo 未运行：不建 scope，接线为 `reserved` 或 `detached`。
- 所有写接口返回 409。
- 旧流量路径完全不变。
- 旧用户 Flow 能被列出，但没有被删除或改启用状态。
- 迁移失败时回滚，服务仍可按旧逻辑启动。
- API P95 小于 100ms。

## 8. 回滚

- feature flag 关闭后，所有新接口只读、不参与流量。
- 迁移失败时回滚事务，保留旧表。
- 回滚脚本只删除新增表和索引，不碰旧配置。
- 回滚后服务必须能按旧逻辑启动。
- 不删除用户 Flow，不恢复已标记的迁移状态。

## 9. 完成标准

Phase 1 的完成标准是“能看清，但还不能改”。

- 能看到 mihomo 接线。
- 能看到默认 LAN scope。
- 能看到系统 Flow。
- 能看到旧 Flow 冲突。
- 不能通过 API 改任何系统资源。
- 旧流量完全不变。
