# 应用接线契约（App Wiring Contract）

- 状态：Draft v1.0
- 适用范围：Landscape 内置应用与系统流量之间的接线
- 关联文档：[scope-failover.md](scope-failover.md)、[lifecycle-safety.md](lifecycle-safety.md)、[app-capability-manifest.md](app-capability-manifest.md)

## 1. 目标

应用安装后，Landscape 自动创建并锁定接线资源；首次启动时才物化 TUN 接口：

- TUN 接口资源；
- link id 与子网；
- mixed、controller、DNS 端口；
- 系统 Flow；
- 健康检查；
- 配置分区。

用户只操作应用本身，不编辑接线。

## 2. 闭集应用模型

`app_id` 是编译期枚举，只允许产品已实现的应用。当前闭集为 `mihomo`、`sing-box`、`tailscale`；未知 `app_id` 返回 422，不进入安装流程。`capabilitiesOf()` 不允许对未知 kind 回退到 mihomo。

每个应用必须有：

- `AppCapability` 静态能力；
- `AppWiring` 运行时接线；
- 健康检查；
- 配置分区；
- 迁移规则。

不允许用户新增应用、修改应用 ID、伪造能力。

## 3. 核心对象

| 对象 | 职责 |
|---|---|
| `app_wiring` | 一个应用的一套接线资源 |
| `scope_ownership` | 一个接管范围的主、备、当前出口 |
| `system_flow` | 一个 scope 的系统 Flow 元数据 |
| `failover_event` | 只追加的生命周期与故障审计 |

关系：

```text
app_wiring 1 ── N scope_ownership（作为主、备或当前）
scope_ownership 1 ── 1 system_flow
scope_ownership 1 ── N failover_event
```

`egress` 当前等同于 `app_wiring` 的透明出口，不单独建表。

## 4. 字段 schema

### 4.1 app_wiring

| 字段 | 类型 | 约束 |
|---|---|---|
| `wiring_id` | UUID | 主键 |
| `app_id` | enum | 闭集应用 ID，唯一 |
| `wiring_kind` | enum | `transparent_egress`、`dns_only`、`none` |
| `iface_name` | string | 唯一；安装时确定，不可改 |
| `subnet` | CIDR | 唯一；不可改；不得与 LAN/WAN/用户 TUN/其他应用 TUN 重叠 |
| `link_id` | UUID | 唯一；不可改 |
| `mtu` | int | 默认 1500 |
| `mixed_port` | int | 唯一；不可改 |
| `controller_port` | int | 唯一；不可改 |
| `dns_port` | int | 唯一；不可改 |
| `dns_upstream` | string | 默认 `127.0.0.1:53`；仅供应用内部，不作为 LAN DNS |
| `state` | enum | 见 5.1 |
| `health_json` | JSON | 进程、端口、控制器、TUN、DNS、`proxy_ready`、`api_ready`、探测结果 |
| `last_ifindex` | int | 运行时缓存，仅诊断 |
| `managed_config_hash` | string | 系统区配置 hash |
| `last_error` | string | 最近失败原因 |
| `materialized_at` | timestamp | 首次接口创建时间 |
| `last_health_at` | timestamp | 最近健康检查 |
| `created_at` | timestamp | 创建时间 |
| `updated_at` | timestamp | 更新时间 |
| `readonly` | bool | 固定 true |

约束：

- 一个应用只能有一套 `transparent_egress` 接线。
- `iface_name`、`subnet`、`link_id`、三个端口全局唯一。
- `subnet` 必须与 LAN、WAN、用户 TUN、其他应用 TUN 做双向包含校验，冲突拒绝物化。
- 应用 TUN 不声明 IPv6 默认路由；IPv6 是否直连/阻断由 scope 的 `ipv6_policy` 决定。
- 只有 `state=active` 才能作为 scope 的主或备。
- `detached` 保留资源但不承载流量。
- `deleted` 只保留审计，不参与查询。

### 4.2 scope_ownership

| 字段 | 类型 | 约束 |
|---|---|---|
| `scope_id` | UUID | 主键 |
| `scope_kind` | enum | `default_lan`、`group`、`device` |
| `scope_ref` | string/null | group_id 或 device_id；default_lan 为 null |
| `preferred_primary_egress` | UUID/null | 主应用接线 |
| `standby_egress` | UUID/null | 备应用接线 |
| `active_egress` | UUID/null | 当前承载流量 |
| `failover_policy` | enum | `manual`、`on_unexpected_failure` |
| `ipv6_policy` | enum | `direct`、`drop`、`proxy`；v1 默认 `direct`，`proxy` 未支持 |
| `state` | enum | 见 5.2 |
| `maintenance` | bool | 计划维护期间抑制自动 failover |
| `last_switch_at` | timestamp | 最近切换 |
| `switch_count_1h` | int | 防抖计数 |
| `health_epoch` | int | 防止过期健康事件 |
| `last_reason` | string | 最近状态变化原因 |
| `version` | int | 乐观锁 |
| `created_at` | timestamp | 创建时间 |
| `updated_at` | timestamp | 更新时间 |

约束：

- `default_lan` 只能有一行。
- `(scope_kind, scope_ref)` 唯一。
- `preferred_primary_egress != standby_egress`。
- `active_egress` 只能是 primary、standby 或 null。
- 一个设备只能落在一个 scope；group 之间成员不重叠；device 优先于 group。
- `standby_egress` 必须健康且 `proxy_ready=true`。
- `manual_hold` 时 `active_egress=null`，主备角色可以保留。
- `both_down` 时 `active_egress=null`，按 `fallback_action` 保底。
- `ipv6_policy=proxy` 要求主备应用都 `ipv6_support=true`；v1 全为 false，因此只能 `direct`/`drop`。

### 4.3 system_flow

| 字段 | 类型 | 约束 |
|---|---|---|
| `flow_id` | UUID | 主键，系统命名空间 |
| `scope_id` | UUID | 唯一，外键到 scope |
| `target_egress` | UUID/null | 等于 scope 的 `active_egress` |
| `fallback_action` | enum | `direct`、`drop` |
| `match_summary_json` | JSON | 给 UI 看的范围摘要 |
| `match_hash` | string | 编译后匹配规则 hash |
| `compiled_revision` | int | 每次编译递增 |
| `state` | enum | 见 5.3 |
| `readonly` | bool | 固定 true |
| `last_compiled_at` | timestamp | 最近编译 |
| `last_error` | string | 编译或发布失败原因 |
| `created_at` | timestamp | 创建时间 |
| `updated_at` | timestamp | 更新时间 |

约束：

- 一个 scope 只有一条系统 Flow。
- `target_egress` 必须等于 `scope.active_egress`。
- `target_egress` 为空时按 `fallback_action` 直连或丢包。
- IPv6 不写入 `target_egress`；按 scope 的 `ipv6_policy` 编译 direct/drop。
- 用户 API 对系统 Flow 的 PUT/DELETE 一律 409。
- failover 只更新 target，匹配规则和 `match_hash` 不变。

### 4.4 failover_event

| 字段 | 类型 | 说明 |
|---|---|---|
| `event_id` | UUID | 主键 |
| `scope_id` | UUID | 关联 scope |
| `event_type` | enum | 见 5.4 |
| `from_egress` | UUID/null | 切换前 |
| `to_egress` | UUID/null | 切换后 |
| `reason` | enum | 见 5.5 |
| `actor` | enum | `system`、`user`、`migration` |
| `result` | enum | `success`、`failed`、`partial` |
| `occurred_at` | timestamp | 事件时间 |
| `completed_at` | timestamp | 完成时间 |
| `duration_ms` | int | 切换耗时 |
| `detail_json` | JSON | 健康快照、错误、版本 |

`failover_event` 只追加，不提供更新和删除接口。

## 5. 枚举

### 5.1 AppWiringState

- `reserved`：已安装，未物化。
- `materializing`：正在创建接口。
- `active`：接口可用，健康。
- `detached`：已停止，保留资源。
- `degraded`：进程或节点异常，接口可能还在。
- `deleting`：正在删除。
- `deleted`：已删除，仅审计。

### 5.2 ScopeState

- `normal`：主用正常。
- `standby_active`：备已接管。
- `manual_hold`：用户主动暂停或等待选择。
- `both_down`：无可用出口。
- `flapping`：切换过于频繁，已锁定。

### 5.3 SystemFlowState

- `pending`：等待编译。
- `active`：已发布。
- `disabled`：无 target，按 fallback。
- `error`：编译或发布失败。

### 5.4 FailoverEventType

- `failover`
- `failback`
- `manual_switch`
- `manual_takeover`
- `manual_stop`
- `standby_lost`
- `both_down`
- `flapping_lock`
- `recovery`
- `maintenance`
- `maintenance_end`
- `scope_reassign`
- `migration`

### 5.5 FailoverReason

- `process_exit`
- `tun_missing`
- `iface_lost`
- `port_closed`
- `controller_unreachable`
- `proxy_not_ready`
- `probe_fail`
- `manual_stop`
- `app_stop`
- `app_disable`
- `app_enable_restart`
- `manual_switch`
- `both_down`
- `flapping`
- `maintenance`
- `membership_change`
- `kernel_upgrade`
- `kernel_rollback`

## 6. API 契约

### 6.1 接线

| 方法 | 路径 | 说明 |
|---|---|---|
| GET | `/api/v1/app-wirings` | 列表，支持 app、state 过滤 |
| GET | `/api/v1/app-wirings/{app_id}` | 单应用接线、健康、参与 scope |
| GET | `/api/v1/apps/{app_id}/lifecycle-impact` | 停止/禁用/卸载影响面预览 |
| POST | `/api/v1/apps/{app_id}/install` | 建 reserved 接线，幂等 |
| POST | `/api/v1/apps/{app_id}/start` | 物化并启动 |
| POST | `/api/v1/apps/{app_id}/stop` | 先 quiesce，再停止 |
| POST | `/api/v1/apps/{app_id}/disable` | quiesce、停进程、取消开机自启 |
| POST | `/api/v1/apps/{app_id}/enable` | 保存配置并登记；运行中时走维护重启 |
| POST | `/api/v1/apps/{app_id}/reenable` | 只装回系统，不启动 |
| GET | `/api/v1/apps/{app_id}/update-impact` | 升级影响面 |
| POST | `/api/v1/apps/{app_id}/uninstall` | 处理接管关系后卸载 |

写接口支持 `Idempotency-Key`。

### 6.2 Scope

| 方法 | 路径 | 说明 |
|---|---|---|
| GET | `/api/v1/scopes` | 列表，支持 kind、state、app 过滤 |
| GET | `/api/v1/scopes/{scope_id}` | 主备、当前、健康、最近事件 |
| PUT | `/api/v1/scopes/{scope_id}` | 设置主备和策略，带 version |
| POST | `/api/v1/scopes/{scope_id}/switch` | 手动切换 |
| POST | `/api/v1/scopes/{scope_id}/failback` | 切回 preferred primary |
| POST | `/api/v1/scopes/{scope_id}/takeover` | manual_hold 下由备用接管 |
| POST | `/api/v1/scopes/{scope_id}/reset-flapping` | 清除 flapping |
| POST | `/api/v1/scopes/re-resolve` | 组成员变化后重解析有效 scope |

### 6.3 系统 Flow 与事件

| 方法 | 路径 | 说明 |
|---|---|---|
| GET | `/api/v1/system-flows` | 只读列表 |
| GET | `/api/v1/system-flows/{flow_id}` | 只读详情 |
| PUT | `/api/v1/system-flows/{flow_id}` | 409，只读 |
| DELETE | `/api/v1/system-flows/{flow_id}` | 409，只读 |
| GET | `/api/v1/failover-events?scope_id=` | 只读审计 |
| GET | `/api/v1/migration/legacy-flows` | Phase 1 迁移诊断 |

### 6.4 错误码

| 错误码 | HTTP | 场景 |
|---|---|---|
| `E_SYSTEM_RESOURCE_READONLY` | 409 | 改系统 Flow/接线 |
| `E_USE_APP_UNINSTALL` | 409 | 直接删接线 |
| `E_DEFAULT_OWNER_CONFLICT` | 409 | 默认 LAN 已有主 |
| `E_SCOPE_OVERLAP` | 409 | 组/设备范围重叠 |
| `E_STANDBY_NOT_READY` | 409 | 备位不健康 |
| `E_FAILOVER_COOLDOWN` | 409 | 冷却中 |
| `E_FLAPPING_LOCKED` | 409 | 防抖锁定 |
| `E_UNINSTALL_NEEDS_DECISION` | 409 | 卸载未指定接管方或 fallback |
| `E_REASSIGN_TARGET_NOT_READY` | 409 | 接管方不健康 |
| `E_APP_EGRESS_IN_USER_FLOW` | 422 | 用户 Flow 指向应用 TUN |
| `E_SUBNET_OVERLAP` | 422 | 应用 TUN 与 LAN/WAN/用户 TUN/其他应用 TUN 重叠 |
| `E_IPV6_PROXY_UNSUPPORTED` | 422 | v1 请求 `ipv6_policy=proxy` |
| `E_APP_MAINTENANCE` | 409 | 应用升级/维护中，拒绝生命周期操作 |
| `E_APP_NO_PROFILE` | 400 | reenable 时没有配置 |
| `E_UPDATE_NEEDS_CONFIRM` | 409 | 升级影响面需要显式确认 |
| `E_NO_CHAIN` | 422 | 应用串联 |
| `E_UNKNOWN_APP` | 422 | 闭集外应用 |

## 7. 适配器契约

每个应用实现同一组能力：

| 方法 | 语义 |
|---|---|
| `capability()` | 返回静态能力清单 |
| `reserve()` | 生成资源预留，不产生副作用 |
| `materialize()` | 幂等创建 TUN/端口 |
| `health()` | 只读返回健康快照 |
| `probe()` | 主动探测节点延迟；只在有 standby 的 scope 调用 |
| `quiesce()` | 撤走流量，返回每个 scope 的结果；不直接停进程 |
| `stop()` | 停进程；由生命周期编排在 quiesce 成功后调用 |
| `start()` | 启动并等待端口/健康 |
| `teardown()` | 删除应用资源，不碰用户配置 |
| `managed_patch()` | 只返回系统区配置 |
| `validate_user_config()` | 拒绝用户覆盖系统区 |

`health()` 返回统一的 `HealthSnapshot`：

| 字段 | 类型 | 说明 |
|---|---|---|
| `process_alive` | bool | 进程存在 |
| `mixed_port_ok` | bool | mixed 端口可连 |
| `controller_ok` | bool | controller 可访问 |
| `tun_present` | bool | TUN 存在 |
| `ifindex` | int/null | 当前 ifindex |
| `dns_port_ok` | bool | 应用 DNS 端口可用 |
| `proxy_ready` | bool | 至少有一个可用出口节点 |
| `api_ready` | bool | 控制器 API 可用 |
| `active_connections` | int | 当前连接数，可为空 |
| `latency_ms` | int/null | 最近一次探测延迟 |
| `checked_at` | timestamp | 采样时间 |
| `last_error` | string/null | 最近一次失败原因 |

`proxy_ready` 和 `api_ready` 必须分开：控制器能连不等于有节点可用，有节点也不等于控制器能读。

规则：

- `health()` 不能修改状态。
- `quiesce()` 必须先于 `stop()`；`quiesce()` 本身不停进程。
- `stop()` 只能在 quiesce 成功后调用。
- `teardown()` 不能删除节点、订阅、规则。
- 任何 adapter 不能把另一个应用的 TUN 当作上游。

## 8. UI 只读规则

| 对象 | 展示 | 不可做 |
|---|---|---|
| 应用 TUN | 应用徽标、锁、“应用托管”、“自动接入” | 编辑、删除、拖动 |
| 接口列表 | iface、所属应用、状态 | 改地址、MTU、删接口 |
| 拓扑图 | 主用实线、备用虚线、未接入灰色 | 拖线、改连接 |
| 系统 Flow | “系统托管”卡片，显示 scope 和 target | 改 target、删 Flow |
| 应用详情 | 接线只读区，可跳 scope | 改端口、子网 |

生命周期入口：

| 入口 | 位置 | 行为 |
|---|---|---|
| 启动 | 应用详情顶部 | 物化并启动；已有 owner 时弹三选项 |
| 停止 | 应用详情顶部 | 先 quiesce，再停；进入 `manual_hold` |
| 禁用 | 应用详情更多菜单 | 先 quiesce，再停并取消开机自启 |
| 重新启用 | 已禁用状态 | 只装回系统，不启动 |
| 恢复接管 | `manual_hold` 状态 | 显式 takeover，不随 start 自动发生 |
| 卸载 | 应用详情更多菜单 | 先处理 scope，再删除 |

约束：

- “禁用”和“卸载”都必须展示影响面预览，不能只弹“确定吗”。
- “重新启用”成功后按钮变“启动”，不能直接变成“运行中”。
- “恢复接管”只在有健康接线时可用。
- 升级中禁用/卸载/切换一律 409。

状态文案：

- `normal`：主用 · mihomo
- `standby_active`：已接管 · sing-box（主用异常）
- `manual_hold`：已暂停 · 等待选择
- `both_down`：无可用出口 · 直连/断网
- `flapping`：切换频繁 · 已锁定
- 备用应用：备用 · 待命
- 未分配应用：未接入范围

## 9. 验收

- 未知应用返回 422。
- 应用接线创建后不可编辑、不可删除。
- 系统 Flow 只读。
- 用户 Flow 不能指向应用 egress。
- 应用 TUN 在接口、拓扑、Flow 页可见。
- 状态标签与 scope 状态一致。
- `manual_hold` 不自动恢复。
- `standby` 不健康时不能设为主备。
- 所有事件可追溯。
