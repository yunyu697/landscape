# Phase 3.5 作业模型实施计划

设计基线是 [update-and-maintenance.md](update-and-maintenance.md) 7.5（冻结于 `ea599d19`）。本文件不新增语义；与 7.5 冲突时以 7.5 为准。

当前 Step 1、2、3、4、5、6 已落地；Step 7 的 220 基础作业矩阵已跑通，影响面与“各阶段杀面板”仍未完成。Step 3 的 `quiescing` 先复用现有 `impact::quiesce` 快照，按 scope 的 `update_scope_actions` 写入仍留到 Step 7 联调覆盖。

## 1. 边界

- 只覆盖 `upgrade`、`rollback`、`upload` 三种作业。
- `install_latest` 首装不建作业行，不改变现有行为。
- `mirrors` 不持久化；面板重启后不展示候选明细。
- 不自动 failback；不把维护接管混进普通 failover 事件。
- 不新增 `job_kind=install`；以后要审计首装再单独立项。

## 2. 实施进度

| Step | 状态 | 证据 |
|---|---|---|
| 1 迁移与实体 | 完成 | `m20261206_010000_update_jobs`；`update_jobs` / `update_scope_actions` 实体；migration crate 31 个测试通过，含 12 条作业负例、5 条 scope 动作负例和 up/down |
| 2 `JobState` 补字段 | 完成 | `job_kind`、`interrupted_stage`、`channel: Option<String>`；旧 JSON 从 channel 推断；WSL `kernel` 模块 12 个单测通过 |
| 3 拆 `swap_in` | 完成（`quiescing` 复用 impact 快照） | `backing_up` 复制旧二进制、`quiescing` 撤流量、`installing` 停服后原子覆盖、`restarting`/`gating` 进入正常成功路径；`rollback` 改原子覆盖；WSL `cargo check`、全量 48 通过 + 1 忽略、`npm run build` 通过 |
| 4 统一三条入口 | 完成（待 220 联调） | `run_job` 统一调度三条入口，`prepare_upgrade` / `prepare_rollback` / `prepare_upload` 只负责准备输入，`install_plan` 统一替换、重启、闸门、manifest 与终态；只有 `upgrade` 允许自动回滚，`rollback` / `upload` 失败强制 `rolled_back=0`；`done + skipped=1` 由 `finish` 统一收口 |
| 5 重启核对 | 完成（待 220 联调） | `load_job` 早/后段分流并落 `interrupted_stage`；`reconcile_plan` 判定矩阵、`same_version`、`checking` 阶段折叠、按文件名排序的备份列表与 `newest_backup_since`；`reconcile` 主体 + `POST /:kind/kernel/upgrade/reconcile` + 前端核对按钮；WSL `kernel` 16 个单测、全量 52 通过 + 1 忽略 |
| 6 前端切 `job_kind` | 完成（待联调） | `KernelJob.job_kind`、`channel: string \| null`；`AppDetail.vue` 回滚/上传分支改读 `job_kind`；`npm run build` 通过 |
| 7 220 实机 | 进行中 | 基础作业矩阵已通过；active + standby/direct/drop 影响面、各阶段杀面板、`update_scope_actions` 仍未做 |

## 3. 落地顺序

### Step 1：迁移与实体

- 新增 `m20261206_010000_update_jobs`，建 `update_jobs` 与 `update_scope_actions`，约束照 [phase-3.5-update-persistence.sql](phase-3.5-update-persistence.sql)。
- 生成 SeaORM 实体；`job_id` 用 `String`，`stage`/`job_kind` 先保留 `String`，避免同一提交里同时改枚举和持久化。
- 退出条件：迁移 up/down 可跑；三种 `job_kind` 各插一条合法行；10 条负例全部被拒。

### Step 2：`JobState` 补字段

- `JobState` 增加 `job_kind`、`interrupted_stage`；`channel` 改成可空；`error`、`skipped` 已存在，只补映射。
- `stage` 仍是 `String`，但集中成常量；本步不把全模块改成 Rust enum，避免迁移面失控。
- 退出条件：旧 `kernel-job.json` 能反序列化；缺字段有默认值；`channel=rollback/upload` 能推断 `job_kind`。

### Step 3：拆 `swap_in`

- `backing_up`：量 `egress_before`、复制旧二进制到备份；不停止服务、不移走旧文件。不用硬链接：硬链接继承旧文件 mtime，而备份列表按 mtime 排序。
- `quiescing`：只对参与 scope 的应用执行维护接管；失败做 `result=reverted` 补偿后 `failed`，不进入回滚。
- `installing`：停服、原子 rename 新包覆盖目标路径；旧文件已在备份，不再先把旧文件移走。
- `restarting`：启动并 `wait_listening`。
- `gating`：`egress_gate`；失败才进入 `rolling_back`。
- 退出条件：正常成功路径能观察到 `restarting` 和 `gating`，不再只出现在失败路径。

不要沿用当前 `swap_in` 的“先 stop、再 rename 旧文件”顺序：那会在停服后到新包落位前留下目标路径缺失窗口。新顺序是“先复制备份，再 quiesce，再停服，最后原子覆盖”。

本步已落地的取舍：

- `quiescing` 调 `impact::quiesce`：它扫描 Flow、目的 IP 规则、静态 NAT，落 `impact_snapshot.json` 后逐条置灰；失败时立刻 `impact::restore` 补偿并返回 `failed`，不进入 `rolling_back`。这是现有应用级引用回收，不是按 scope 的 `switch_to_standby`/`fallback_direct`/`fallback_drop`；`update_scope_actions.result` 的 `pending/success/failed/reverted` 行仍留到 Step 4/7。
- 升级/上传成功过 `gating` 后调 `impact::restore`；自动回滚或替换失败时，只有旧服务确实重新 active 才恢复引用，避免把规则指回一个没起来的服务。
- `rollback` 不再 `remove_file` 目标：直接 `rename(backup, bin)` 原子覆盖；rename 失败时如实返回“旧内核恢复失败”，不写新的 manifest。
- `backup_current=false` 只用于手动 `rollback`：不把正在被替换的当前二进制再存一份，否则它会成为最新备份，下一次回滚选中坏包。

### Step 4：统一三条入口

- `start_upgrade`、`start_rollback`、`start_upload` 共用一个 `start_job(kind, channel, ...)`；`rollback`/`upload` 传 `channel=None`。
- `run_job_inner` 只保留必要的分支：是否下载、是否备份、是否可回滚。
- `finish` 按 `job_kind` 写终态：`upgrade` 自动回滚成功是 `failed + rolled_back=1`；手动 `rollback` 成功是 `done`；`upload` 同字节是 `done + skipped=1`。
- 退出条件：三条入口的状态路径与 7.5.3 一致；不存在 `done + rolled_back=1`。

本步已落地的实现细节：

- `JobRequest` 只描述入口意图；`run_job` 统一计时和 `finish`。三条入口不再各自实现一遍“启动 → 收尾”。
- `prepare_upgrade` / `prepare_rollback` / `prepare_upload` 返回 `Prepared::Skip` 或 `JobPlan`；`JobPlan` 只带 `tmp_bin`、`backup_current`、`auto_rollback`、manifest、来源和成功文案。
- `install_plan` 统一执行 `swap_in → 读回版本 → 写 manifest → 落 done`，升级/回滚/上传的差异不再复制到三份成功路径里。
- `swap_in` 新增 `auto_rollback`：只有 `upgrade` 为 true；`rollback` / `upload` 启动或出口失败直接返回 `Err`，不进入 `rolling_back`，也不把 `rolled_back` 置 1。
- `finish` 统一收口 `done` / `failed`：成功态永远清 `rolled_back`；失败态只有 `upgrade` 保留自动回滚标记；`rollback` / `upload` 失败强制 `rolled_back=0`。
- 自动回滚只有旧内核真的换回并启动成功才落 `rolled_back=1`；没有备份、rename 失败或旧内核起不来都落 `rolled_back=0`，避免“失败但声称已回滚”。
- `done + skipped=1` 的两条来源保持独立判据：`upgrade` 比上游版本与 manifest sha，`upload` 只比字节 sha；两者都经 `finish` 落 `done + skipped=1`。
- 单测 `terminal_rolled_back_only_for_failed_upgrade` 固定终态不变量；WSL `kernel` 16 个单测通过。

### Step 5：重启核对

- `load_job` 读到 `running=true` 时不再一律 `failed`：
  - 旧阶段在 `checking`/`downloading`/`verifying`/`backing_up`：直接 `failed`，因为还没替换二进制。
  - 旧阶段在 `quiescing`/`installing`/`restarting`/`gating`/`rolling_back`：写 `stage=reconciling`、`interrupted_stage=旧阶段`，保留 `progress`。
- `reconcile` 先读 `interrupted_stage`：`quiescing` 做中止补偿后 `failed`；`rolling_back` 一律 `failed`；只有 `installing`/`restarting`/`gating` 才按实际版本和硬检查判 `done`/`failed`。
- `interrupted_stage=installing` 时先看目标二进制：不存在或 version/sha 不等于 `to_version`，但 `swap_in` 备份存在，先把这份“停服前当前二进制”复制到同目录临时名、再 rename 覆盖目标路径并启动，保证有可启动文件，再按作业类型记 `failed`；这份备份不一定是 `to_version`，不能因为恢复成功就判 `done`。只有目标就是 `to_version` 才按版本和硬检查判。
- 退出条件：每个阶段杀面板重启，都能得到 7.2 表里的结果；`reconciling` 再中断仍保留原 `interrupted_stage`。

本步已落地的实现细节：

- `normalize_stage` 先把旧值折叠：`queued`/`resolving` → `checking`，`probing` → `downloading`；`restart_action` 再把阶段分成 `BeforeReplace` / `Reconcile` / `Terminal` / `Unknown`。`load_job` 在 `running=true` 时按这四类收口，并立即回写，避免下一次重启重复推断。
- `reconciling` 再次中断时保留原 `interrupted_stage`；缺失时回落 `installing`，不允许把 `installing` 洗成 `reconciling` 再拿 `reconciling` 当恢复来源。
- `reconcile` 只读实际状态，不隐式重装、不隐式回滚、不隐式 failback。`quiescing` 只做 `impact::restore` 补偿后记 `failed`；`rolling_back` 无论盘上是什么都记 `failed`；`installing` 只在目标二进制不可用时恢复“停服前当前二进制”，恢复成功也不判 `done`。
- `installing` 的恢复源只认本次作业开始后的备份：`newest_backup_since(id, started_at)` 先按文件名倒序，再用 mtime 过滤“太旧”的遗留备份。恢复走 `copy → 同目录临时名 → rename`，启动失败时原备份仍在。
- `done` 需要同时满足：盘上版本与 `to_version` 一致、`sha256` 与作业记录一致、`active`/`listening`/`binary_ok` 全过、控制器端口响应；升级前出口是通的才再过 `egress_gate`。升级前出口本来不通时，不用出口卡重启核对。
- 对外入口：`POST /api/v1/apps/{kind}/kernel/upgrade/reconcile`，返回同一个 `KernelJob` 快照；前端只在 `stage=reconciling` 时显示“核对并收口”按钮。
- 备份列表排序改为按文件名（内含毫秒时间戳），不再按 mtime；`newest_backup` 与 `newest_backup_since` 共用 `backup_entries`，避免硬链接/同步工具继承旧 mtime 后选错包（DP-62）。

### Step 6：前端切 `job_kind`

- `KernelJob` 增加 `job_kind`，`channel` 改 `string | null`，`stage` 注释改成新枚举。
- `AppDetail.vue` 的 `channel === 'rollback'` / `'upload'` 分支改读 `job_kind`。
- 完成文案按 7.5.1 和 7.5.2：`done + skipped=1` 显示“未替换”，不显示“已升级”；`failed + rolled_back=1` 显示“已回滚”。
- 退出条件：三种作业的详情页都能正确显示；旧标签页升级后必须刷新，不做长期 API 兼容字段。

### Step 7：220 实机

- 升级 active + 健康 standby、active + direct、active + drop 三种影响面。
- 回滚成功/失败；上传同字节/新包。
- 在 `backing_up`、`quiescing`、`installing`、`restarting`、`gating`、`rolling_back` 各中断一次面板，核对恢复结果。
- 退出条件：不误触发 failover；面板重启不假装升级成功；回滚/上传不落普通升级文案。

2026-12-06 已跑的基础矩阵（220，mihomo，面板 `https://127.0.0.1:6443`）：

| 场景 | 终态 | 结果 |
|---|---|---|
| `upgrade stable force=true` 成功 | `done`、`job_kind=upgrade`、`channel=stable`、`rolled_back=0` | 通过；`backing_up` 生成旧内核备份，`restarting` 后 `gating` 通过 |
| 手动 `rollback` 成功 | `done`、`job_kind=rollback`、`channel=null`、`rolled_back=0` | 通过；旧备份被原子换回并启动 |
| `upgrade` 启动失败自动回滚 | `failed`、`job_kind=upgrade`、`channel=stable`、`rolled_back=1` | 通过；旧内核恢复并监听 |
| `upload` 同字节 | `done`、`job_kind=upload`、`channel=null`、`skipped=1`、`rolled_back=0` | 通过；未替换 |
| `upgrade stable` 已最新 | `done`、`skipped=1`、`rolled_back=0` | 通过 |
| `upload` 坏包（自检前失败） | `failed`、`job_kind=upload`、`channel=null`、`rolled_back=0` | 通过；服务保持运行 |
| `upload` 坏包（自检后启动失败） | `failed`、`job_kind=upload`、`channel=null`、`rolled_back=0` | 通过；没有冒充回滚，服务停住，需手动回滚/启动恢复 |
| 手动 `rollback` 目标起不来 | `failed`、`job_kind=rollback`、`channel=null`、`rolled_back=0` | 通过；没有写 `rolling_back`，恢复需上传原包并 `app/start` |

本轮 220 暴露并修复：`systemd` 的 start-limit 会让“已经换回旧内核”的自动回滚在 `systemctl start` 时被拒绝（`start request repeated too quickly`），原实现因此落 `rolled_back=0`。现在 `swap_in` 新内核启动、`rollback` 旧内核启动、`start_existing` 和 `restore_backup_since` 每次 start 前都先 `systemctl reset-failed`，自动回滚才能稳定落 `failed + rolled_back=1`。

仍需补的 Step 7 项：`quiescing` 的 standby/direct/drop 三种影响面、各阶段杀面板后的 `reconcile`、上传/回滚失败后 `was_active=false` 时是否应自动启动服务。当前 `swap_in` 对原本未运行的服务只替换不启动，手动回滚/上传失败后需要 `app/start` 才恢复监听。

## 3. 代码触点

| 位置 | 现状 | 改法 |
|---|---|---|
| `landscape-webserver/src/apps/kernel.rs:122` | `JobState` 无 `job_kind`/`interrupted_stage`，`channel` 是 `String` | 补字段，`channel` 改 `Option<String>` |
| `landscape-webserver/src/apps/kernel.rs:246` | `save_job` 只写 `kernel-job.json` | 迁移期 DB 主写 + JSON 归档；DB 写失败不阻断作业 |
| `landscape-webserver/src/apps/kernel.rs:258` | `load_job` 把 `running=true` 一律改 `failed` | 按旧阶段分流：早段 `failed`，后段 `reconciling + interrupted_stage` |
| `landscape-webserver/src/apps/kernel.rs:1188` | `swap_in` 先 stop、rename 旧文件、rename 新包，再把启动/闸门压在 `installing` | 已改成 `backing_up` 复制、`quiescing`、`installing` 停服后原子覆盖、`restarting`、`gating`；旧文件保留在备份 |
| `landscape-webserver/src/apps/kernel.rs:1299` | 自动回滚写 `stage="gating"` | 先写 `rolling_back`，结束后 `failed` |
| `landscape-webserver/src/apps/kernel.rs:1560` | `start_job(id, channel, message)` | 改成 `start_job(id, job_kind, channel, message)` |
| `landscape-webserver/src/apps/kernel.rs:1586` | `finish` 成功统一 `done`、失败统一 `failed` | 按 `job_kind` 写终态和 `rolled_back` |
| `landscape-webserver/src/apps/kernel.rs:1620` | `start_upgrade` 只传 channel | 传 `job_kind=upgrade` + 非空 channel |
| `landscape-webserver/src/apps/kernel.rs:1632` | `run_job_inner` 单一升级流程 | 按 kind 分支下载/备份/可回滚 |
| `landscape-webserver/src/apps/kernel.rs:1727` | `start_rollback` 复用 `channel="rollback"` | 改 `job_kind=rollback`，`channel=None` |
| `landscape-webserver/src/apps/kernel.rs:1815` | `start_upload` 复用 `channel="upload"` | 改 `job_kind=upload`，`channel=None` |
| `landscape-webserver/src/apps/kernel.rs:1947` | `install_latest` 不走 `JobState` | 不改，保持首装旁路 |
| `landscape-webui/src/api/apps.ts:426` | `KernelJob.channel: string` | 改 `string | null`，加 `job_kind` |
| `landscape-webui/src/views/apps/AppDetail.vue:618` | 按 `channel === 'rollback'` 展示 | 改 `job_kind === 'rollback'` |
| `landscape-webui/src/views/apps/AppDetail.vue:626` | 按 `channel === 'upload'` 展示 | 改 `job_kind === 'upload'` |

## 4. 旧数据迁移

旧数据只有 `apps/<kind>/kernel-job.json`，没有 `update_jobs`。迁移规则：

| 旧字段/值 | 新字段 | 规则 |
|---|---|---|
| `channel=stable/preview` | `job_kind=upgrade`，`channel` 保留 | 正常升级 |
| `channel=rollback` | `job_kind=rollback`，`channel=NULL` | 手动回滚 |
| `channel=upload` | `job_kind=upload`，`channel=NULL` | 上传包 |
| `channel` 为空或未知 | 不猜 | 迁移失败，保留原 JSON，写迁移日志，人工处理 |
| `stage=queued/resolving` | `checking` | 仅用于旧作业展示；运行中按下一行处理 |
| `stage=probing` | `downloading` | 探测属于准备下载 |
| `stage=installing` | `installing` | 旧阶段含义太宽；中断时记 `interrupted_stage=installing`，目标缺失先从备份恢复旧版，再按版本判定 |
| `stage=gating` | `gating` | 出口闸门 |
| `stage=done/failed` | 原样 | 终态保留 |
| `running=true` + 早段 | `stage=failed` | `checking/downloading/verifying/backing_up` 中断没有替换二进制，不进入 reconcile |
| `running=true` + 后段 | `stage=reconciling`，`interrupted_stage=旧阶段` | `quiescing/installing/restarting/gating/rolling_back` |
| `ok=true` | `stage=done` | 与 `stage` 冲突时以 `stage` 为准，并写 `message` 标记；`progress` 强制 100 |
| `ok=false` | `stage=failed` | 同上；`finished_at` 必填 |
| `skipped` | `skipped=0/1` | bool 转整数 |
| `from/to` | `from_version/to_version` | 空值保留 NULL |
| `mirrors` | 丢弃 | 不持久化 |
| `source` | 不落库 | 由 `job_kind` + `mirror` 派生 |
| `egress_before/after` | `0/1/NULL` | 保留“没测”语义 |
| `job_id` | `legacy-<app_id>-<started_at>` | 冲突时追加 `-2`、`-3`，迁移日志记录 |
| `finished_at` | 终态必须有 | 旧值缺失时用迁移时间回填，并写 `message` 标记 |

迁移必须幂等：同一份 JSON 重复导入不产生第二条 `job_id`。迁移失败不阻塞应用升级；旧 JSON 保留，作业仍可在内存里完成。

## 5. API 与前端兼容

- `job_kind` 是权威字段；`channel` 只用于 upgrade，rollback/upload 返回 `null`。
- `running` 由 `stage` 派生：不是 `done`/`failed` 就是 true。
- `ok` 由 `stage` 派生：只有 `done` 是 true；`failed + rolled_back=1` 仍是 false。
- `source` 派生：upgrade 用 `mirror`，rollback/upload 用 `job_kind`。
- `scope_actions_json` 由 `update_scope_actions` 行拼出，不从 `update_jobs` 读。
- 前端与后端同包发布；升级后旧标签页需要刷新。已知短窗口：旧 JS 会把 rollback/upload 落到普通升级分支，不做长期兼容字段。

## 6. 验收矩阵

| 场景 | 期望 |
|---|---|
| upgrade 成功 | `done`、`progress=100`、`rolled_back=0`、`channel` 非空 |
| upgrade 已是最新 | `done`、`skipped=1`、不替换二进制 |
| upgrade 出口闸门失败、自动回滚成功 | `failed`、`rolled_back=1`、`finished_at` 非空 |
| upgrade 自动回滚失败 | `failed`、`rolled_back=1`、`error` 非空，scope 进 `both_down` |
| rollback 成功 | `job_kind=rollback`、`channel=NULL`、`done`、`rolled_back=0` |
| rollback 失败 | `failed`、`rolled_back=0` |
| upload 同字节 | `job_kind=upload`、`done`、`skipped=1`、不停服 |
| upload 新包成功 | `done`、`skipped=0` |
| `quiescing` 失败 | scope 行 `reverted`，作业 `failed`，不进入 `rolling_back` |
| 面板在 `backing_up` 中断 | `failed`，不进入 reconcile |
| 面板在 `quiescing` 中断 | `reconciling + interrupted_stage=quiescing`，核对后补偿并 `failed` |
| 面板在 `installing` 中断、目标已是 `to_version` | `reconciling + interrupted_stage=installing`，按版本和硬检查判 `done`/`failed` |
| 面板在 `installing` 中断、目标缺失或版本不对 | 从 `swap_in` 备份恢复“停服前当前二进制”并启动，`failed`；不能因为恢复到 `to_version` 就直接判 `done` |
| 面板在 `rolling_back` 中断 | `reconciling + interrupted_stage=rolling_back`，核对后一律 `failed` |
| 同应用已有作业 | 返回 409 `E_APP_MAINTENANCE`，不新建行 |
| 旧 JSON `channel=rollback` | 迁移为 `job_kind=rollback`、`channel=NULL` |
| 旧 JSON 未知 channel | 迁移失败，保留 JSON，人工处理 |

## 7. 实施期回退

- 迁移只加表，不改旧表；down 直接 drop 两张新表。
- `kernel-job.json` 保留一版，作为迁移期归档和 DB 写失败时的兜底。
- DB 写失败不让升级失败；记录 `error` 和日志，作业继续在内存完成。
- 前端与后端同包回退；不保留跨版本 API 兼容字段。

## 8. 仍需确认

| 项目 | 建议 | 说明 |
|---|---|---|
| `reconcile` 路由 | 保留 `/kernel/upgrade/reconcile` 兼容 upgrade，新增 `/kernel/jobs/{app_id}/reconcile` 覆盖三种 | 避免旧前端 404；新前端只走新路径 |
| `job_id` 生成 | `uuid` 或 `app_id + started_at + 随机后缀` | 迁移用 `legacy-` 前缀，避免和线上作业撞 |
| `source` 是否落库 | 先不落 | 需要稳定展示时再加列，避免现在多一个可空字段 |
| 旧 JSON 未知 channel | 迁移失败，不猜 | 猜错会把回滚显示成升级 |
| 旧 `installing` 中断 | 记 `interrupted_stage=installing`，按版本判定 | 旧阶段含义太宽，无法精确还原到 backup/restart |

## 9. 完成标准

- 三条入口都写 `update_jobs`，且 `job_kind`/`channel` 约束成立。
- 正常成功路径能看到 `restarting` 和 `gating`，不再只在失败路径出现。
- `reconciling` 必带 `interrupted_stage`，且三种中断类型判定正确。
- 前端不再从 `channel` 推断回滚/上传。
- 220 上升级、回滚、上传、重启恢复全部通过，且不误触发 failover。
