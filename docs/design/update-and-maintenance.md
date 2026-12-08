# 应用更新与维护接管设计

- 状态：目标契约 v1.7（Phase 3.5 Step 1–8 主体已实现，`update_scope_actions` 已接；释放规则 2026-12-08 起切备成功自动回切原 active；窗口内应用重启不再改写 scope；出口页已提示“维护结束但仍在备位”；`fallback_drop` 豁免 v4 与 v6 客户端）
- 关联文档：[lifecycle-safety.md](lifecycle-safety.md)、[scope-failover.md](scope-failover.md)

> 本文是目标契约。实现进度见 [README.md](README.md) 的“当前状态”与 [phase-3.5-job-implementation.md](phase-3.5-job-implementation.md)。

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
- 如果维护期间切到了 standby：作业成功后**自动回切**到被升级的原 active（`switch_to_standby` 的释放目标就是 `before_active`，回切本身也过 `ready_egress`）；回切失败保持备位、事件 `maintenance_end` 记 `auto_failback=false` 与原因，不把这一行记 `failed`；同一分支把 scope 的 `last_reason` 写成 `maintenance_auto_failback_failed`（只写事件不写 `last_reason` 会让界面继续读到 `kernel_upgrade`，误判维护还没结束）。`Keep` 分支同理把 `last_reason` 写成 `maintenance_end`。
- 如果窗口里是 `switch_to_primary`（原 active 是备位、被提主后升级备位）：成功后保持在主位，不自动回切——那是用户在窗口里的选择。
- 如果维护期间没有 standby、只是 fallback：按 `restore_active_on_success` 决定是否恢复 active。
- `restore_active_on_success` 是升级作业字段，默认 true；只在“没有 standby 接管”时生效。
- 如果用户明确选择“升级后保持备用”，则不恢复。

升级失败但回滚成功：

- 旧内核恢复并启动。
- 健康通过后按同一恢复规则处理。
- 写 `maintenance_end` 事件，`result=partial`。
- 不自动 failback 到刚升级过的应用（失败回滚场景例外：作业失败一律把流量还给 `before_active` 并记 `reverted`）。

回滚也失败：

- 应用标 `degraded`。
- 有 standby 则 standby 保持 active。
- 无 standby 则 scope 按 `fallback_action=direct` 走直连，状态记 `manual_hold`（不是 `both_down`）：维护窗口里的直连是主动决策，`both_down` 只留给意外的双出口失效。
- UI 提示需要人工处理。

> 口径同步（2026-12-08）：`fallback_direct` 在维护接管里写 `state=manual_hold` + `active_egress=NULL` + `system_flow.state=disabled`，`last_reason=maintenance_direct`；`both_down` 的实现（撤 map、主优先恢复）见 [scope-failover.md](scope-failover.md) 5.2，两者共用清路由步骤但不共用状态。
>
> `fallback_drop`（2026-12-08 落地）：维护窗口没有健康候选时不再拒绝作业，改为布防 `lan_default_drop` 开关 map，动作行 `fallback_drop` / `fallback_action=drop` / `restore_active=1`，scope 记 `manual_hold` + `active_egress=NULL` + `last_reason=maintenance_drop`，流程 `disabled` + `last_error=maintenance_drop`，事件 `maintenance_fallback`（detail 带 `fallback_action=drop`）。布防先于 DB 写；布防失败立刻撤防并回滚 maintenance。释放时：作业成功→回切 `before_active` 成功后再撤防；回切失败→保持断网并记 `failed`。切备（`switch_to_standby`）成功后**自动回切**被升级的原 active，回切再走一次 `maintenance_switch`（先过 `ready_egress`）；回切失败保持备位、`maintenance_end` detail 记 `auto_failback=false` 与错误，动作行仍是 `success`。切主（`switch_to_primary`）成功后保持接管方向，`maintenance_end` detail 记 `kept`，要回到原 active 必须显式 `POST /scopes/{id}/failback`。布防同时把路由器自己的 LAN IPv4 地址写入豁免表 `lan_default_drop_allow_v4`，把 LAN IPv6 地址写入 `lan_default_drop_allow_v6`（单个数组元素里放 16 条地址的表，未用条目写全零：每包只查一次 map，随后是常量展开的逐条比对，避免按槽位逐个 lookup 的循环被 verifier 判成无界），窗口内 v4 与 v6 客户端都仍可访问面板 / DNS / SSH 撤销 `drop`。v6 表收录 `ipv6_lan_ifaces` 里 LAN 接口的全局地址，跳过 `WanReachable` 管理上行、未指定地址与 loopback；**link-local 不必进表**：tc 入口对 `fe80::/10` 目标先按 `is_broadcast_ip6` 返回 `TC_ACT_UNSPEC`，包不进断网开关，220 实测布防空表时到 `br-lan` link-local 的 ping 仍 0% 丢包且无 `DROP`/`ALLOW` 日志。WAN 侧地址一律不入表，外部 v6 在 drop 期间仍然被丢弃。命中豁免表后程序直接 `return TC_ACT_UNSPEC`（豁免表只装路由器自身地址，包到本机即止），不再往下走 LAN v6 路由查找——`rt6_lan_map` 为空时继续走照样把包扔掉。撤防时两张豁免表都清空，下一次布防按当时的地址重建。

> 窗口内应用重启（2026-12-08 修）：`installing` / `restarting` 阶段应用会被重启，`on_app_started` → wiring backfill → `ensure_default_scope` 原本会把 `active_egress=NULL` 当作“新部署还没迁移”补回主出口，窗口因此提前结束并让释放落到 `Keep`。现在 `wiring_reconcile_should_skip(state, maintenance)` 在 `maintenance=1` 或 `state ∈ {manual_hold, both_down}` 时直接跳过，reconcile 不动 scope；代价是 `manual_hold` 失败后 `maintenance` 已清、状态仍是 `manual_hold` 的 scope 只能显式 `failback` / `switch` 收口，不会被自动补回。

> 界面口径（2026-12-08，PR #16）：`standby_active` + `maintenance=false` + `last_reason=maintenance_auto_failback_failed` 时，出口页（`/network/egress`）在 scope 行插一块 warning 提示：标题“维护已结束，但自动回切失败”，正文给未回切目标（`preferred_primary_egress`）、当前承载出口（`active_egress`）、失败原因（该 scope 最近一条 `maintenance_auto_failback_failed` 事件的 `detail_json.error`）与手动切回路径 `POST /scopes/{id}/failback`。判据只看 scope 行，事件只补原因文案，杜绝“事件有、行没有”的错配。该页是只读页，提示里不放写按钮；`Keep` 分支（`last_reason=maintenance_end`）不出提示，因为那是用户在窗口里的选择。切换记录里 `reason=maintenance_auto_failback_failed` 的行按结局判 warning（其余沿用类型色），并补上 `maintenance_*` / `kernel_upgrade` 的中英文案，不再落到“其他事件 / 原始 key”。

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
| `job_kind` | enum | `upgrade`/`rollback`/`upload`；决定 `done` 的语义 |
| `app_id` | enum | 应用 |
| `channel` | enum/null | 仅 `upgrade` 使用：`stable`/`preview`；`rollback`/`upload` 为空 |
| `from_version` | string/null | 操作前版本 |
| `to_version` | string/null | 本次作业目标版本；`upgrade` 是新包，`rollback` 是备份版本，`upload` 是上传包版本 |
| `stage` | enum | 见第 7 节 |
| `interrupted_stage` | enum/null | 进入 `reconciling` 前的阶段；只用于重启核对，终态可保留审计 |
| `progress` | int | 0–100，仅显示 |
| `mirror` | string/null | 实际使用的下载镜像；`upload`/`rollback` 为空 |
| `sha256` | string/null | 目标包 sha256 |
| `bytes` | int/null | 包大小 |
| `scope_actions_json` | JSON | 每个 scope 的维护动作；由 `update_scope_actions` 拼出 |
| `downtime_ms` | int/null | 实际断流 |
| `egress_before` | bool/null | 升级前出口 |
| `egress_after` | bool/null | 升级后出口 |
| `rolled_back` | bool | 是否因升级失败自动回滚；手动 rollback 作业为 false |
| `restore_active_on_success` | bool | 无备位时是否恢复 active；仅 upgrade 有意义 |
| `skipped` | bool | 没有替换二进制：已是最新、或上传包与已装字节一致 |
| `message` | string | 当前阶段说明 |
| `error` | string/null | 失败原因；UI 展开明细用 |
| `started_at` | timestamp | 开始时间 |
| `finished_at` | timestamp/null | 结束时间 |

`running`、`ok`、`mirrors` 不落库：

- `running` = `stage` 不是 `done`/`failed`。
- `ok` = `stage=done`；`failed` 即使 `rolled_back=true` 也不是 `ok`。
- `mirrors` 是本次下载的候选测速结果，只存在内存；面板重启后不再展示，避免把过期候选当现状。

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

`result` 除 `pending/success/failed/skipped` 外，还允许 `reverted`：表示该 scope 已切换或 fallback，但升级中止补偿已把流量还给旧 `active`。`reverted` 不是成功，也不是普通失败。

`scope_actions_json` 是 API 读模型，不落 `update_jobs`；持久化拆到 `update_scope_actions`，避免 JSON 与行双写不一致。

### 6.2 作业落库

参考脚本：[phase-3.5-update-persistence.sql](phase-3.5-update-persistence.sql)；迁移名暂定 `m20261206_010000_update_jobs`，实际按落地日期调整。

`update_jobs`：

| 字段 | 类型 | 说明 |
|---|---|---|
| `job_id` | TEXT PK | 作业 ID |
| `job_kind` | TEXT | `upgrade`/`rollback`/`upload` |
| `app_id` | TEXT | 应用 |
| `channel` | TEXT/null | 仅 `upgrade`：`stable`/`preview` |
| `from_version` | TEXT/null | 操作前版本 |
| `to_version` | TEXT/null | 本次目标版本 |
| `stage` | TEXT | 见第 7 节 |
| `interrupted_stage` | TEXT/null | 进入 `reconciling` 前的阶段 |
| `progress` | INTEGER | 0–100 |
| `mirror` | TEXT/null | 实际镜像 |
| `sha256` | TEXT/null | 目标包校验值 |
| `bytes` | INTEGER/null | 包大小 |
| `downtime_ms` | INTEGER/null | 实际断流 |
| `egress_before` / `egress_after` | INTEGER/null | 0/1，出口闸门前后 |
| `rolled_back` | INTEGER | 0/1 |
| `restore_active_on_success` | INTEGER | 0/1，默认 1 |
| `skipped` | INTEGER | 0/1，默认 0，表示未替换二进制 |
| `message` | TEXT | 当前阶段说明 |
| `error` | TEXT/null | 失败原因 |
| `started_at` / `finished_at` | INTEGER/null | 起止时间 |
| `created_at` / `updated_at` | INTEGER | 行时间 |

`update_scope_actions`：

| 字段 | 类型 | 说明 |
|---|---|---|
| `job_id` | TEXT | 作业 |
| `scope_id` | TEXT | scope |
| `action_kind` | TEXT | `switch_to_primary`/`switch_to_standby`/`fallback_direct`/`fallback_drop`/`noop`（`switch_to_primary` 由 `m20261208_010000` 加入） |
| `before_active` | TEXT/null | 切换前 active 的 wiring_id |
| `before_active_app` | TEXT/null | 切换前 active 的应用快照 |
| `switched_to` | TEXT/null | 切换后的 wiring_id；fallback 行为空 |
| `switched_to_app` | TEXT/null | 切换后的应用快照 |
| `fallback_action` | TEXT/null | `direct`/`drop` |
| `restore_active` | INTEGER | 0/1；切备行必须 0 |
| `result` | TEXT | `pending`/`success`/`failed`/`skipped`/`reverted` |
| `error` | TEXT/null | 失败原因 |
| `created_at` / `updated_at` | INTEGER | 行时间 |

约束：

- `(job_id, scope_id)` 唯一。
- `stage=reconciling` 时 `interrupted_stage` 必须非空；它决定核对走“中止补偿”还是“版本判定”。
- `job_kind=upgrade` 时 `channel` 必须非空且是 `stable`/`preview`；`rollback`/`upload` 时 `channel` 必须为空。SQL 里要写 `channel IS NOT NULL AND channel IN (...)`，只写 `IN` 时 NULL 会让 CHECK 整体变 NULL 而放行。
- `update_jobs` 不存 `scope_actions_json`；API 的 JSON 由 `update_scope_actions` 拼出。
- `scope_id`、`before_active`、`switched_to` 不建外键，保留应用卸载后的历史快照。
- `action_kind IN ('switch_to_standby','switch_to_primary')` 必须有 `switched_to`；fallback/noop 必须为空。切到 preferred primary 记 `switch_to_primary`，切到其它备位记 `switch_to_standby`——两者在数据约束上等价，区分只为如实记录“升的是谁”。
- `action_kind=fallback_direct/drop` 的 `fallback_action` 必须与动作一致。
- `restore_active=1` 只允许 fallback 行；切备行（含 `switch_to_primary`）必须 0。
- `result=reverted` 只用于“已执行后被中止补偿恢复”的切备或 fallback 行；`noop` 不能 `reverted`。
- `result` 的合法迁移见 7.1；`failed`/`skipped`/`reverted` 是终态。
- 参考脚本已在 SQLite 验证：`reconciling` 阶段可写入，非法 stage/progress、切备行 `restore_active=1`、fallback 动作与 `fallback_action` 不一致、重复 `(job_id, scope_id)` 均被拒绝。

写入顺序：

1. 开始作业：插 `update_jobs(job_kind, stage=checking)`；`upgrade` 同时写 `channel`，`rollback`/`upload` 的 `channel` 为空。
2. 影响面预览后：按 scope 插 `update_scope_actions(result=pending)`，先确定 `action_kind`。
3. 进入 `quiescing`：先更新 job stage，再逐 scope 发布 SystemFlow、清缓存/conntrack，成功后把该行 `result` 改为 `success`。
4. 所有 scope 都 `success`，才允许停服、替换、重启。
5. 任一 scope 失败：该行 `failed`，其余 `pending` 改 `skipped`；已成功发布的行按 `lifecycle-safety.md` 3.1 补偿回旧 `active`，成功后改 `reverted`；job `failed`；不继续安装。
6. 不使用“读整段 JSON、改一个字段、整段写回”的方式更新进度。

Phase 3.5 Step 8 已按第 1 条落 `update_jobs`：三条入口首行 + 阶段/终态更新；进度仍只写 `kernel-job.json`，不逐秒写 DB。第 2～5 条的 `update_scope_actions` 行仍待接入：Phase 1 运行时已落地，但作业侧没有写入路径，当前不伪造。

Phase 1 已在 220 落地默认 LAN 的 `app_wiring`、`scope_ownership`、`system_flow`、`failover_event` 影子行，并开只读 API；但 `update_scope_actions` 仍为 0。Phase 1 只回答“当前默认 LAN 指向哪个 active 出口”，不执行 scope 切换，也不发布 SystemFlow。Phase 2 的真实 `quiescing` / scope 发布路径已经存在，但尚未接进作业；接入并验收前，`update_scope_actions` 仍为 0，不能把默认 LAN 的单条影子行当作 scope 动作已完成。

### 6.3 面板重启后的作业恢复

- `done`/`failed` 是终态，重启后不再自动执行。
- `checking`/`downloading`/`verifying`/`backing_up` 中断：job 改 `failed`，`message=panel_restart_before_quiesce`；服务未停，可直接重新发起新作业。
- `quiescing`/`installing`/`restarting`/`gating`/`rolling_back` 中断：job 改 `reconciling`，不自动续跑下载或安装，不自动 failback。
- `reconciling` 必须核对：已安装版本、二进制 sha256、进程、TUN、端口、控制器、出口闸门，以及 scope `active` / SystemFlow `target` / `scope_actions.result`。
- 最终判定不按“核对通过=done”一刀切，按 7.3：只有实际版本等于 `to_version` 且全部硬检查通过才 `done`；实际仍是 `from_version`、或从 `rolling_back` 中断的，都记 `failed`，是否已恢复旧版看 `rolled_back`。
- 新增 `POST /api/v1/apps/{app_id}/kernel/upgrade/reconcile`，只做核对，不隐式重装、不隐式回滚。

## 7. 作业阶段

| 阶段 | 说明 |
|---|---|
| `checking` | 查上游最新版本 |
| `downloading` | 多镜像测速并下载 |
| `verifying` | 大小、sha256、gzip、版本号 |
| `backing_up` | 复制/硬链接旧内核到备份；旧文件留在原位，不停服 |
| `quiescing` | 维护接管，撤流量 |
| `installing` | 停服后原子 rename 新包覆盖目标路径；旧文件已在备份 |
| `restarting` | 启动并等端口 |
| `gating` | 出口闸门 |
| `rolling_back` | 自动回滚 |
| `reconciling` | 面板重启或进程异常后核对实际状态 |
| `done` | 完成 |
| `failed` | 失败，需人工处理 |

约束：

- 下载和校验必须在停服前完成。
- 备份必须在停服前完成，且只能复制/硬链接，不能把旧二进制移走；替换统一用原子 rename 覆盖目标路径。
- 停服前必须完成维护接管。
- 出口闸门失败必须自动回滚。
- 作业状态写入 `update_jobs` / `update_scope_actions`；面板重启不得把 `reconciling` 当成 `done`。

### 7.1 阶段迁移表

`stage` 是唯一权威状态；`progress` 只用于显示，不参与任何判断。除“面板重启恢复”和 `reconcile` 接口外，不接受外部直接写 `stage`。

所有迁移都用 CAS：

```sql
UPDATE update_jobs
SET stage = ?, progress = ?, message = ?, finished_at = ?, updated_at = ?
WHERE job_id = ? AND stage = ?;
```

影响行数为 0 即视为状态已被别的执行者改写，当前 worker 必须退出，不能覆盖。

| 从 → 到 | 触发 | 守卫 / 副作用 |
|---|---|---|
| `— → checking` | 接受内核作业 | 建 job；`job_kind` 已定；`started_at`；`progress=0`；不碰 scope |
| `checking → downloading` | `upgrade` 确认有新版本 | 写入 `to_version`；`downloading` 内部可多镜像重试，不换 stage |
| `checking → verifying` | `upload` 收到上传包 | 记录候选 `bytes`/`sha256`；不碰服务 |
| `checking → quiescing` | `rollback` 找到可运行备份，且应用参与 scope | 写入 `to_version`；建 scope 行 `pending` |
| `checking → installing` | `rollback` 找到可运行备份，且应用不参与 scope | 不建 scope 行；直接替换 |
| `checking → done` | `upgrade` 已是最新且 `force=false` | `progress=100`；`finished_at`；`skipped=1`；`message=already_latest`；不建 scope 行 |
| `checking → failed` | 上游、备份或上传包解析失败 | `finished_at`；不建 scope 行；服务未动 |
| `downloading → verifying` | `upgrade` 候选包落盘 | 记录 `mirror`、`sha256`、`bytes`；不碰服务 |
| `downloading → failed` | `upgrade` 所有镜像失败 | `finished_at`；服务未动 |
| `verifying → backing_up` | `upgrade` 大小、sha256、gzip、版本号全部通过 | 仍不碰服务 |
| `verifying → quiescing` | `upload` 校验通过，且应用参与 scope | 建 scope 行 `pending` |
| `verifying → installing` | `upload` 校验通过，且应用不参与 scope | 不建 scope 行 |
| `verifying → done` | `upload` 与已装内核字节一致且 `force=false` | `progress=100`；`finished_at`；`skipped=1`；不替换 |
| `verifying → failed` | 任一校验失败 | 丢弃候选包；`finished_at`；不重试同一个包 |
| `backing_up → quiescing` | `upgrade` 备份完成且可读，应用参与 scope | 先按影响面建全部 scope 行 `pending` |
| `backing_up → installing` | `upgrade` 备份完成，应用不参与任何 scope | 不建 scope 行；直接进入替换 |
| `backing_up → failed` | `upgrade` 备份失败 | `finished_at`；服务未动 |
| `quiescing → installing` | 全部 scope 发布成功 | 按 `lifecycle-safety.md` 3.1：先全部编译，再按 `scope_id` 顺序发布；每行 `success`；应用仍在运行 |
| `quiescing → failed` | 预编译失败或发布失败 | 未发布则无副作用；已发布按 3.1 回滚到旧 revision，并清 DNS 缓存/conntrack；成功过的行改 `reverted`，补偿失败的行走 `failed` 且 `error=compensation_failed`，其余 `skipped`；应用保持运行 |
| `installing → restarting` | 原子替换成功 | 旧二进制保留；`downtime_ms` 从这里开始计 |
| `installing → rolling_back` | `upgrade` 替换失败但旧备份可用 | 不启动新版本 |
| `installing → failed` | 替换失败且无可用旧备份 | 保留 `maintenance`；scope 按 standby/fallback 现状处理 |
| `restarting → gating` | 进程、监听端口、TUN 就绪 | 任一不满足不得进入 `gating` |
| `restarting → rolling_back` | `upgrade` 启动、端口或 TUN 失败 | 旧备份可用才允许 |
| `restarting → failed` | `upload`/`rollback` 启动、端口或 TUN 失败；或 `upgrade` 失败且无可用旧备份 | `finished_at`；保留 `maintenance`；scope 按现状处理 |
| `gating → done` | 控制器、出口闸门通过 | `progress=100`；`finished_at`；按第 4 节恢复；`done` 语义见下 |
| `gating → rolling_back` | `upgrade` 出口闸门失败 | 不允许标 `done` |
| `gating → failed` | `upload`/`rollback` 出口闸门失败；或 `upgrade` 失败且无可用旧备份 | `finished_at`；保留 `maintenance`；scope 按现状处理 |
| `rolling_back → failed` | `upgrade` 自动回滚结束 | 旧版健康：`rolled_back=1`，按第 4 节恢复；旧版也失败：`rolled_back=0`，保留 `maintenance`，scope `degraded`/`both_down` |
| `rolling_back → reconciling` | 回滚中面板重启 | 不自动续跑；等待核对 |
| `reconciling → done` | `interrupted_stage` 是 `installing`/`restarting`/`gating`，实际版本等于 `to_version`，且全部检查通过 | `progress=100`；`finished_at`；`rolled_back=0`；按第 4 节恢复 |
| `reconciling → failed` | `interrupted_stage` 是 `quiescing`/`rolling_back`，或实际版本不等于 `to_version`，或任一检查失败 | `finished_at`；`rolled_back` 按 7.3 判定；保留 `maintenance`，直到人工确认 |
| `done → 任意` / `failed → 任意` | 不允许 | 终态；重试必须新建 job |

`done` 表示“本次作业目标达成”，按 `job_kind` 分：

- `upgrade`：目标新版本已安装并过出口闸门。
- `upload`：上传包已安装并过出口闸门；同字节跳过时 `skipped=1`，不替换二进制。
- `rollback`：备份版本已安装并过出口闸门。

`failed` 表示“作业目标未达成”，不表示应用当前不可用。`upgrade` 自动回滚成功仍是 `failed` + `rolled_back=1`，不能写成 `done`；手动 `rollback` 作业失败也是 `failed`，但 `rolled_back=0`，因为它本身就是回滚操作。

`update_scope_actions.result` 的合法迁移：

| 从 → 到 | 触发 |
|---|---|
| `pending → success` | 该 scope 已切备或已 fallback |
| `pending → failed` | 该 scope 动作失败 |
| `pending → skipped` | 更早的 scope 失败，本行未执行 |
| `success → reverted` | 中止补偿已把该 scope 恢复到旧 `active` |
| 其余迁移 | 不允许；`failed`/`skipped`/`reverted` 为终态 |

回滚成功的那一行记 `reverted`，不保留 `success`；否则审计会看到“升级失败但 scope 还在备用上”。

### 7.2 面板重启恢复表

| 中断时 stage | 恢复后 stage | 处理 |
|---|---|---|
| `checking` / `downloading` / `verifying` / `backing_up` | `failed` | `message=panel_restart_before_quiesce`；`finished_at`；服务未停；scope 行（若已建）全部 `skipped`；可直接新建作业 |
| `quiescing` | `reconciling` | 写 `interrupted_stage=quiescing`；不自动继续安装；核对 scope `active`、SystemFlow `target`、`scope_actions.result`。应用仍健康则把已切 scope 恢复到 `before_active`，行改 `reverted`，job 转 `failed`；恢复失败则保留 `maintenance`，job `failed` |
| `installing` / `restarting` / `gating` | `reconciling` | 写 `interrupted_stage=旧 stage`；不自动续跑下载、安装或重启；按 7.3 核对实际版本、进程、TUN、端口、控制器、出口闸门和 scope 现状 |
| `rolling_back` | `reconciling` | 写 `interrupted_stage=rolling_back`；不自动继续回滚；按 7.3 核对，但本次作业一律记 `failed`，不记 `done` |
| `reconciling` | `reconciling` | 核对本身再次中断时保持 `reconciling`，保留原 `interrupted_stage` 不变；不降级成 `failed`，也不允许同时开新作业 |
| `done` / `failed` | 不变 | 终态，不自动执行 |

`quiescing` 中断后的恢复属于“中止补偿”，不是 failback：它把流量还给升级前的 `active`，不计 `switch_count_1h`，也不产生 `failback` 事件。

### 7.3 reconcile 判定

`POST /api/v1/apps/{app_id}/kernel/upgrade/reconcile` 只读实际状态并落最终 stage，不隐式替换二进制、不隐式回滚、不隐式 failback。`to_version` 是本次作业目标：`upgrade` 是新包，`upload` 是上传包，`rollback` 是备份版本。

先读 `interrupted_stage`，它决定走哪条判定：

- `quiescing`：不按版本判 `done`；先做中止补偿，把已切 scope 恢复到 `before_active`，job 记 `failed`。
- `rolling_back`：一律 `failed`，即使实际版本已经是 `to_version`，也不能把“已决定放弃新版本”洗成成功。
- `installing` / `restarting` / `gating`：按下面表判定。

下表只适用于 `interrupted_stage` 为 `installing`/`restarting`/`gating` 的作业：

`interrupted_stage=installing` 时先看目标二进制：如果目标路径不存在或 sha/version 不等于 `to_version`，但本次作业的 `swap_in` 备份存在，先把这份“停服前当前二进制”复制到同目录临时名、再 rename 覆盖目标路径并启动，保证有可启动文件，再按作业类型记 `failed`；这份备份不一定是作业的 `to_version`，所以不能因为恢复成功就判 `done`。只有目标二进制就是 `to_version` 才按上表判。`backing_up` 只复制，不移走旧文件，所以新流程不会出现目标路径缺失；这段主要是兜住旧实现或 rename 后崩溃的现场。手动 `rollback` 的 `backup_current=false`，不会产生“停服前当前二进制”备份；它的目标是待安装旧版本，不能把目标包误当恢复源。

| 实际版本 | 硬检查 | 结论 | 字段与 scope |
|---|---|---|---|
| `to_version` | 进程、TUN、端口、控制器、出口闸门全过 | `done` | `rolled_back=0`；按第 4 节恢复 active |
| `from_version` | 全过 | `failed` | `message=job_not_applied`；旧版健康；`rolled_back=1` 仅当 `upgrade` 且旧版确实恢复 |
| `to_version` | 任一失败 | `failed` | `rolled_back=0`；保留 `maintenance`；scope 按 standby/fallback 现状，不自动切回 |
| `from_version` | 任一失败 | `failed` | `rolled_back=1` 仅当旧版确实恢复且健康；否则 `0`；保留 `maintenance`，scope `degraded`/`both_down` |
| 两者都不是 | 任意 | `failed` | `rolled_back=0`；保留 `maintenance`；UI 要求人工处理 |

`reconciling` 期间不能开始新的升级、停止、卸载或手动切换；这些操作返回 `409 E_APP_MAINTENANCE`。

实现说明：v1 的核对硬检查是 `active`、`listening`、`binary_ok`、控制器回环端口和“升级前出口通才复验出口”。mihomo 的 `landscape-tun` 是可选开关，未启用时不存在，不能作为无条件失败项；TUN 相关的 Flow/引用影响面继续由 `impact::quiesce`/`restore` 和 Step 7 的 scope 场景覆盖。

### 7.4 与现有 `kernel.rs` 作业的映射

现有实现是内存 `JobState` + `kernel-job.json`，一份作业复用于 upgrade、rollback、upload；`channel` 同时承载 `stable`/`preview`/`rollback`/`upload`。迁移到 `update_jobs` 不是换存储，而是先把作业类型和阶段拆开。

#### 7.4.1 字段映射

| 现有 `JobState` | `update_jobs` | 处理 |
|---|---|---|
| `running` | 不落库 | 由 `stage` 是否终态派生 |
| `ok` | 不落库 | `stage=done` 才是 true；`failed` 即使 `rolled_back=true` 也是 false |
| `stage` | `stage` | 见 7.4.2，需要拆分和补阶段 |
| 无对应字段 | `interrupted_stage` | 现有 `load_job` 不记录中断前阶段；新表必须补，否则 reconcile 分不清 `quiescing`、`rolling_back` 和其他中断 |
| `progress` | `progress` | 直接映射；只作显示 |
| `message` | `message` | 直接映射 |
| `channel` | `channel` / `job_kind` | `stable`/`preview` 进 `channel`；`rollback`/`upload` 改 `job_kind`，`channel` 置空 |
| `from` | `from_version` | 直接映射 |
| `to` | `to_version` | 直接映射 |
| `mirror` | `mirror` | 直接映射 |
| `mirrors` | 不落库 | 候选测速结果只存在内存；重启后不展示 |
| `bytes` | `bytes` | 直接映射 |
| `sha256` | `sha256` | 直接映射 |
| `started_at` / `finished_at` | 同名字段 | 秒级时间戳 |
| `downtime_ms` | `downtime_ms` | 直接映射 |
| `egress_before` / `egress_after` | 同名字段 | bool → 0/1 |
| `rolled_back` | `rolled_back` | 自动回滚标记；手动 rollback 作业为 false |
| `source` | 不落库 | 由 `job_kind` + `mirror` 派生：升级用镜像名，upload/rollback 用作业类型 |
| `skipped` | `skipped` | 已是最新或上传同字节 |
| `error` | `error` | 失败原因；不要塞进 `message` |

#### 7.4.2 阶段映射

| 现有 stage | 新 stage | 说明 |
|---|---|---|
| `queued` | `checking` | 三种作业都从这里开始；upload 的 `checking` 表示接收并解析上传包 |
| `resolving` | `checking` | upgrade 查上游、rollback 找备份 |
| `probing` | `downloading` | 测速是下载的一部分，不再单独占阶段 |
| `downloading` | `downloading` | 直接映射；多镜像重试仍在 stage 内 |
| `verifying` | `verifying` | 直接映射 |
| `installing` | `backing_up` + `quiescing` + `installing` + `restarting` | 现有 `swap_in` 一个阶段覆盖停服、备份、替换、启动、闸门，必须拆开 |
| `gating` | `gating` | 现有代码只在“出口失败/自动回滚”时写，正常成功不写；新流程成功也必须经过 |
| `done` | `done` | 语义按 `job_kind`，见 7.1 |
| `failed` | `failed` | 终态；自动回滚成功用 `failed + rolled_back=1` |
| `rolled_back=true` 且 stage 非终态 | `rolling_back` → `failed` | 自动回滚要先进入 `rolling_back`，再落终态 |
| `load_job` 读到 `running=true` | `reconciling` 或 `failed` | `quiescing` 之后的中断进 `reconciling`；之前的进 `failed`；不能一律 `failed` |

#### 7.4.3 现有代码缺口

| # | 缺口 | 证据 | 处理 |
|---|---|---|---|
| 1 | 没有 `job_kind`，`channel` 兼职作业类型 | `start_job` 收 `channel`；`start_rollback` 传 `"rollback"`、`start_upload` 传 `"upload"`；前端按 `kernelJob.channel === 'rollback'/'upload'` 分支 | 加 `job_kind`；`channel` 只留给 upgrade；前端改读 `job_kind`，`KernelJob.channel` 类型改 `string \| null` |
| 2 | 作业表缺 `error`、`skipped` | `JobState` 有这两个字段；`AppDetail.vue` 用 `kernelJob.error`、`kernelJob.skipped` | `update_jobs` 加 `error`、`skipped`，不能只靠 `message` 猜 |
| 3 | 停服前没有 scope quiesce | `swap_in` 在 `systemctl stop` 前只测 `egress_before`，没有 `impact::quiesce` | `installing` 之前必须完成 `quiescing`；无 scope 才允许直接进 `installing` |
| 4 | 一个 `installing` 覆盖备份、替换、启动、闸门 | `swap_in` 内部先 stop、rename 旧到备份、rename 新包、start、等端口、测出口；停服后到新包落位前目标路径有缺失窗口 | `backing_up` 只复制/硬链接，不停服、不移走旧文件；`installing` 停服后原子 rename 新包覆盖；再拆 `restarting`、`gating` |
| 5 | 自动回滚写成 `stage=gating` | `rollback()` 里 `s.stage = "gating"`，随后 `finish` 落 `failed` | 改成 `rolling_back`，终态 `failed`；`rolled_back=1` |
| 6 | 正常成功没有 `restarting` / `gating` | `swap_in` 只在出口失败时写 `gating`，成功直接由调用方写 `done` | 成功路径也写 `restarting`、`gating`，否则 UI 无法显示“正在验证出口” |
| 7 | `load_job` 把所有 `running` 一律标 `failed`，且不记中断前阶段 | `load_job` 见 `running` 就改 `failed`，无法区分中断在下载还是安装 | 先写 `interrupted_stage=旧 stage`，再按 7.2 分阶段恢复：`quiescing` 之后进 `reconciling` |
| 8 | rollback / upload 不走维护接管 | `run_rollback`、`run_upload` 直接调 `swap_in` | 两种作业也先 `quiescing`；应用未接入 scope 才跳过 |
| 9 | `install_latest` 不建作业 | 首次安装直接返回，不复用 `JobState` | 不纳入 `update_jobs`；若以后要审计，另加 `job_kind=install`，不要硬塞进 upgrade |
| 10 | `mirrors` 重启后丢失 | 只在内存 `JobState.mirrors` | 接受；面板重启后不显示候选列表，不把旧候选当现状 |

#### 7.4.4 迁移顺序

1. `JobState` 和 `update_jobs` 同时加 `job_kind`/`error`/`skipped`；旧 `kernel-job.json` 读入时按 `channel` 回填 `job_kind`，`channel=rollback/upload` 置空。
2. 加 `interrupted_stage`；`load_job` 发现 `running=true` 时先保存旧 `stage`，再决定 `reconciling` 还是 `failed`。
3. 拆 `swap_in`：先复制/硬链接备份，再 quiesce scope，再停服原子 rename 覆盖，再启动等端口，最后出口闸门；每一步写 stage。不要沿用“先停服再 rename 旧文件”的顺序。
4. upgrade、rollback、upload 三条入口统一调 `maintenance_restart`；无 scope 应用允许跳过 `quiescing`。
5. 把 `load_job` 的“一律 failed”改成阶段感知恢复；`quiescing` 之后进 `reconciling`。
6. 前端 `AppDetail.vue` 从 `channel` 分支切到 `job_kind`；`channel` 只用于显示 stable/preview。
7. 最后接 `reconcile` 接口和 `update_scope_actions` 行；不要在还没拆阶段时先写 scope 动作，否则无法判断中断点。

### 7.5 作业模型冻结

以下从 Phase 3.5 起作为实现契约：字段名、枚举值和终态语义不再改；要改必须另开设计变更，不能边写 Rust 边改口径。

#### 7.5.1 作业类型

| `job_kind` | 入口 | `channel` | `to_version` | `done` 条件 | `skipped` |
|---|---|---|---|---|---|
| `upgrade` | `POST /kernel/upgrade` | 必须 `stable`/`preview` | 上游新包 | 新版本安装并通过出口闸门 | 已是最新时允许 `done + skipped=1` |
| `rollback` | `POST /kernel/rollback` | 必须为空 | 本地备份版本 | 备份版本安装并通过出口闸门 | 不允许 |
| `upload` | `POST /kernel/upload` | 必须为空 | 上传包版本 | 上传包安装并通过出口闸门 | 同字节时允许 `done + skipped=1` |

首次安装 `install_latest` 不建 `update_jobs` 行：它没有旧版本可回滚，也不参与 `done` 语义。以后若要审计首装，另加 `job_kind=install`，不要塞进 `upgrade`。

#### 7.5.2 终态

| `stage` | 含义 | 必要字段 |
|---|---|---|
| `done` | 本作业目标达成 | `progress=100`、`finished_at`；`skipped` 按 7.5.1 |
| `failed` | 本作业目标未达成 | `finished_at`；失败原因写 `error`；`upgrade` 自动回滚成功写 `rolled_back=1`，`rollback`/`upload` 失败写 `rolled_back=0` |

不允许 `done + rolled_back=1`：自动回滚说明升级目标没有达成，只能是 `failed + rolled_back=1`。也不允许 `failed` 没有 `finished_at`。

#### 7.5.3 阶段路径

| `job_kind` | 正常路径 | 失败 / 回滚 |
|---|---|---|
| `upgrade` | `checking → downloading → verifying → backing_up → [quiescing] → installing → restarting → gating → done` | 备份前失败直接 `failed`；`quiescing` 失败做中止补偿后 `failed`；替换/启动/闸门失败且有旧备份 → `rolling_back → failed`；无旧备份 → `failed` |
| `rollback` | `checking → [quiescing] → installing → restarting → gating → done` | `quiescing` 失败做中止补偿后 `failed`；其余任一步失败 → `failed`，不进入 `rolling_back` |
| `upload` | `checking → verifying → [quiescing] → installing → restarting → gating → done`；同字节 `verifying → done + skipped=1` | `quiescing` 失败做中止补偿后 `failed`；其余任一步失败 → `failed`，不进入 `rolling_back` |

方括号表示“应用参与 scope 时才走”；不参与 scope 的应用跳过 `quiescing`。`backing_up` 只复制/硬链接旧二进制，不停止服务、不移走旧文件；`installing` 才停服并用原子 rename 覆盖目标路径。`quiescing` 失败不是回滚触发条件：此时还没有替换二进制，只需把已切备的 scope 按 `result=reverted` 补偿回原 active，然后 `failed`。`reconciling` 不是正常路径，只用于面板重启后的恢复；进入时必须写 `interrupted_stage`，且只允许 `checking`/`downloading`/`verifying`/`backing_up`/`quiescing`/`installing`/`restarting`/`gating`/`rolling_back`。

#### 7.5.4 API 读模型

| 字段 | 来源 | 规则 |
|---|---|---|
| `job_kind` | `update_jobs.job_kind` | 作业类型的唯一真源；UI 不再从 `channel` 推断 |
| `channel` | `update_jobs.channel` | 可空；只有 `upgrade` 有值 |
| `running` | 派生 | `stage` 不是 `done`/`failed` |
| `ok` | 派生 | `stage=done` 才是 true；`failed + rolled_back=1` 仍是 false |
| `source` | 派生 | `upgrade` 用 `mirror`，`rollback`/`upload` 用 `job_kind` |
| `mirrors` | 内存 | 不持久化；面板重启后不展示候选明细 |
| `scope_actions_json` | `update_scope_actions` | 按 `(job_id, scope_id)` 拼出，不落 `update_jobs` |

前端 `KernelJob.channel` 类型必须是 `string | null`；`AppDetail.vue` 的 `channel === 'rollback'/'upload'` 分支全部改读 `job_kind`。

#### 7.5.5 冻结后的验收

1. SQL：`phase-3.5-update-persistence.sql` 在 SQLite 重建通过；三种 `job_kind` 各插一条合法行；10 条负例（channel 错配、未知 kind、done 进度/终态、skipped、interrupted_stage 缺失/未知等）全部被拒。
2. API：旧 `kernel-job.json` 里 `channel=rollback/upload` 能回填 `job_kind` 并把 `channel` 置空；`install_latest` 不产生 `update_jobs` 行。
3. 恢复：`load_job` 能按 `interrupted_stage` 区分 `quiescing` 中止补偿、`rolling_back` 一律失败、`installing/restarting/gating` 按版本判定。
4. UI：rollback/upload 的完成文案不再走普通升级分支；`done + skipped=1` 显示“未替换”而不是“已升级”。
5. 非目标：不持久化 `mirrors`；不新增 `install` kind；不改变 `install_latest` 行为；释放时的回切规则随维护接管一起定义（见 4 节，2026-12-08 改为切备自动回切），本步不单独引入。

以上仍是设计，不改 Rust 代码；下一阶段按 7.4.4 的顺序实现。

## 8. 与生命周期互斥

- 内核作业（upgrade/rollback/upload）中禁止 stop/uninstall/switch/failback。
- stop/uninstall 中禁止开始内核作业。
- 同一应用同一时刻只允许一个内核作业。
- 内核作业持有应用锁，scope 操作按 scope_id 排序加锁，避免死锁。
- 内核作业中用户点停止，返回 `409 E_APP_MAINTENANCE`。

## 9. UI

- 更新卡片显示：当前版本、最新版本、镜像、包大小、是否已校验。
- 作业卡片按 `job_kind` 显示“升级/回滚/上传”，不再从 `channel` 推断。
- 升级前弹影响面：哪些 scope 会切备、哪些会直连/断网。
- 进度显示阶段和预计断流；`backing_up`、`quiescing`、`installing`、`restarting`、`gating` 分开显示。
- 完成后显示：
  - “升级完成，保持主用”；
  - “升级完成，保持备用”；
  - “升级失败，已回滚”；
  - “回滚失败，需要处理”；
  - “上传包与已装内核一致，未替换”；
  - “回滚完成”。

## 10. 测试矩阵

- 升级 active 且有健康 standby：维护切备，不产生 failover，完成后自动回切原 active（回切失败才保持 standby）。
- 升级 active、无 standby、fallback=direct：直连，成功后恢复 active。
- 升级 active、无 standby、fallback=drop：断网保护，必须确认，成功后恢复 active。
- 窗口内应用重启（`installing` / `restarting`）：scope 仍保持 `maintenance=1` 的接管态，`last_reason` 不进 `migration`，释放按动作分档走 `AutoFailback` / `Restore`。
- 升级 standby：不影响 active。
- 升级未接入应用：不影响 scope。
- 维护接管中某个 scope 编译失败：升级中止，应用继续运行。
- 升级后出口闸门失败：自动回滚，旧版本恢复。
- 回滚失败：scope 进入 both_down，UI 提示人工处理。
- 手动回滚成功：`job_kind=rollback`、`done`、`rolled_back=0`；失败：`failed`。
- 上传同字节：`job_kind=upload`、`done`、`skipped=1`，不替换、不停服。
- 升级中 stop/uninstall：返回 409。
- 面板重启：`quiescing` 后中断的作业进入 `reconciling`，不自动续跑；核对通过才 `done`。
- 升级完成后：切备成功的自动回切原 active 并收敛 `normal`；切主成功保持、`maintenance_end` 记 `kept`；回切失败保持备位、事件记 `auto_failback=false`，scope `last_reason` 同步写 `maintenance_auto_failback_failed`。

## 11. 完成标准

- 计划升级不触发 failover/flapping。
- 升级前流量一定先撤走。
- 有备切备，无备按 direct/drop。
- 升级成功不自动抢回 active。
- 失败能回滚，回滚失败有明确状态。
- `job_kind` 能区分 upgrade/rollback/upload，`done` 的语义不混。
- 所有维护和升级动作有审计。
