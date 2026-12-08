# Phase 3.5 作业模型实施计划

- 状态：实施记录 v1.13（Step 1–8 主体 + scope 维护接管已落地并在 220 跑通主用→备位、备位→主用、`fallback_direct`、`fallback_drop` 真实断网；`drop` 期间路由器自身 LAN 地址 v4 与 v6 都已留白名单（Step 3.5.4 / 3.5.4b），v6 豁免表已在 220 跑完 S0–S4 数据面 A/B，link-local 经实测确认天然豁免、不进表；**同日 17:30 用真实 `upload` 维护窗口补上控制面端到端**：`allow_v6` slot0 由控制面写入 `fd00:0:0:1::1`，ALLOW/DROP 双向命中；`action_kind` 已补 `switch_to_primary`；释放规则已改成切备成功自动回切（Step 3.5.5）；`active + standby` / `active + direct` / `active + drop` 三格矩阵已全部实机通过，并修掉窗口内应用重启被误判成 `migration` 的缺陷（Step 3.5.6）；`AutoFailback` 失败分支已在 220 造出真实窗口（拆 TUN 让 `ready_egress` 失败），并补上 `last_reason` 改写（Step 3.5.5）；多 scope 矩阵经 2026-12-08 19:20 核查判定为**实施项**而非验收项（建 scope 无入口、发布用全 LAN CIDR、`flow_id=0` 单槽，Step 3.5.7；`group`/`device` 缺口记在 scope-failover.md §1.2），另发现"发布失败未回滚 scope 行、事件却写 `restored:true`"待定位）
- 设计基线是 [update-and-maintenance.md](update-and-maintenance.md) 7.5（冻结于 `ea599d19`）。本文件不新增语义；与 7.5 冲突时以 7.5 为准。

当前 Step 1–8 已落地：220 基础作业矩阵、应用级 9 条影响面、6 个阶段杀面板与核对均已跑通；`upgrade`/`rollback`/`upload` 三条入口现在都会把作业阶段镜像到 `update_jobs`。Phase 1 的 scope 运行时（`scope_ownership` / `app_wiring` / `system_flow`）已于 2026-12-06 落地；2026-12-08 补上 scope 级维护接管，`update_scope_actions` 已有唯一写入路径（见 §3 Step 3.5）：`quiescing` 前按 scope 决定 `switch_to_primary` / `switch_to_standby` / `fallback_direct` / `noop`，作业成功或失败时按维护恢复规则释放。`fallback_drop` 的真实 eBPF 丢包目标已于 2026-12-08 实现并在 220 验证（含路由器自身地址白名单，见 Step 3.5.3 / 3.5.4）；释放规则同日改为切备成功自动回切原 active（Step 3.5.5）。仍缺 active + direct / active + drop 两种 scope 的 220 影响面矩阵。

## 1. 边界

- 只覆盖 `upgrade`、`rollback`、`upload` 三种作业。
- `install_latest` 首装不建作业行，不改变现有行为。
- `mirrors` 不持久化；面板重启后不展示候选明细。
- 不把维护接管混进普通 failover 事件；释放时按动作分档（切备成功自动回切原 active，切主成功保持，fallback 按 `restore_active`）。
- 不新增 `job_kind=install`；以后要审计首装再单独立项。

## 2. 实施进度

| Step | 状态 | 证据 |
|---|---|---|
| 1 迁移与实体 | 完成 | `m20261206_010000_update_jobs`；`update_jobs` / `update_scope_actions` 实体；migration crate 31 个测试通过，含 12 条作业负例、5 条 scope 动作负例和 up/down |
| 2 `JobState` 补字段 | 完成 | `job_kind`、`interrupted_stage`、`channel: Option<String>`；旧 JSON 从 channel 推断；WSL `kernel` 模块 12 个单测通过 |
| 3 拆 `swap_in` | 完成（含 scope 维护接管） | `backing_up` 复制旧二进制、`quiescing` 先做 scope 接管再撤应用级引用、`installing` 停服后原子覆盖、`restarting`/`gating` 进入正常成功路径；`rollback` 改原子覆盖；WSL `cargo check`、单测 67 通过 + 1 忽略、`npm run build` 通过 |
| 4 统一三条入口 | 完成 | `run_job` 统一调度三条入口，`prepare_upgrade` / `prepare_rollback` / `prepare_upload` 只负责准备输入，`install_plan` 统一替换、重启、闸门、manifest 与终态；只有 `upgrade` 允许自动回滚，`rollback` / `upload` 失败强制 `rolled_back=0`；`done + skipped=1` 由 `finish` 统一收口；220 三种入口正常/失败路径均已复测 |
| 5 重启核对 | 完成 | `load_job` 早/后段分流并落 `interrupted_stage`；`reconcile_plan` 判定矩阵、`target_sha256`、`same_version`、`checking` 阶段折叠、按文件名排序的备份列表与 `newest_backup_since`；`reconcile` 主体 + `POST /:kind/kernel/upgrade/reconcile` + 前端核对按钮；WSL `kernel` 19 个单测、全量 55 通过 + 1 忽略 |
| 6 前端切 `job_kind` | 完成（待联调） | `KernelJob.job_kind`、`channel: string \| null`；`AppDetail.vue` 回滚/上传分支改读 `job_kind`；`npm run build` 通过 |
| 7 220 实机 | 完成（应用级影响面；scope 级代码已接、矩阵待补） | 基础作业矩阵、9 条应用级引用影响面、6 个阶段杀面板与 `reconcile`、维护窗口 409 均已通过；scope 维护接管已于 2026-12-08 接入并通过单测，active + standby/direct/drop 三种 scope 的 220 矩阵待补 |
| 8 `update_jobs` 落库 | 完成 | `JobState.job_id` 用 UUID；`save_job` 同步写 JSON、非阻塞入队 DB；后台串行 upsert；DB 失败只记日志；只跟阶段/终态，不跟 400ms 进度；`created_at` 首次写入后不再改；瞬时 `done` 补 `finished_at`、`reconciling` 补 `interrupted_stage` 以满足 DDL；本机 19 个 kernel 单测/55 个 webserver 单测通过；220 实测 `upgrade`、`rollback`、`upload` 三行与上传失败行均落库 |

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

- `quiescing` 分两步：先 `wiring::maintenance_take_over` 做 scope 级接管（写入 `update_scope_actions`），再调 `impact::quiesce` 撤应用级引用（它扫描 Flow、目的 IP 规则、静态 NAT，落 `impact_snapshot.json` 后逐条置灰）。任一步失败都立刻补偿并返回 `failed`，不进入 `rolling_back`。scope 步骤的细节见下方 Step 3.5。
- 升级/上传成功过 `gating` 后调 `impact::restore`；自动回滚或替换失败时，只有旧服务确实重新 active 才恢复引用，避免把规则指回一个没起来的服务。
- `rollback` 不再 `remove_file` 目标：直接 `rename(backup, bin)` 原子覆盖；rename 失败时如实返回“旧内核恢复失败”，不写新的 manifest。
- `backup_current=false` 只用于手动 `rollback`：不把正在被替换的当前二进制再存一份，否则它会成为最新备份，下一次回滚选中坏包。

### Step 3.5：维护接管接入作业（2026-12-08）

`quiesce_job` 原来只撤应用级引用，默认 LAN 仍指着即将停掉的 TUN，停服窗口里整段 LAN 会被打进死 ifindex。本步把 [update-and-maintenance.md](update-and-maintenance.md) 6.2 的 scope 动作落到 `update_scope_actions`。

写入顺序（`quiesce_job` → `maintenance_take_over`）：

1. 先扫 `scope_ownership.scope_kind=default_lan` 且 `active_egress` 等于该应用任一 wiring 的 scope。
2. 每个 scope 判定动作：有健康 standby（`egress_hard_healthy` + `egress_proxy_ready`）且不等于当前 active → 切到该候选；候选是 scope 的 preferred primary 时记 `switch_to_primary`，否则记 `switch_to_standby`；无健康候选时读 `system_flow.fallback_action`，`direct` → `fallback_direct`，`drop` → 直接拒绝作业。
3. 先置 `scope.maintenance=1`（健康轮询在窗口内不得自己再切一次），再插 `result=pending` 的动作行，然后切流，成功后改 `success`。
4. 切流成功才继续 `impact::quiesce`；应用级引用撤不下时，作业记 `failed`，由 `maintenance_release(success=false)` 把 scope 切回原 active。

释放（`maintenance_release`）：

- 成功：`switch_to_standby` 自动回切 `before_active`（先过 `ready_egress`，收敛成 `normal`）；回切失败保持备位、事件记 `auto_failback=false`，动作行仍是 `success`。`switch_to_primary` 保持接管方向不自动回切（那是窗口里的主动选择）。`fallback_direct` / `fallback_drop` 且 `restore_active=1` 的按 `restore_active_on_success` 切回 `before_active`。
- 失败：对所有已成功切流的行切回 `before_active` 并置 `reverted`，未执行的行置 `failed`；无论成败都把参与 scope 的 `maintenance` 清 0。
- 判定抽成纯函数 `plan_maintenance_release`（`AutoFailback` / `Restore` / `Revert` / `Keep`），单测 `release_plan_*` 覆盖四类动作与"已经指着原 active 就不切"。
- 三条入口的成功路径在 `install_plan` 收口，失败路径在 `run_job` 收口；`reconcile` 在 `quiescing` 中止、未知中断阶段、核对未通过三条分支上释放，核对通过时按成功规则释放并保留备位。

本步已落地的取舍：

- 维护接管不消耗 `switch_count_1h`、不走 `SWITCH_COOLDOWN_SECS`：升级不是 flap，不该吃 1 小时 3 次的故障转移预算；只复用 `publish_active_scope_locked` 的发布、`lan_only_default` 互斥和失败回滚。
- `maintenance_release` 切回原 active 前同样过 `ready_egress`。应用起不来时切不回：`switch_to_standby` 的自动回切失败保持备位、动作行记 `success` 并在事件里写 `auto_failback=false`（2026-12-08 起）；`fallback_*` 的回切失败仍记 `failed` 并保持断网/直连。绝不把 LAN 指回死 TUN。
- `fallback_direct` 分支复用 `enter_both_down` 的清路由顺序（先清两条 TUN 的 `lan_only_default`、`refresh_default_router`，再写 DB），但 scope 状态记 `manual_hold` 而不是 `both_down`——这是主动决策，不是双挂。该取值已于 2026-12-08 在 220 实测生效（见 Step 3.5.1），需要在 `scope-failover.md` 同步口径。
- `fallback_action=drop` 没有数据面实现，`maintenance_choice` 直接返回错误：宁可拒绝作业，也不伪造“已丢包”。2026-12-08 在 220 用 `system_flow.fallback_action=drop` + 停备位构造过一次，作业 `failed` 于该错误、scope 与 LAN 默认都没动（见 Step 3.5.1 场景 E）。
- 没有 `active_egress`（已经 `both_down` 或空 scope）时只落一行 `noop`，`noop` 行在释放时原样保留。

#### Step 3.5.1：220 实测与版本 CAS 修复（2026-12-08）

实测方式：用“当前应用二进制 + 追加几个字节 + `force=true` 原始 body 上传”构造真实替换作业，不改动配置与节点，只让作业走完 `verifying → quiescing → backing_up → installing → restarting → gating → done`。sing-box 81.9 MB 超 64 MB raw 上限，改传 gzip 才能触发同一条路径。

| 场景 | 窗口内 | 作业后 | 结论 |
| --- | --- | --- | --- |
| A 升级主用（active=mihomo，standby=sing-box 健康） | `standby_active` / sing-box / `maintenance=1` | `standby_active` / sing-box / `maintenance=0`，行 `switch_to_standby` success | 备位接管成立，`switch_count_1h` 未增 |
| B 升级备位（active=sing-box，standby=mihomo 健康） | `normal` / mihomo / `maintenance=1` | `normal` / mihomo / `maintenance=0`，行 `switch_to_primary`（`before_active=sing-box`、`switched_to=mihomo`） | 首选主用成立，动作类型不再借用 `switch_to_standby`（详见 Step 3.5.2） |
| C 无健康候选（stop sing-box 后升级 mihomo） | `manual_hold` / `active_egress=NULL` / flow `disabled`，LAN 默认 16 → 0 条 | `normal` / mihomo / flow `active`(`flow_id=0`)，16 条恢复 | `fallback_direct` + `restore_active_on_success` 成立 |
| D 修复后复跑 C（起始 `maintenance=true` 残留） | 同上 | `normal` / mihomo / `maintenance=0`，version 44 → 48 | 版本 CAS 修复生效，残留标记被清 |
| E `fallback_action=drop` + 无健康候选（旧实现，2026-12-08 已被 Step 3.5.3 取代） | 不接管：scope 保持 `normal` / mihomo、`maintenance=0`、LAN 默认 16 条不动 | `stage=failed`，`error=维护接管需要 fallback_action=drop，但 drop 数据面尚未实现；拒绝在升级窗口内丢包`，没有动作行 | 拒绝保护在真机成立；测完把 `system_flow.fallback_action` 改回 `direct` |

C 首跑暴露一个 bug：`maintenance_release` 用进入释放时的旧 `scope.version` 去清 `maintenance`，而切流已经推高版本，CAS `rows_affected=0`，作业结束后 `maintenance` 卡在 1。同一处还把回切前的 `active_egress`（`NULL`）当 `before_active` 覆盖动作行。修法两条：

- `set_scope_maintenance(db, scope_id, on)` 改为每次重新读最新行再 CAS，最多重试 3 次，不再由调用方传旧行。
- `upsert_scope_action` 的 `before` 参数从 `Option<&ScopeModel>` 改成显式的 `before_active: Option<&str>`，释放时回填行里原本的 `before_active`，不再读可能已被切流改写的 scope 行。

修复后单测仍 67 通过 + 1 忽略，`clippy -D warnings` 通过；220 复跑场景 D 通过，`fallback_direct` 行的 `before_active` 保持 `ad0149ea`（mihomo），不再被写成空。

#### Step 3.5.2：`switch_to_primary` 动作枚举与迁移（2026-12-08）

场景 B 之前一直借用 `switch_to_standby` 记录“升级备位时切回主用”，语义上说不通：备位是升级对象，被切过去的却是主用。补第五个枚举值 `switch_to_primary`：

- 迁移 `m20261208_010000_scope_action_switch_to_primary` 按 SQLite 重建表方式做（建新表 → 拷行 → 删旧表 → 改名 → 重建 `ix_update_scope_actions_result` / `ix_update_scope_actions_scope_time`）；CHECK 扩到五值，`switched_to` / `fallback_action` / `restore_active` 的联动条件从 `= 'switch_to_standby'` 改成 `IN ('switch_to_standby','switch_to_primary')`。
- `down` 把 `switch_to_primary` 折回 `switch_to_standby` 再重建表；不折叠的话旧 CHECK 会拒行，回滚必失败。
- `wiring.rs` 的 `MaintenanceChoice::Switch` 分支按候选角色取枚举（`primary` → `switch_to_primary`），pending / success / failed 三处 upsert 与事件 `taken` 全用同一个值；释放规则 2026-12-08 起改为按动作分档（`switch_to_standby` 自动回切，`switch_to_primary` 保持），`reverted` 回填 `switched_to` 仍按两个切流枚举算。
- 顺带修掉 main 上本来就红的 `release_boundaries_match_current_migrations`：`check.yml` 之前只跑 `landscape-common --lib`，database crate 的单测从没进 CI。`RELEASE_BOUNDARIES` 补到 `0.26.0 → m20261008_240001` 与 `0.29.3 → m20261206_030000`，断言改为“注册边界必须存在且最新迁移不早于它”，`check.yml` 增加 `cargo test --locked -p landscape-database --lib`。

220 复跑场景 B（先把 scope 切到 sing-box 让备位成为 active，再传 sing-box gzip 包）：

1. 切流：`POST /scopes/{id}/switch` → `standby_active`、active = sing-box、version 53、`switch_count_1h=2`、flow 发布 rev 30。
2. 上传：`sing-box 81,879,269 B` 追加 10 字节尾标后 gzip（`27,700,873 B`，gzip 必须压在追加之后，先 gzip 再追加会让 `gzip -d` 校验失败、作业在 `verifying` 就挂）。
3. 窗口内：`normal` / mihomo / `maintenance=true` / version 55 / flow rev 31——动作行 `6d66d2eb`，`action_kind=switch_to_primary`、`before_active=695a0f2d…`（sing-box）、`switched_to=ad0149ea…`（mihomo）、`switched_to_app=mihomo`、`success`。
4. 作业后：`normal` / mihomo / sing-box 备位 / `maintenance=false` / version 56 / rev 31；LAN 默认 map 16 条；新二进制 sha `e7e2d16a…`。
5. 事件：`maintenance_switch(kernel_upgrade, standby_active→normal)`、`system_flow_publish(rev 31)`、`maintenance_end(kept=mihomo)`（当时 detail 只有 `kept`；2026-12-08 起 Keep 分支同时写 `auto_failback:false`）。

迁移在 220 重启后自动应用：`seaql_migrations` 末行即 `m20261208_010000_scope_action_switch_to_primary`，`update_scope_actions` 的 CHECK 已含 `switch_to_primary`，原有 5 行数据原样保留。WSL 侧 `cargo test`：`landscape-database` 110 passed、`landscape-webserver` 67 passed + 1 ignored，`clippy -D warnings` 与 fast 构建通过。前端目前没有任何界面读 `update_scope_actions`，所以新增枚举值暂时不会以原始英文 key 暴露。

PR #10 五项检查全 pass（rust-check 6m11s、config-cli-e2e 3m58s、c-format 15s、frontend-format 48s、rust-format 15s），合并进 `main@7888f7a6`。合并后按 `main` 重编 fast 二进制，sha 仍为 `34da6e6b`——本轮最后两个提交只改 rustfmt 与测试里的查询写法，产物字节不变，220 不需要再部署一次。第一次 CI 红了两个真实问题：`db.query_all_unprepared` 在 CI 的 clippy 特性矩阵下不解析（改成 `query_all(Statement::from_string(DbBackend::Sqlite, …))`），以及 WSL 里 `cargo fmt` 只覆盖了拷进副本的文件——`wiring.rs` 没同步进 WSL，所以本地 fmt 绿、CI 仍红。



#### Step 3.5.3：`fallback_drop` 的真实打丢（2026-12-08）

场景 E 之前是“拒绝作业”。`fallback_action=drop` 的意义是窗口内一个包都不许漏到物理 WAN，所以改成真丢：

数据面：

- 新增 `landscape-ebpf/src/bpf/route/lan_default_drop.h`：`BPF_MAP_TYPE_HASH`、key `u32`（只用 0）、value `u32`（非 0 即布防）、`max_entries=2`、`BPF_F_NO_PREALLOC`、`pinning`，配套 `lan_default_drop_enabled()`：key 查不到即视为关闭，未布防时只有一次失败 lookup。
- 不动既有 map：`rt4_lan_default_map` 的 value 是 8 字节 `route4_target_info`，有 `_Static_assert`；改它会让 220 上的 pinned map value size 对不上、复用失败。所以另开一张开关表。
- `tc_lan_ingress_route.bpf.c`：v4 ingress 在 `is_broadcast_ip4` 之后、`rt4_lan_default_map` 探测 / LAN cache 之前插 `if (get_flow_id(flow_mark) == 0 && lan_default_drop_enabled()) return TC_ACT_SHOT;`，v6 同理。放在 cache 之前是关键——否则记着旧 WAN slot 的缓存会绕开开关直连 `ens18`。日志 `DROP lan default v4 by drop switch: src -> dst`。
- Rust 侧接线：`maps/route/init.rs` 的 `LAN_DEFAULT_DROP_PIN` / `SPEC` / `init_lan_default_drop()`（`recreate_pinned_map`，每次启动重建，避免继承崩溃残留的布防态）；`maps/mod.rs` 生产/测试两处 init；`LandscapeMapPath.lan_default_drop`；`maps/route/wan.rs` 的 `set_lan_default_drop`（布防 `update` 写 1，撤防先 `lookup` 再 `delete`，避免删不存在 key 报错）；`RouteTableDataplane::set_lan_default_drop` 默认空实现 + `IpRouteService` 转发 + eBPF impl；`chain/tc_lan_route.rs`、`chain/xdp_lan_route.rs`（同一程序两个 loader）与 `tests/helper/map.rs` 都加 pin。

控制面（`wiring.rs`）：

- `MaintenanceChoice::FallbackDrop`；`maintenance_choice` 的 `"drop"` 返回它，未知值仍拒绝。
- `maintenance_fallback_drop()`：先 `set_lan_default_drop(true)` 再写 DB（scope `manual_hold` / `active_egress=NULL` / `last_reason=maintenance_drop`；flow `disabled` / `last_error=maintenance_drop`；事件 `maintenance_fallback`）。布防失败则立即撤防 + 回滚 maintenance，不留在“库里断网、数据面还在走”的半截状态。动作行 `fallback_drop` / `fallback_action=drop` / `restore_active=1`。
- `both_down` + `fallback_action=drop`：先布防再写 DB，`last_error=both_down_drop`，不再靠死 ifindex。
- 撤防统一挂在“发布成功”上：`publish_active_scope_locked` 两条成功返回都撤枪（幂等），覆盖 both_down 恢复、手动切换、failback、维护释放回切。`fallback_drop` 的释放额外保证“先回切成功再撤枪”，回切失败保持断网。
- 面板重启补布防：`start_health_monitor` 启动时 `rearm_lan_default_drop()`，按 DB 里 `maintenance=1 + last_reason=maintenance_drop` 或 `system_flow.last_error=both_down_drop` 重新布防。

220 验证（二进制 sha `ddc61ffc…`，启动即 pin 出 `lan_default_drop`）：

1. 数据面 A/B：用 `BPF_OBJ_PIN` 把已加载的 tc 程序（id 802）pin 到 `/sys/fs/bpf/tc_lan_ingress_probe`，挂到隔离 veth 的 ingress，只切开关 map。未布防时 `trace_pipe` 里 `DROP lan default v4 by drop switch` **0 条**（只有 `tc_route4_lan_redirect_check_in_lan`）；`bpftool map update key 0 0 0 0 value 1 0 0 0` 后同样 4 个 ping **4 条** drop 日志（`192.168.5.200 -> 192.168.5.201`），`map delete` 后回到 0 条。
2. `both_down`：`fallback_action=drop` 后停 `landscape-app-mihomo` 与 `landscape-app-sing-box`，25 秒内 scope `both_down`、flow `last_error=both_down_drop`、map `Found 1 element`，ping 被应用自己布防的开关打掉。
3. 恢复：只起 sing-box，`standby_active` / active=sing-box / `switch_count_1h=0`、map `Found 0 elements`，drop 日志不再增长；再起 mihomo、`POST /scopes/{id}/failback` 回 `normal` / mihomo / version 63 / flow rev 36。
4. 维护窗口：scope `fallback_action=drop`，停 mihomo 让候选为空，向 sing-box 上传“当前二进制 + `DROPTEST` 尾标后 gzip”的强制包。窗口内（08:52:17–18）scope `manual_hold` + `maintenance=1` + `last_reason=maintenance_drop`、flow `disabled` + `last_error=maintenance_drop`、动作行 `fallback_drop/success/drop/restore_active=1`、map 有 1 个元素；08:52:19 作业成功释放后回 `standby_active` + `maintenance_end` + flow rev 35、map 清空。`upgrade` 轮询 `stage=done / progress=100`。
5. 单测：`maintenance_choice` 的 drop 分支两条断言由“必须报错”改成 `FallbackDrop`（含“候选进程活着但 CONNECT 失败”），新增 `fallback_action_column_matches_action_kind`；`cargo test -p landscape-webserver` 68 passed + 1 ignored，`clippy --all-targets` 仅剩既有的 `bool_assert_comparison`（`wiring.rs` 测试里的 `was_enabled`），与本次改动无关。

清场：删掉 veth / netns / pinned 探针程序 / `/tmp` 脚本，`bpftool map dump` 回到 `Found 0 elements`，磁盘 74%。

语义边界（2026-12-08 已收口，见 Step 3.5.4 / 3.5.4b）：丢的是 flow 0 的 LAN 入口流量里**目的地不是路由器自身**的那部分；到路由器自身 LAN 地址的包（面板 6443、DNS 53、SSH 22）放行，否则断网保护期间从 LAN 侧连"撤销"都做不到。v4 与 v6 各有一张豁免表，v6-only / SLAAC-only 客户端同样能回来撤销 `drop`。

#### Step 3.5.4：drop 期间保留路由器自身地址（2026-12-08）

Step 3.5.3 的 v4 分支是"flow 0 + 开关布防即丢"，连 LAN 客户端访问 `192.168.5.1` 的面板/DNS 一起丢；面板虽然还有 host 侧出口可用，但 LAN 客户端无法通过网页/SSH 撤销 `drop`，只能回 PVE 控制台。补白名单：

数据面：

- `lan_default_drop.h` 新增 `lan_default_drop_allow_v4`：`BPF_MAP_TYPE_HASH`、key `__be32`（目标地址）、value `u8`、`max_entries=16`、`BPF_F_NO_PREALLOC`、`pinning`；`lan_default_drop_allow_v4_hit(daddr)` 只做一次 lookup。
- `tc_lan_ingress_route.bpf.c` v4：开关布防时先查白名单，命中打 `ALLOW lan default v4 to router by drop switch` 并继续原路径，未命中才 `TC_ACT_SHOT`；v6 白名单见 Step 3.5.4b（当日补上）。
- Rust：`LAN_DEFAULT_DROP_ALLOW_V4_PIN` / `SPEC` / `init_lan_default_drop_allow_v4()`；`LandscapeMapPath.lan_default_drop_allow_v4`；`maps/mod.rs` 生产/测试两处 init；两个 loader（`tc_lan_route.rs`、`xdp_lan_route.rs`）与 `tests/helper/map.rs` 加 pin；`set_lan_default_drop(paths, on, allow_v4)` 每次布防先清空旧条目再整批写入（LAN 地址变了不会留旧豁免），撤防一律清空。

控制面：

- `RouteTableDataplane::set_lan_default_drop(on, allow_v4)` 增加参数；`IpRouteService::set_lan_default_drop` 改成 `async`，调用时从 `ipv4_lan_ifaces` 收集**路由器自己的** LAN 地址：跳过 `WanReachable`（管理上行不是 LAN 入口，和 `get_ipv4_lan_cidrs` 同一口径）、跳过未指定/回环，去重后交给数据面。`wiring.rs` 9 处调用点补 `.await`（布防、撤防、启动补布防、释放回切全部覆盖）。
- 单测：`lan_default_drop_arms_with_lan_host_ips_only`（`RecordingRouteDataplane` 记录 `(on, allow)`），断言布防只带 `192.168.5.1`、不带管理上行 `10.0.0.220`。

220 验证（二进制 sha `3876128d…`，启动后 pin 出 `lan_default_drop_allow_v4`）：

1. 数据面 A/B（pinned 探针 + 隔离 veth，程序 id 1202）：开关关闭 `DROP=0 / ALLOW=0`；布防且白名单为空 `DROP=4`；白名单写入 `192.168.5.201` 后 `DROP=0 / ALLOW=4`；删掉白名单条目又回 `DROP=4`；撤防 `DROP=0`。
2. 控制面写白名单：`fallback_action=drop` 后停两个应用，25 秒内 scope `both_down` / version 64、flow `last_error=both_down_drop` / rev 37，`lan_default_drop` `Found 1 element`，`lan_default_drop_allow_v4` 自动出现 `key: c0 a8 05 01`（`192.168.5.1`）。探针 ping `.201` → `DROP=3`；ping `.1`（先给 netns 补静态邻居，否则 ARP 不出包）→ `DROP=0 / ALLOW=3`，日志 `ALLOW lan default v4 to router by drop switch: 192.168.5.1`。
3. 恢复：起 sing-box → `standby_active` / version 65 / map 清空、drop 日志停止增长；起 mihomo + `POST /scopes/{id}/failback` → `normal` / version 66 / flow rev 39，两张 map 都是 `Found 0 elements`。
4. 单测/clippy：`cargo test -p landscape-core --lib` 161 passed（含新用例）、`-p landscape-webserver` 68 passed + 1 ignored，`clippy --all-targets` 仅剩既有 `bool_assert_comparison`（`impact.rs` 的 `was_enabled`）。

清场：删 veth `ta`、netns `probe`、pinned 探针与 `/tmp` 脚本，`Device "ta" does not exist`、两张 map 均 `Found 0 elements`、磁盘 75%。

#### Step 3.5.4b：drop 期间保留路由器自身 IPv6 地址（2026-12-08）

v4 白名单只覆盖 v4 客户端；SLAAC-only / v6-only 客户端在 `drop` 期间被整体丢弃，仍只能回 PVE 控制台撤销。补 v6 对等豁免表：

数据面：

- `lan_default_drop_allow_v6` 为 `BPF_MAP_TYPE_ARRAY`，只有一个元素（key 0），value 是 `struct lan_default_drop_allow_v6_table`（16 条 `struct in6_addr`，256 B）。每包一次 lookup，随后常量展开的逐条比对（`ip_addr_is_zero_in6` 跳空条目、`ip_addr_equal_in6` 命中即 OR 累加），未用条目写全零。
- `tc_lan_ingress_route.bpf.c` v6 分支与 v4 同构，但命中后**直接 `return TC_ACT_UNSPEC`**而不是"打日志继续原路径"：豁免表只放路由器自己的 LAN 地址，包本就终止于本机，交给本地栈即可。改这一条之前，S2（表里有地址）虽然打出了 `ALLOW`，ping 仍 100% 丢——因为 `rt6_lan_map` 为空，继续往下走的路由/缓存路径照样把包扔掉。
- Rust：`LAN_DEFAULT_DROP_ALLOW_V6_PIN` / `SPEC`（Array、k4、v256、max 1）/ `init_lan_default_drop_allow_v6()`；`set_lan_default_drop(paths, on, allow_v4, allow_v6)` 与 `sync_lan_default_drop_allow_v6()`（一次 `update` 写满 16 条，超出丢弃）；撤防清空。

控制面：`lan_host_addrs()` 从 `ipv6_lan_ifaces` 收 LAN 接口的地址，跳过 `WanReachable` 管理上行、未指定地址与 loopback，去重；WAN 侧地址不入表。

**link-local 不需要进表（220 实测修正）**：tc 入口对 `fe80::/10` 目标先按 `is_broadcast_ip6` 返回 `TC_ACT_UNSPEC`，包根本不进断网开关。实测布防 + 表全零时，到 `br-lan` 自己 link-local（`fe80::3067:9dff:fedb:6782`）的 ping 仍 0% 丢包且没有任何 `DROP`/`ALLOW` 日志；同一状态下到全局地址（`fd00:5::1`）就是 3/3 DROP。所以表里只需放配置过的 LAN 全局地址，link-local 天然豁免；曾按"v6-only 客户端只能靠 fe80 摸到路由器"加过从 `/proc/net/if_inet6` 兜底收集 link-local 的改法，实测后回退——它到不了开关，纯属无用代码。

两次改型与实机坑（同一天）：

1. 第一版用 HASH（key 16 B 地址、value u8）：pinned map dump 与 `bpftool map lookup` 都确认 key 存在，xlated 里程序引用的就是同一 map id，lookup 仍恒 NULL，v6 始终 DROP；未定论，改 ARRAY。
2. 第二版每个地址占一个 array 槽（key 槽位、value `in6_addr`）：**程序直接加载失败**，verifier log 报 `infinite loop detected at insn 574`（`for` 循环里每槽一次 `bpf_map_lookup_elem`，`continue` 路径让归纳变量状态不收敛）。表现为 `tc filter show dev br-lan ingress` 空、`bpftool prog show` 里没有 `tc_route6_lan_ingress`，LAN 侧 tc 整体没挂上——此时 v6 ping 反而"通"，因为包根本不进 BPF。教训：**`cargo check`/clippy 通过 ≠ 程序可加载**，卸载/重挂后必须确认 `tc filter show` 有 prog。
3. 第三版（当前）单元素表 + 一次 lookup + 展开比对：反汇编确认 16 条比对为直线代码（无回跳、`r1 |= r3` 累加），程序可加载。

数据面 A/B（官方 CLI 产物 `sha 8b4b0e38…`、br-lan ingress `tc_lan_ingress_route` id 3239）：

| 步 | 布防 | 表 | ping `fd00:5::1` | 日志 |
|---|---|---|---|---|
| S0 | 撤防 | 全零 | 100% loss | 无 |
| S1 | 布防 | 全零 | 100% loss | `drop_v6=3` |
| S2 | 布防 | 前 16 B 为 `fd00:5::1` | **0% loss** | `allow_v6=3` |
| S3 | 布防 | 全零（回退） | 100% loss | `drop_v6=3` |
| S4 | 撤防 | 全零 | 100% loss | 无 |

**控制面端到端：早前复现失败的真因不是 `Restart=always`，而是"有健康备位就不布防"**（2026-12-08 17:30 补齐）。

先用 `PUT /api/v1/services/lan_ipv6` 给 `br-lan` 配静态前缀（注意服务路由挂在 `/services` 前缀下，`/api/v1/lan_ipv6` 是 404）：`base_prefix=fd00::`、`parent_prefix_len=56`、group 同时带 `ra`/`na`（`pool_index=1`，0 号槽被 WAN 保留）、`ra_flag.managed_address_config=false`。配置生效后 `br-lan` 得到 `fd00:0:0:1::1/64`，`ipv6_lan_ifaces` 才有条目可收。

然后造一次真实窗口：停 sing-box 让 scope 没有健康备位、`fallback_action=drop`，用 `POST /apps/mihomo/kernel/upload?...&force=true` 起 `upload` 作业。采样结果：

| 阶段 | scope | `lan_default_drop` | `allow_v4` | `allow_v6` slot0 |
|---|---|---|---|---|
| `verifying` | `normal` | 0 | — | 全零 |
| `restarting`/`gating` | `manual_hold` / `maintenance_drop` | 1 | `c0 a8 05 01`（192.168.5.1） | `fd 00 00 00 00 00 00 01 … 01`（`fd00:0:0:1::1`） |
| `done` 后 | `normal` | 0 | — | 全零（撤防清空） |

netns 客户端（`fd00:0:0:1::50`，默认路由指 `fd00:0:0:1::1`）同一窗口内：ping 路由器全局地址 **0% loss** + `ALLOW lan default v6 to router by drop switch: fd00:…::1`；ping `fd00:99::1` **100% loss** + `DROP lan default v6 by drop switch`。v4 侧同样 `ALLOW`（`.1`）+ `DROP`（`1.1.1.1`）。释放后 `update_scope_actions` 记 `fallback_drop` / `restore_active=1`，两张表 0 条。

对照组：`active + standby` 健康时同一个 `upload` 作业走的是 `switch_to_standby`，`lan_default_drop` 全程 0 条、`allow_v4` 为空——`maintenance_fallback_drop` 只在"切备不可用"时才布防。早前直接 `systemctl stop` 两个 app 单元观察不到布防，是因为单元 `Restart=always` 一直在拉活，scope 根本没离开 `normal`；换成真实作业 + 无备位就立刻复现。

测完 `DELETE /api/v1/services/lan_ipv6/br-lan`，`br-lan` 回到只有 link-local，`allow_v6` 恢复单条全零表。

#### Step 3.5.5：切备成功自动回切（2026-12-08）

Step 3.5.1 的释放规则是"切流成功就保持接管方向"，实际语义是**升级主出口＝全家永久跑备位**：作业 `done` 之后 LAN 一直在 sing-box 上出网，用户不点 `failback` 就一直跑备。改成按动作分档：

- 判定抽成纯函数 `plan_maintenance_release(action_kind, success, before_active, current_active, restore_active) -> ReleasePlan`，四档：

  | 情形 | 计划 |
  |---|---|
  | `switch_to_standby` 成功，`before_active` 有值且 ≠ 当前 active | `AutoFailback`：回切 `before_active`，事件 `maintenance_end` 带 `auto_failback:true` |
  | `switch_to_primary` 成功 | `Keep`：保持主位，不撤销用户在窗口里的主动提主 |
  | `fallback_direct` / `fallback_drop` 成功且 `restore_active=1` | `Restore`：按 `restore_active_on_success` 切回 |
  | 作业失败，或当前 active 已经指着 `before_active` | `Revert` / `Keep` |

- `AutoFailback` 失败（回切目标 `ready_egress` 不过）时**不把动作行记 `failed`**：保持备位、清 `maintenance`、写 `maintenance_end`（`reason=maintenance_auto_failback_failed`，detail 带 `target` 与 `error`、`auto_failback:false`），动作行仍是 `success`；同时把 scope 的 `last_reason` 改写成 `maintenance_auto_failback_failed`（`set_scope_reason` 重读版本再 CAS，因为清维护标记本身会 +1 版本）。早先只写事件不写 `last_reason`，界面读到的是 `kernel_upgrade`，会误判"维护还在进行"。`Keep` 分支同理补写 `last_reason=maintenance_end`，并写 `maintenance_end`（detail 带 `kept`、`auto_failback:false`），前端才有"维护结束但仍在备位"的可判据。
- 新增单测：`release_plan_reverts_after_failure_and_restores_fallbacks`、`release_plan_failbacks_after_standby_window_but_not_after_promotion`、`restore_state_for_collapses_to_normal_only_on_the_primary`。

220 验证（二进制 sha `5d495ae8…`，`cargo test -p landscape-webserver --bins` 71 passed + 1 ignored，clippy 仅剩既有 `bool_assert_comparison`）：

两个 `upload` 作业在同一版本上连开两次窗口（官方字节 `fb4fd08d`、官方字节追加 1 字节的 marker `6edea343`）——同字节会被 `skipped` 拦掉，追加 1 字节才产生不同 sha：

| 项 | 实测 |
|---|---|
| 窗口内 | `maintenance_switch(kernel_upgrade, normal→standby_active)`、`maintenance=true`、version +2 |
| 作业 | 两次 `done`、`egress_after=true`，`downtime_ms=2522` / `2605` |
| 释放 | `maintenance_end(standby_active→normal)`，scope `normal`/mihomo/`maintenance=false`，**无需手动 failback**；version 70 → 74 → 78 |
| 动作行 | 两行 `switch_to_standby` / `before_active=mihomo` / `switched_to=mihomo` / `success` |
| 收尾 | 磁盘 sha `5b6644c4…`（官方）、`mihomo -v` 无尾标；三服务 active、LAN map 16 条、两张 drop map 0 元素、7891 出网节点 IP |

`AutoFailback` 失败分支的实机补测（2026-12-08，二进制 `2e7cdd66…`）：

造法不写库、也不打断自己出口：`ready_egress` 只认 `wiring.state == "active"` + WAN 路由（`wiring.rs:1494`），而 `state` 由 `running && tun_present` 派生。所以让应用在 `restarting` 之后进程活着、把它的 TUN 拆掉（`ip link del landscape-tun`），产品自己就观测到"数据面没接上"。

| 项 | 实测（job `e0d2851c-a6e8-4c5e-9ae5-cc9718243891`） |
|---|---|
| 窗口内 | t=5.22s `normal`/mihomo → `standby_active`/sing-box、`maintenance=1`、`kernel_upgrade`、v 122 |
| 注入 | t=6.18s `restarting` 拆 TUN，`gating` 时 TUN 已不存在、wiring 仍 `active`（同步未跑） |
| 作业 | t=8.02s `done`、`downtime_ms=2521`、`egress_after=true` |
| 释放 | `ready_egress` 失败 → wiring `degraded`、scope 停在 `standby_active`（active=sing-box）、`maintenance=false`、`last_reason=maintenance_auto_failback_failed`、v 124 |
| 事件 | `maintenance_end` / `maintenance_auto_failback_failed` / `result=success`，detail `{"auto_failback":false,"error":"maintenance target mihomo 当前状态为 degraded，不是 active","target":"ad0149ea…","kept":"695a0f2d…"}` |
| 动作行 | `switch_to_standby` / `before_active=mihomo` / `switched_to=sing-box` / `success`（未被误记 `failed`） |

同一次补测还验了两点：① 修复前 `last_reason` 停在 `kernel_upgrade`（v 只 +1，来自清维护标记），修复后 v 122 → 124 且 `last_reason` 换成失败原因；② 失败后 220 的还原路径是"`upgrade stable force` 重装官方内核（顺带重启 mihomo 重建 TUN）+ 显式 `failback`"，还原后磁盘 `5b6644c4…`、三服务 active、两张 drop map 0 元素、出口节点 IP 不变。

#### Step 3.5.6：窗口内应用重启被误判成"未迁移"（2026-12-08）

补 `active + direct` / `active + drop` 两格时暴露的缺陷：窗口在 4–5 秒内自己结束，`last_reason` 从 `maintenance_direct` / `maintenance_drop` 跳成 `migration`，释放落到 `Keep`（`maintenance_end` detail 只有 `kept`，没有 target），`drop` 的撤防也因此走了 `Keep` 分支——表面上"矩阵通过"，`Restore` 路径实际没被验证到。

根因不是释放规则，而是 wiring 回填：mihomo 在 `installing` / `restarting` 阶段被重启，`on_app_started` → backfill → `ensure_default_scope`，后者见 `scope.active_egress.is_none()` 就按"新部署还没迁移"写 `active=next_scope_egress`、`state=normal`、`reason=migration`。而 `manual_hold` 的 active 是维护接管**有意置空**的，于是窗口被判成正常态。

修法：

- 新增 `wiring_reconcile_should_skip(state, maintenance) -> bool`：`maintenance == 1` 或 `state ∈ {manual_hold, both_down}` 即跳过。`ensure_default_scope` 命中时直接 `return Ok(false)`，不动 scope。
- 单测 `wiring_reconcile_skips_maintenance_and_manual_hold` 覆盖 `normal/0`→false、`normal/1`→true、`manual_hold/0`→true、`both_down/1`→true、`standby_active/0`→false；`cargo test -p landscape-webserver --bins` 72 passed + 1 ignored。
- 副作用是刻意的：`manual_hold` 失败后 `maintenance` 已清、state 仍是 `manual_hold` 的 scope 不会被 reconcile 自动补回主出口，只能由用户显式 `failback` / `switch` 收口。

守卫上线（二进制 sha `c68752d7…`）后在 220 重跑三格矩阵，`fallback_action` 原值 `drop`，三格都用"官方字节 + N 字节"的 marker 保证每次都是真实安装 + 应用重启（同一 sha 会被 `skipped` 拦掉）：

| 格 | 窗口内接管 | 窗口内重启后 | 作业 | 释放 | 动作行 / 事件 |
|---|---|---|---|---|---|
| `active + standby`（备位 sing-box 健康） | `standby_active` / sing-box / `maintenance=1` / `kernel_upgrade`，v 94→96 | 5.74s `restarting`、6.98s `gating` 都仍是 `standby_active`+`maintenance=1` | `done`、`downtime_ms=2584`、`egress_after=true` | `maintenance_end(standby_active→normal)` → `normal` / mihomo / `maintenance=false`，v 98 | `switch_to_standby` / `before_active=mihomo` / `success`；`auto_failback` 生效，无需手动 failback |
| `active + direct`（先停 sing-box 造无健康候选） | `manual_hold` / active 空 / `maintenance_direct` / `maintenance=1`，v 99→101 | 5.53s `installing`、5.72s `restarting`、6.74s `gating` 全程 `manual_hold`+`maintenance=1`，**没有再出现 `migration`** | `done`、`downtime_ms=2571`、`egress_after=true` | `maintenance_end(manual_hold→normal)` → `normal` / mihomo / `maintenance=false`，v 103 | `fallback_direct` / `fallback_action=direct` / `restore_active=1` / `success`；事件 `maintenance_fallback` + `maintenance_end` |
| `active + drop` | `manual_hold` / active 空 / `maintenance_drop` / `maintenance=1`，v 103→105 | 5.58s `restarting`、6.62s `gating` 仍是 `manual_hold` / `maintenance_drop` | `done`、`downtime_ms=2689`、`egress_after=true` | 撤防后两张 map 都由 1 元素回到 0 元素；`normal` / mihomo / `maintenance=false`，v 107 | `fallback_drop` / `fallback_action=drop` / `restore_active=1` / `success` |

`drop` 格窗口内（`installing`/`restarting` 期间）实测 `lan_default_drop=1`、`lan_default_drop_allow_v4=1`（LAN 白名单一条，对应 `192.168.5.1`），释放后两张表都归 0。三格共用一条 1.19.34 内核，测完用 `upgrade stable force` 把磁盘还原成官方字节 `5b6644c4…`（`61948030 B`）。

#### Step 3.5.7：多 scope 矩阵的可实施性核查（2026-12-08）

原待办"再建一条 scope 跑矩阵"在 220 上先验了一遍**能不能建**，结论是不能，而且不是操作姿势问题。三处断点与代码位置记在 [scope-failover.md](scope-failover.md) §1.2；这里的实测过程：

1. 直插 `scope_ownership`（`scope_kind='group'`、`scope_ref='p48-test'`、`preferred/active=mihomo`、`standby=sing-box`）+ 一条 `pending` 的 `system_flow`，`GET /api/v1/scopes` 立刻列出两条，读侧不排斥。
2. `POST /api/v1/scopes/{新id}/switch {"to":"standby"}` → **409 `E_SYSTEM_FLOW_PUBLISH_FAILED`**，message `system_flow update failed: … (code: 2067) UNIQUE constraint failed: system_flow.flow_id`。原因是 app TUN 出口的发布路径固定写 `flow_id = 0`，而默认 scope 已占着 0 槽。
3. 同一 scope 紧接着切回主用被 `E_FAILOVER_COOLDOWN` 挡下（冷却计数按 scope 记，单 scope 行为一致）。
4. 全程默认 scope 未被扰动：`active=mihomo`、`state=normal`、`version=217`，`system_flow` 仍是 `flow_id=0` / `compiled_revision=103` / `state=active`。
5. 收尾删掉插入的两行，回到 1 条 scope + 1 条 flow，与操作前逐字段一致。

**顺带发现一处与实现注释不符的落库行为**（同一脚本两次复现，不同 scope_id）：

- `apply_scope_switch` 的发布失败分支会执行"把 scope 行写回旧出口"，并写一条 `failover_event`，detail 是 `{"error": "...UNIQUE constraint failed: system_flow.flow_id", "restored": true}`；
- 但紧接着读 `scope_ownership`：`active_egress=sing-box`、`state=standby_active`、`last_reason=manual_switch`、`version=2`——**仍停在切过去的那一侧**，`restored` 标记与实际行不一致；
- 面板日志里没有 `failed to restore scope after publish error`（即那条 `update_many` 既没报错、也没落效），暂未定位，先记为待查缺陷：下次动这块时补一条"发布失败必须回滚 scope 行"的单测，再决定是 `UpdateMany` 的写法问题还是别处覆盖。

结论：多 scope 矩阵从"验收项"降级为"实施项"——需要先补建 scope 入口、按 scope 收窄的 CIDR、以及 `flow_id` 的按 scope 分配（含把 TUN 默认流从 0 槽解耦），才谈得上跑矩阵。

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
- `JobState.sha256` 是升级包/上传字节哈希，不是盘上内核哈希。新增 `target_sha256`：`prepare_upgrade` / `prepare_upload` 对 `.kernel-next` 计算二进制 sha，`prepare_rollback` 复用备份 sha；`reconcile` 只拿 `target_sha256` 比对目标二进制，旧作业没有该字段时才退回版本比对。否则 `installing` 中断、磁盘已是目标版本且服务健康时，会被包哈希误判成 `job_not_applied` 并错误记 `failed + rolled_back=1`。
- `set()` 记录调用前后的 `stage`，阶段变化时强制 `save_job`，进度刷新仍按 1 秒节流。`backing_up` 后 1 秒内连续经过的 `quiescing`/`installing`/`restarting`/`gating` 不再被节流吞掉；面板被杀后不会读回旧阶段、误判成“停服前失败”。
- `impact::restore` 处理“当前值已等于 `was_enabled`”的项时按成功，而不是 skipped；全部项处理完即删除 `impact_snapshot.json`，避免快照删不掉、`pending_restore` 永久为 1。
- `reconcile` 的硬检查通过后，只要目标或 `from` 二进制已成为当前运行版本，就调用 `impact::restore`。`quiescing` 之外的中断（`installing`/`restarting`/`gating`/`rolling_back`）也不会把引用永久留在 disabled。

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

2026-12-06 Step 7 深挖又修了 5 个只在真机中断场景暴露的缺陷：

1. 阶段迁移被进度节流吞掉：`backing_up` 后 1 秒内经过的 `quiescing`/`installing`/`restarting`/`gating` 没写进作业文件，面板重启读回旧阶段，误判成“停服前失败”；修法是 `set()` 在 `stage_changed` 时强制落盘。
2. 作业互斥缺失：`app_install`/`app_start`/`app_stop`/`app_disable`/`app_uninstall`/`app_enable`/`app_reenable` 共用 `ensure_lifecycle_allowed`，作业 `running=true` 或 `stage=reconciling` 时返回 `409 E_APP_MAINTENANCE: {job_kind} 作业停在 {stage}，请先完成核对或等待作业结束`。
3. 包哈希被当成二进制哈希：`JobState.sha256` 存的是升级包/上传字节哈希，`reconcile` 却拿它比对盘上二进制；改用 `target_sha256` 后，`installing` 中断且磁盘已是目标版本、服务健康时可以正确判 `done`。
4. `impact::restore` 把已恢复项当 skipped，快照永远删不掉、`pending_restore` 永久为 1；改为已恢复项按成功，全部处理完删除快照。
5. `rolling_back` 中断后旧逻辑一律记 `failed + rolled_back=0`，即使旧内核已经换回并健康运行；现在按 `actual_is_from && checks_ok && job_kind=="upgrade"` 记 `rolled_back=1`，错误文案明确区分“旧内核已恢复并运行”和“未自动继续”。

6 个阶段杀面板矩阵（220，mihomo，影响面 total=9：7 条静态 NAT + 1 条 Flow + 1 条目的 IP；其中 `ls-impact-test` 是测试前就 disabled 的遗留项，`ls-impact-0..5`、Flow、目的 IP 共 8 条为 active 引用）：

| 中断阶段 | 重启后处理 | 终态 | 引用与服务 |
|---|---|---|---|
| `backing_up` | `load_job` 直接判停服前失败，不进 `reconciling` | `failed`、`interrupted_stage=null`、`rolled_back=0` | 服务保持 active；引用未动 |
| `quiescing` | `reconcile` 做中止补偿 | `failed`、`interrupted_stage=quiescing`、`rolled_back=0` | 9 条全部处理完，8 条恢复 enabled，`ls-impact-test` 保持原 disabled；`pending_restore=0`，快照删除 |
| `installing` | `reconcile` 核对目标二进制与硬检查 | `done`、`interrupted_stage=installing`、`rolled_back=0` | 同上：9 条处理完，8 条 enabled，快照删除；mihomo active/listening |
| `restarting` | 同上 | `done`、`interrupted_stage=restarting`、`rolled_back=0` | 同上；mihomo active/listening |
| `gating` | 同上；升级前出口通，复验出口 | `done`、`interrupted_stage=gating`、`rolled_back=0` | 同上；mihomo active/listening |
| `rolling_back` | 旧内核已换回并健康，`reconcile` 按 upgrade 记已回滚 | `failed`、`interrupted_stage=rolling_back`、`rolled_back=1`、`error=“自动回滚过程中面板重启；旧内核已恢复并运行，本次升级按失败记录”` | 同上：9 条处理完，8 条 enabled，快照删除；mihomo active/listening，版本 1.19.34 |

维护窗口互斥实测：作业停在 `checking` 时，`POST /start`、`POST /stop`、`POST /disable` 均返回 409，body 为 `E_APP_MAINTENANCE: upgrade 作业停在 checking，请先完成核对或等待作业结束`。`install`、`uninstall`、`enable`、`reenable` 未逐一真实调用，但代码路径已插入同一个 `ensure_lifecycle_allowed` helper，单测 `maintenance_guard_blocks_running_and_reconcile_only` 覆盖 `running` 与 `reconciling` 两种拦截条件。

仍未做的 Step 7 项：scope 维护接管已于 2026-12-08 接入（见 Step 3.5），`update_scope_actions` 已有写入路径并有单测覆盖判定与释放规则，`fallback_drop` 的真实丢包目标也已实现并在 220 验证；`active + standby` / `active + direct` / `active + drop` 三格已于 2026-12-08 全部实机跑通（见 Step 3.5.6）。上传/回滚失败且服务原本未运行时，`swap_in` 只替换不启动，是否应自动启动仍待拍板。

2026-12-08 `active + standby` 维护矩阵（220，升级活跃 mihomo）：

第一批（旧释放规则，job `98b17d42`，`upgrade stable` 还原官方 `v1.19.34`）：

| 项 | 实测 |
|---|---|
| 窗口内接管 | `normal`/mihomo → `standby_active`/sing-box，动作行 `switch_to_standby`，`maintenance=true` |
| 作业 | `done`、`rolled_back=false`、镜像 `ghfast.top`、`downtime_ms=2604`、`egress_before/after=true` |
| 释放 | `maintenance_end`（detail `kept`），按旧规则**停在备位**、`last_reason=kernel_upgrade` |
| 收尾 | 手动 `POST /scopes/{id}/failback` → `normal`/mihomo/version 70 |

这一批暴露的问题：升级主出口的结果是全家永久跑在备位上，用户不点 failback 就一直跑备。释放规则改成“`switch_to_standby` 成功自动回切原 active”后复测（两个 `upload` 作业 `fb4fd08d` marker、`6edea343` 官方字节，用来在同一版本上连续开两次窗口）：

| 项 | 实测 |
|---|---|
| 窗口内接管 | 每次都是 `normal` → `maintenance_switch(kernel_upgrade, normal→standby_active)`，`maintenance=true` |
| 作业 | 两次都 `done`、`egress_after=true`，`downtime_ms=2522` / `2605` |
| 释放（新规则） | `maintenance_end(standby_active→normal)`，scope 回 `normal`/mihomo/`maintenance=false`，version 70 → 74 → 78；无需手动 failback |
| 动作行 | 两行都 `switch_to_standby` / `before_active=mihomo` / `switched_to=mihomo` / `success`（旧规则那行 `switched_to=sing-box`） |
| 收尾核对 | 磁盘 sha `5b6644c4…`（官方）、`mihomo -v` 无尾标；三服务 active、`rt4_lan_default_map` 16 条、两张 drop map 0 元素、7891 出网为节点 `45.32.139.184` |

### Step 8：`update_jobs` 落库

- `JobState` 新增 `job_id`；三条入口在 `start_job` 生成 UUID，JSON 一并保存，旧作业按 `app-<key>-legacy-<started_at>` 派生。
- `save_job` 先同步写 `kernel-job.json`（阶段迁移必须立刻可见），再向无界队列投递快照；后台单任务串行 upsert `update_jobs`，避免多个阶段并发写把 `installing` 洗回 `checking`。
- DB 写失败只 `tracing::warn!`，不返回给作业；数据库坏了不能让升级停在中途。
- 只写阶段变化和终态，不写 400ms 进度：一个十分钟作业不往 `update_jobs` 灌上千条同阶段行，减少 WAL 与队列压力。
- `created_at` 只在首次插入时写，后续更新用 `ActiveValue::NotSet`，不把审计起点一路推到现在。
- DDL 约束的瞬时态修正：`prepare_*` 的 `done + skipped` 可能早于 `finish`，镜像层补 `finished_at`；`reconciling` 缺 `interrupted_stage` 时补 `installing`，否则整行会被 CHECK 拒绝。
- 退出条件：三种 `job_kind` 各写一行；`upgrade` 的 `channel` 为 `stable`/`preview`，`rollback`/`upload` 为 `NULL`；终态 `finished_at` 非空；`created_at` 不随阶段更新变化。
- 220 实测（面板 `b543509d`，SQLite `/root/.landscape-router/landscape_db.sqlite`）：`upgrade` 行 `channel=stable`、`done`、`progress=100`、`created_at=1796547106`、`updated_at=finished_at=1796547293`；`rollback` 行 `channel=NULL`、`done`；`upload` 同字节行 `channel=NULL`、`done`、`skipped=1`；垃圾上传行 `failed`、`rolled_back=0`、`finished_at` 非空。`update_scope_actions` 仍为 0。

## 3. 代码触点

| 位置 | 现状 | 改法 |
|---|---|---|
| `landscape-webserver/src/apps/kernel.rs:122` | `JobState` 无 `job_kind`/`interrupted_stage`，`channel` 是 `String` | 补字段，`channel` 改 `Option<String>` |
| `landscape-webserver/src/apps/kernel.rs` `save_job` | 已改为 JSON 同步写 + DB 非阻塞入队；后台串行 upsert `update_jobs` | DB 失败只记日志；只跟阶段/终态；`created_at` 首次后不改；瞬时 `done`/`reconciling` 满足 CHECK |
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
  - 已满足：`start_job` 为三条入口生成 `job_id` 并投递首行；`set` 在阶段变化/终态投递更新；单测 `update_jobs_mirror_accepts_all_three_entries` 覆盖 `upgrade`（`stable`）、`rollback`（`NULL`）、`upload`（`NULL`）。
- 正常成功路径能看到 `restarting` 和 `gating`，不再只在失败路径出现。
- `reconciling` 必带 `interrupted_stage`，且三种中断类型判定正确。
- 前端不再从 `channel` 推断回滚/上传。
- 220 上升级、回滚、上传、重启恢复全部通过，且不误触发 failover。
