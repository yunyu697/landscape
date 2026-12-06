# 应用更新与维护接管设计

- 状态：Draft v1.0
- 关联文档：[lifecycle-safety.md](lifecycle-safety.md)、[scope-failover.md](scope-failover.md)

## 1. 目标

应用升级不能把“计划停服”误判成故障，也不能绕过 scope 直接把流量打断。

更新通道统一按 Portio 口径：

1. 检查最新版本。
2. 选择镜像并下载。
3. 校验包。
4. 安装并重启。
5. 出口闸门验证。
6. 失败回滚。

镜像只作为传输通道，版本和 sha256 以最新 release 为准；镜像返回的包与最新 release 不一致时直接丢弃，不能拿旧镜像冒充最新。

现有 `kernel.rs` 已具备多镜像测速、sha256、gzip、版本号、出口闸门和自动回滚。缺的是与 scope 的维护接管衔接。

## 2. 现状与风险

当前升级流程会：

- 停掉应用服务；
- 替换二进制；
- 重启服务；
- 测出口；
- 失败回滚。

如果应用正在承载 scope 流量，停服会触发健康检查，进而被当成真实故障：

- 可能触发 failover；
- 可能进入 flapping；
- 可能在升级期间产生一次不必要的切换事件；
- 如果没有 standby，可能直接黑洞。

因此升级前必须先进入维护态。

## 3. 维护接管

升级前：

1. 获取应用锁。
2. 调用 `maintenance_restart(app_id, kernel_upgrade, replace_and_restart)`。
3. 该命令负责维护标记、切备/fallback、重启、健康检查和恢复。

所有 scope 必须全部处理成功，才允许停服。任何一个 scope 的 SystemFlow 编译或发布失败，直接中止升级，应用保持运行。

维护期间：

- 健康检查仍采集，但不触发自动 failover。
- 不增加 `switch_count_1h`。
- 不进入 `flapping`。
- UI 显示“升级中，已切到备用/已直连/已断网保护”。

## 4. 升级完成

升级成功且健康检查通过后：

- `maintenance=false`。
- 如果维护期间切到了 standby：应用保持 standby，不自动 failback。
- 如果维护期间没有 standby、只是 fallback：按 `restore_active_on_success` 决定是否恢复 active。
- `restore_active_on_success` 是升级作业字段，默认 true；只在“没有 standby 接管”时生效。
- 如果用户明确选择“升级后保持备用”，则不恢复。

升级失败但回滚成功：

- 旧内核恢复并启动。
- 健康通过后按同一恢复规则处理。
- 写 `maintenance_end` 事件，`result=partial`。
- 不自动 failback 到刚升级过的应用。

回滚也失败：

- 应用标 `degraded`。
- 有 standby 则 standby 保持 active。
- 无 standby 则 scope `both_down`。
- UI 提示需要人工处理。

## 5. 影响面预览

升级前必须调用：

```http
GET /api/v1/apps/{app_id}/update-impact?channel=stable
```

返回：

- 当前版本、目标版本、包大小、镜像候选；
- 应用参与的 scope；
- 每个 scope 的 active、standby、fallback；
- 是否会切备；
- 是否需要用户确认；
- 预计断流时长。

如果任一 scope 没有 standby 且 `fallback_action=drop`，必须显式确认。

## 6. API

| 方法 | 路径 | 说明 |
|---|---|---|
| GET | `/api/v1/apps/{app_id}/kernel` | 检查最新版本 |
| GET | `/api/v1/apps/{app_id}/update-impact` | 升级影响面 |
| POST | `/api/v1/apps/{app_id}/kernel/upgrade` | 开始升级 |
| GET | `/api/v1/apps/{app_id}/kernel/upgrade` | 轮询作业 |
| POST | `/api/v1/apps/{app_id}/kernel/rollback` | 手动回滚 |
| POST | `/api/v1/apps/{app_id}/kernel/upgrade/reconcile` | 面板重启后核对中断作业 |
| POST | `/api/v1/apps/{app_id}/kernel/upload` | 离线包上传 |

升级请求：

```json
{
  "channel": "stable",
  "force": false,
  "confirm": true
}
```

### 6.1 UpdateJob 结构

| 字段 | 类型 | 说明 |
|---|---|---|
| `job_id` | UUID | 作业 ID |
| `app_id` | enum | 应用 |
| `channel` | enum | `stable`/`preview` |
| `from_version` | string/null | 当前版本 |
| `to_version` | string/null | 目标版本 |
| `stage` | enum | 见第 7 节 |
| `progress` | int | 0–100 |
| `mirror` | string/null | 实际使用的镜像 |
| `sha256` | string/null | 下载包 sha256 |
| `bytes` | int/null | 包大小 |
| `scope_actions_json` | JSON | 每个 scope 的维护动作；由 `update_scope_actions` 拼出 |
| `downtime_ms` | int/null | 实际断流 |
| `egress_before` | bool/null | 升级前出口 |
| `egress_after` | bool/null | 升级后出口 |
| `rolled_back` | bool | 是否自动回滚 |
| `restore_active_on_success` | bool | 无备位时是否恢复 active |
| `message` | string | 当前阶段说明 |
| `started_at` | timestamp | 开始时间 |
| `finished_at` | timestamp/null | 结束时间 |

`scope_actions_json` 每项：

```json
{
  "scope_id": "scope-default-lan",
  "action_kind": "switch_to_standby",
  "before_active": "wiring-mihomo",
  "before_active_app": "mihomo",
  "switched_to": "wiring-singbox",
  "switched_to_app": "sing-box",
  "fallback_action": null,
  "restore_active": false,
  "result": "success"
}
```

`restore_active` 在“切到 standby”时必须为 false；只有“无备位、按 fallback 过渡”时才允许 true。

`scope_actions_json` 是 API 读模型，不落 `update_jobs`；持久化拆到 `update_scope_actions`，避免 JSON 与行双写不一致。

### 6.2 作业落库

参考脚本：[phase-3.5-update-persistence.sql](phase-3.5-update-persistence.sql)；迁移名暂定 `m20261206_010000_update_jobs`，实际按落地日期调整。

`update_jobs`：

| 字段 | 类型 | 说明 |
|---|---|---|
| `job_id` | TEXT PK | 作业 ID |
| `app_id` | TEXT | 应用 |
| `channel` | TEXT | `stable`/`preview` |
| `from_version` | TEXT/null | 当前版本 |
| `to_version` | TEXT/null | 目标版本 |
| `stage` | TEXT | 见第 7 节 |
| `progress` | INTEGER | 0–100 |
| `mirror` | TEXT/null | 实际镜像 |
| `sha256` | TEXT/null | 包校验值 |
| `bytes` | INTEGER/null | 包大小 |
| `downtime_ms` | INTEGER/null | 实际断流 |
| `egress_before` / `egress_after` | INTEGER/null | 0/1，出口闸门前后 |
| `rolled_back` | INTEGER | 0/1 |
| `restore_active_on_success` | INTEGER | 0/1，默认 1 |
| `message` | TEXT | 当前阶段说明 |
| `started_at` / `finished_at` | INTEGER/null | 起止时间 |
| `created_at` / `updated_at` | INTEGER | 行时间 |

`update_scope_actions`：

| 字段 | 类型 | 说明 |
|---|---|---|
| `job_id` | TEXT | 作业 |
| `scope_id` | TEXT | scope |
| `action_kind` | TEXT | `switch_to_standby`/`fallback_direct`/`fallback_drop`/`noop` |
| `before_active` | TEXT/null | 切换前 active 的 wiring_id |
| `before_active_app` | TEXT/null | 切换前 active 的应用快照 |
| `switched_to` | TEXT/null | 切换后的 wiring_id；fallback 行为空 |
| `switched_to_app` | TEXT/null | 切换后的应用快照 |
| `fallback_action` | TEXT/null | `direct`/`drop` |
| `restore_active` | INTEGER | 0/1；切备行必须 0 |
| `result` | TEXT | `pending`/`success`/`failed`/`skipped` |
| `error` | TEXT/null | 失败原因 |
| `created_at` / `updated_at` | INTEGER | 行时间 |

约束：

- `(job_id, scope_id)` 唯一。
- `update_jobs` 不存 `scope_actions_json`；API 的 JSON 由 `update_scope_actions` 拼出。
- `scope_id`、`before_active`、`switched_to` 不建外键，保留应用卸载后的历史快照。
- `action_kind=switch_to_standby` 必须有 `switched_to`；fallback/noop 必须为空。
- `action_kind=fallback_direct/drop` 的 `fallback_action` 必须与动作一致。
- `restore_active=1` 只允许 fallback 行；切备行必须 0。
- 参考脚本已在 SQLite 验证：`reconciling` 阶段可写入，非法 stage/progress、切备行 `restore_active=1`、fallback 动作与 `fallback_action` 不一致、重复 `(job_id, scope_id)` 均被拒绝。

写入顺序：

1. 开始作业：插 `update_jobs(stage=checking)`。
2. 影响面预览后：按 scope 插 `update_scope_actions(result=pending)`，先确定 `action_kind`。
3. 进入 `quiescing`：先更新 job stage，再逐 scope 发布 SystemFlow、清缓存/conntrack，成功后把该行 `result` 改为 `success`。
4. 所有 scope 都 `success`，才允许停服、替换、重启。
5. 任一 scope 失败：该行 `failed`，其余 `pending` 改 `skipped`，job `failed`；不继续安装。
6. 不使用“读整段 JSON、改一个字段、整段写回”的方式更新进度。

### 6.3 面板重启后的作业恢复

- `done`/`failed` 是终态，重启后不再自动执行。
- `checking`/`downloading`/`verifying`/`backing_up` 中断：job 改 `failed`，`message=panel_restart_before_quiesce`；服务未停，可直接重新发起新作业。
- `quiescing`/`installing`/`restarting`/`gating`/`rolling_back` 中断：job 改 `reconciling`，不自动续跑下载或安装，不自动 failback。
- `reconciling` 必须核对：已安装版本、二进制 sha256、进程、TUN、端口、控制器、出口闸门。
- 核对通过：job `done`，按第 4 节恢复规则处理；核对失败：job `failed`，保留 scope `maintenance`，UI 提示“升级中断，待人工确认”。
- 新增 `POST /api/v1/apps/{app_id}/kernel/upgrade/reconcile`，只做核对，不隐式重装。

## 7. 作业阶段

| 阶段 | 说明 |
|---|---|
| `checking` | 查上游最新版本 |
| `downloading` | 多镜像测速并下载 |
| `verifying` | 大小、sha256、gzip、版本号 |
| `backing_up` | 备份旧内核 |
| `quiescing` | 维护接管，撤流量 |
| `installing` | 原子替换二进制 |
| `restarting` | 启动并等端口 |
| `gating` | 出口闸门 |
| `rolling_back` | 自动回滚 |
| `reconciling` | 面板重启或进程异常后核对实际状态 |
| `done` | 完成 |
| `failed` | 失败，需人工处理 |

约束：

- 下载和校验必须在停服前完成。
- 停服前必须完成维护接管。
- 出口闸门失败必须自动回滚。
- 作业状态写入 `update_jobs` / `update_scope_actions`；面板重启不得把 `reconciling` 当成 `done`。

## 8. 与生命周期互斥

- 升级中禁止 stop/uninstall/switch/failback。
- stop/uninstall 中禁止升级。
- 同一应用同一时刻只允许一个升级作业。
- 升级作业持有应用锁，scope 操作按 scope_id 排序加锁，避免死锁。
- 升级中用户点停止，返回 `409 E_APP_MAINTENANCE`。

## 9. UI

- 更新卡片显示：当前版本、最新版本、镜像、包大小、是否已校验。
- 升级前弹影响面：哪些 scope 会切备、哪些会直连/断网。
- 进度显示阶段和预计断流。
- 完成后显示：
  - “升级完成，保持主用”；
  - “升级完成，保持备用”；
  - “升级失败，已回滚”；
  - “回滚失败，需要处理”。

## 10. 测试矩阵

- 升级 active 且有健康 standby：维护切备，不产生 failover，完成后保持 standby。
- 升级 active、无 standby、fallback=direct：直连，成功后恢复 active。
- 升级 active、无 standby、fallback=drop：断网保护，必须确认，成功后恢复 active。
- 升级 standby：不影响 active。
- 升级未接入应用：不影响 scope。
- 维护接管中某个 scope 编译失败：升级中止，应用继续运行。
- 升级后出口闸门失败：自动回滚，旧版本恢复。
- 回滚失败：scope 进入 both_down，UI 提示人工处理。
- 升级中 stop/uninstall：返回 409。
- 面板重启：`quiescing` 后中断的作业进入 `reconciling`，不自动续跑；核对通过才 `done`。
- 升级完成后不自动 failback。

## 11. 完成标准

- 计划升级不触发 failover/flapping。
- 升级前流量一定先撤走。
- 有备切备，无备按 direct/drop。
- 升级成功不自动抢回 active。
- 失败能回滚，回滚失败有明确状态。
- 所有维护和升级动作有审计。
