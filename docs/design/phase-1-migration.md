# Phase 1：数据模型与只读观测

- 状态：Implemented v1.1（2026-12-06，220 控制面验收）
- 目标：零行为变更，只建表、回填、开只读接口
- 关联文档：[app-wiring-contract.md](app-wiring-contract.md)、[lifecycle-safety.md](lifecycle-safety.md)
- 参考脚本：[phase-1-migration.sql](phase-1-migration.sql)

## 1. 目标

Phase 1 只做四件事：

1. 建四张核心表。
2. 回填 mihomo 现有接线。
3. 检测旧用户 Flow 指向应用 TUN 的情况。
4. 开只读 API，写接口统一 409。

旧流量路径完全不变。

## 2. 参考 DDL

对应 [phase-1-migration.sql](phase-1-migration.sql)。该文件是 SQL 级对照与测试脚本，不是已接入 `sea-orm-migration` 的迁移文件；正式落地时仍以 Rust migration 为准。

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
  flow_id             INTEGER UNIQUE, -- u32，物化后才分配；Phase 1 为 NULL
  flow_config_id      TEXT UNIQUE, -- flow_configs.id；Phase 1 为 NULL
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

CREATE INDEX ix_failover_scope_time
  ON failover_event(scope_id, occurred_at DESC);
CREATE INDEX ix_app_wiring_state
  ON app_wiring(state);
CREATE INDEX ix_scope_state
  ON scope_ownership(state);
CREATE INDEX ix_system_flow_state
  ON system_flow(state);
CREATE INDEX ix_failover_type_time
  ON failover_event(event_type, occurred_at DESC);
```

说明：

- 参考脚本已在 SQLite 上跑过建表、`CHECK`、部分唯一索引和外键删除限制，均按预期拒绝非法写入。
- `app_wiring.readonly` 固定 1。
- `app_wiring.subnet UNIQUE` 只防重复，不防包含；运行时必须做双向包含校验。
- `scope_ownership.maintenance` 为 Phase 2 预留。
- `scope_ownership.ipv6_policy` 默认 `direct`；v1 只允许 `direct`/`drop`，`proxy` 返回 422。
- `system_flow.target_egress` 允许为空，表示 direct/drop 保底。
- `failover_event` 不设更新入口。
- 版本不另建 `schema_version` 表：沿用仓库现有的 `sea-orm-migration`，版本号就是迁移文件名；Phase 1 的迁移名固定为 `m20261206_000000_app_wiring`。

### 2.1 与现有 schema 的对齐

现有 `flow_configs` 的关键字段是：

```sql
id UUID PRIMARY KEY,
flow_id INTEGER UNSIGNED NOT NULL,
flow_match_rules TEXT NOT NULL,
packet_handle_iface_name TEXT NOT NULL,
...
```

因此 `system_flow` 不能把 `flow_id` 写成 `TEXT`：

- `flow_id` 必须是 `INTEGER`，与 `flow_configs.flow_id` 同为 `u32`，否则 eBPF 侧拿不到同一个编号。
- Phase 1 只建 `system_flow_id` 影子记录，`flow_id` 和 `flow_config_id` 都留空；这样不会创建真实 `flow_configs` 行，旧路径完全不变。
- Phase 2 编译器分配 `flow_id`、创建 `flow_configs` 行，再把 `flow_id` / `flow_config_id` 回填。
- 用户 Flow 仍只写 `flow_configs`；`system_flow` 是托管层，不允许用户直接插入。
- `flow_id` 的分配必须与现有 Flow 创建走同一个分配器，不能独立自增，否则会撞号。

`scope_ownership` 的三个 egress 字段都指向 `app_wiring.wiring_id`，不指向 `app_id`；这样同一个应用重建接线后，旧 scope 不会误指新接线。

### 2.2 最小事务边界

Phase 1 回填必须在单个事务内完成：

1. 查 mihomo 运行态。
2. 插 `app_wiring`。
3. 若 active，插 `scope_ownership`、`system_flow`、`failover_event`。
4. 提交。

任何一步失败全部回滚，不留下“有接线、没 scope”的半套数据。二次启动按 `app_id` 唯一键判断已回填，直接跳过。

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
- `preferred_primary_egress=wiring_id('mihomo')`
- `active_egress=wiring_id('mihomo')`
- `state=normal`
- `failover_policy=on_unexpected_failure`
- `ipv6_policy=direct`

5. 对应建一条 `system_flow`：

- `system_flow_id=新 UUID`
- `flow_id=null`（Phase 1 不分配）
- `flow_config_id=null`（Phase 1 不创建 `flow_configs` 行）
- `target_egress=wiring_id('mihomo')`
- `fallback_action=direct`
- `state=pending`
- `match_summary` 为默认 LAN
- `match_hash` 先按影子规则计算
- `compiled_revision=0`

Phase 1 的 `system_flow` 只是影子记录，不创建真实 `flow_configs`，因此不会改变任何流量路径。Phase 2 编译器再分配 `flow_id`、创建 `flow_configs`，把状态从 `pending` 推到 `active`。

6. 写一条 `FailoverEvent`：

- `event_type=migration`
- `actor=migration`
- `from_egress=null`
- `to_egress=wiring_id('mihomo')`

如果 mihomo 未运行，不建 scope；等首次启动时再自动接管。

tailscale 按 `wiring_kind=none` 处理：只登记 `tailscale0` 作为影响面，不建 `AppWiring` 行（该表只收透明出口），不建 scope，不建 SystemFlow。`wiring_kind=none` 是能力清单里的分类，不是 `app_wiring` 的合法行。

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
| GET | `/api/v1/system-flows/{system_flow_id}` | 系统 Flow 详情 |
| GET | `/api/v1/failover-events?scope_id=` | 事件列表 |
| GET | `/api/v1/migration/legacy-flows` | 旧 Flow 诊断 |

写接口示例：

- `PUT /api/v1/system-flows/{system_flow_id}` → `409 E_SYSTEM_RESOURCE_READONLY`
- `PUT /api/v1/app-wirings/{app_id}` → `409 E_SYSTEM_RESOURCE_READONLY`
- `DELETE /api/v1/app-wirings/{app_id}` → `409 E_USE_APP_UNINSTALL`

### 5.1 Phase 1 只读边界

Phase 1 只启用 5 个错误码：

| 错误码 | HTTP | 触发 |
|---|---|---|
| `E_SYSTEM_RESOURCE_READONLY` | 409 | 任何写系统资源的请求 |
| `E_USE_APP_UNINSTALL` | 409 | 直接删除接线 |
| `E_APP_WIRING_NOT_FOUND` | 404 | `app_id` 无接线 |
| `E_SCOPE_NOT_FOUND` | 404 | `scope_id` 不存在 |
| `E_SYSTEM_FLOW_NOT_FOUND` | 404 | `system_flow_id` 不存在 |

其余错误码在 `app-wiring-contract.md` 6.4 先定义，Phase 2 才启用。Phase 1 不返回 `E_SCOPE_DECISION_REQUIRED`，因为还没有启动决策入口。

只读接口的 ID 类型要对齐现有 schema：

- `flow_id` 是 `u32`，JSON 用整数，不用字符串。
- `scope_id`、`wiring_id`、`flow_config_id` 是 UUID 字符串。
- `app_id` 是闭集枚举字符串。

返回要点：

- `readonly: true`
- 接线带 `app_id`、`iface_name`、`state`、`health`
- scope 带 `preferred_primary`、`standby`、`active`、`state`、`last_event`
- 系统 Flow 带 `system_flow_id`、`flow_id`（Phase 1 为 null）、`flow_config_id`（Phase 1 为 null）、`scope_id`、`target_egress`、`fallback_action`、`compiled_revision`、`state`
- 迁移清单带 `flow_id`、`target`、`reason`

## 6. 任务清单

1. 新增 `m20261206_000000_app_wiring` 迁移；复用 `sea-orm-migration` 记录版本，不另建 `schema_version` 表。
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
- mihomo 运行中：`AppWiring=active`，默认 scope `normal`，SystemFlow `pending`（影子记录，不发布）。
- mihomo 未运行：不建 scope，接线为 `reserved` 或 `detached`。
- 所有写接口返回 409。
- 旧流量路径完全不变。
- `flow_configs` 行数在迁移前后相等，Phase 1 不创建真实系统 Flow。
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

## 10. 验收矩阵

| # | 初始状态 | 操作 | 期望 |
|---|---|---|---|
| 1 | 全新库，mihomo 未安装 | 启动迁移 | `app_wiring` 空；不建 scope；不建 SystemFlow |
| 2 | mihomo 已安装未启动 | 启动迁移 | `app_wiring.state=reserved`；不建 scope；不建 SystemFlow |
| 3 | mihomo 运行、TUN 存在 | 启动迁移 | `app_wiring.state=active`；默认 scope `normal`；SystemFlow `pending` |
| 4 | mihomo 运行、TUN 不存在 | 启动迁移 | `app_wiring.state=degraded`；不建 scope；不建 SystemFlow |
| 5 | 已迁移过一次 | 再启动 | 行数不变；`app_wiring.app_id` 唯一键不重复插入 |
| 6 | 旧用户 Flow 指向 mihomo TUN | 启动迁移 | `/migration/legacy-flows` 列出；`flow_configs` 行数、`enable` 值不变 |
| 7 | 任意状态 | `PUT /system-flows/{id}` | `409 E_SYSTEM_RESOURCE_READONLY` |
| 8 | 任意状态 | `DELETE /app-wirings/{app_id}` | `409 E_USE_APP_UNINSTALL` |
| 9 | 迁移后 | `SELECT COUNT(*) FROM flow_configs` | 与迁移前相等 |
| 10 | 迁移后 | `SELECT flow_id, flow_config_id FROM system_flow` | 两列均为 `NULL` |
| 11 | 迁移失败 | 回滚 | 新表删除；旧服务按原逻辑启动；`flow_configs` 未被改 |
| 12 | 迁移后 | 旧 LAN 客户端访问 | 解析、TCP、UDP 路径与迁移前一致 |

SQL 断言：

```sql
-- 只允许一条 mihomo 接线；未安装时允许 0 条
SELECT COUNT(*) <= 1 FROM app_wiring WHERE app_id = 'mihomo';

-- 默认 LAN 最多一条
SELECT COUNT(*) <= 1 FROM scope_ownership WHERE scope_kind = 'default_lan';

-- 默认 LAN 的 active 必须指向 active 接线
SELECT COUNT(*) = 0
FROM scope_ownership s
WHERE s.scope_kind = 'default_lan'
  AND s.active_egress IS NOT NULL
  AND NOT EXISTS (
    SELECT 1 FROM app_wiring w
    WHERE w.wiring_id = s.active_egress AND w.state = 'active'
  );

-- Phase 1 的系统 Flow 必须是影子记录
SELECT COUNT(*) = 0
FROM system_flow
WHERE flow_id IS NOT NULL OR flow_config_id IS NOT NULL;

-- 旧 Flow 不得被迁移删除
SELECT COUNT(*) FROM flow_configs;
```

前 6 条是迁移行为，7-10 是只读边界，11-12 是回滚与旧路径。任何一条失败都不允许进入 Phase 2。

## 11. Phase 2 入口条件

只有以下条件全部满足，才允许开始写真实 `flow_configs`：

- 第 10 节 12 条全过。
- `flow_id` 分配器与现有 Flow 创建共用，且有并发测试。
- `system_flow` 的 `pending → active` 发布路径有失败回滚。
- 默认 LAN 的 `fallback_action` 已固定为 `direct`；需要防泄漏的 scope 必须显式改 `drop`。
- 旧用户 Flow 的 `legacy_invalid` 清单有人工确认入口。

## 12. 实施记录（2026-12-06）

Phase 1 已在 220 落地，保持零行为变更：没有创建真实 `flow_configs`，没有改旧流量路径，`update_scope_actions` 仍无写入。

### 12.1 迁移与回填

- 迁移版本：`m20261206_020000_app_wiring`，排在 `m20261206_010000_update_jobs` 之后。
- 220 落库后 `seaql_migrations` 最新两行是 `020000`、`010000`。
- 启动回填生成 1 条 `app_wiring`：
  - `app_id=mihomo`
  - `state=active`
  - `iface_name=landscape-tun`
  - `subnet=198.18.0.1/30`
  - `link_id=6d3f0e2a-9b41-4c07-8a55-1f2d6c0b7e91`
  - `mixed_port=7891`、`controller_port=9095`、`dns_port=1053`
  - `last_ifindex=4`
- 生成 1 条默认 LAN `scope_ownership`：`scope_kind=default_lan`、`state=normal`、`preferred/active` 都指向当前接线。
- 生成 1 条 `system_flow`：`state=pending`、`fallback_action=direct`、`flow_id=NULL`、`flow_config_id=NULL`。
- 生成 1 条 `failover_event`：`actor=migration`、`result=success`、`detail_json.phase=phase_1_backfill`。
- 回填幂等：面板重启不会重复插入；再次启动仍保持四表各 1 条。

### 12.2 只读 API（220 实测）

- `GET /api/v1/app-wirings` → 200，返回 1 条 active 接线。
- `GET /api/v1/app-wirings/mihomo` → 200，附带 `participating_scopes`。
- `GET /api/v1/app-wirings/nope` → 404 `E_APP_WIRING_NOT_FOUND`。
- `GET /api/v1/scopes`、`GET /api/v1/scopes/{id}` → 200。
- `GET /api/v1/system-flows`、`GET /api/v1/system-flows/{id}` → 200。
- `GET /api/v1/failover-events` → 200，返回 migration 事件。
- `GET /api/v1/migration/legacy-flows` → 200，返回空数组；当前 `flow_configs=0`，没有可诊断的旧 Flow。
- `PUT /api/v1/app-wirings/mihomo` → 409 `E_SYSTEM_RESOURCE_READONLY`。
- `DELETE /api/v1/system-flows/{id}` → 409 `E_SYSTEM_RESOURCE_READONLY`。

### 12.3 部署事故与修正

首次部署的 `2691599d` 在启动时 panic：

```text
thread 'main' panicked at landscape-webserver/src/apps/wiring.rs:832:17:
Overlapping method route. Cannot add two method routes that both handle GET
```

根因不是迁移版本，而是 `utoipa-axum` 的 `routes!` 行为：同一个 `routes!` 分组内的所有 handler 会被注册到组内**每一个 path**。原代码把列表和详情放在同一组，导致 `/app-wirings` 和 `/app-wirings/{app_id}` 都挂上两个 GET，axum 启动即 panic。`scopes` 与 `system-flows` 同样受影响。

修正：

- 按 path 拆分 `routes!`：列表单独一组，详情 + PUT + DELETE 一组。
- 新增 `router_builds_without_overlapping_methods` 与全量 OpenAPI 组装测试，防止再次出现重复 method route。
- 修复提交：`ffeb0f0f`；防回归测试提交：`46d25237`。
- 本机验证：`cargo test -p landscape-webserver` 为 `59 passed、1 ignored`。
- 220 部署二进制：`54,799,904 B`，SHA256 `87a008326b62ea6bd8ff7b84c95944f109d0f21fb636b81dfb59ef59f47fbee0`。

事故恢复中还确认了一条部署约束：新二进制在 panic 前已经把 `020000` 写进数据库，旧备份二进制因缺少该迁移文件无法启动，表现为 `activating` 重启循环。回退必须同时恢复部署前数据库备份，不能只换二进制。220 已用 `landscape_db.sqlite.bak-phase1-20261206-173159` 回到 `010000`，再用修复版重新应用 `020000`。

### 12.4 未覆盖项

- `update_scope_actions` 仍为 0；真实 scope 切换与 SystemFlow 发布属于 Phase 2，Phase 1 不伪造。
- 没有在 220 主动停止 mihomo 测试 `detached/manual_hold`，避免切断管理面；生命周期钩子只做了代码接入与单测，实机停止/启动矩阵留到 Phase 2。
- 旧 Flow 诊断只验证了空数组；要验证 `legacy_invalid=true`，需要先造一条引用 `landscape-tun` 或 link UUID 的旧 `flow_configs`，再确认 API 能列出且不改其 `enable`。
- 数据面只验证了 `ens18`、`landscape-tun`、`br-lan` 与旧面板可用，没有做 LAN 客户端流量注入；Phase 1 不以数据面变更作为验收项。

Phase 2 的 SystemFlow 发布、应用 TUN 默认 LAN、preview 与 220 验收已单独记录在 [phase-2-system-flow.md](phase-2-system-flow.md)。

