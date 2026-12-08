# Landscape 总进度

> **唯一进度入口。** 阶段状态、做完的条目、剩余项、最近流水都只写这里；各设计文档只留契约与结论，不再追加实施过程。
> 契约与验收标准仍在 [README.md](README.md) 的“当前状态”表与各专题文档。

最后更新：2026-12-09 02:05（工作区 `d0bd994f` + 本轮改动，待推；220 现役产物 `3a989291`）

## 1. 阶段状态

| 阶段 | 状态 | 一句话 | 剩余 |
|---|---|---|---|
| Phase 1 数据模型与只读观测 | ✅ 已实现 | 四表迁移、mihomo 回填、只读 API、旧 Flow 诊断 | 无（只读影子，本就不发布真实 Flow） |
| Phase 2 SystemFlow 与应用 TUN 默认 LAN | ✅ 已实现（核心） | preview/publish、`lan_default_redirect`、手动 switch/failback/takeover、重启保持 | `app_stop` / `app_uninstall` 未接 quiesce |
| Phase 3 Scope 状态机与自动故障转移 | 🟡 部分 | 手动四动作、10s 硬健康自动切备、`both_down` 直连/布防、flapping 锁定、v6 豁免（数据面 + 控制面） | 主动探测、每轮 `proxy_ready` |
| Phase 3.5 更新维护作业 | 🟡 部分（八块收口 + 多 scope 三步） | 三入口 `update_jobs`、阶段迁移、`reconcile`、矩阵 standby/direct/drop、自动回切、`last_reason`、窗口内重启守卫、出口页提示、v6 控制面端到端；多 scope 数据面 + 成员控制面 + 发布收窄均已就位 | 多 scope 分流矩阵未跑、`standby == active` 展示口径 |
| Phase 4 只读展示页 | 🟡 部分 | `/network/egress` 只读页：KPI、Scope 事实、接线健康、24 条事件、15s 轮询 | 事件“显示全部”、TUN 详情页、拓扑图 |
| Phase 5 sing-box TUN 双活 | ✅ 已实现（核心） | `singbox-tun`（与 mihomo 的 `mihomo-tun` 同规则命名）、wiring 回填、挂备、自动切备、stop 撤数据面、Reality 节点链路 | 无 |
| Phase 6 全应用能力清单 | ⬜ 未开始 | — | manifest 引擎、新应用接入检查 |

工程门禁：✅ `fmt` + workspace 级 `clippy --all-targets -D warnings` 已进 CI（PR #18）；✅ 220 跑官方 CLI 产物（当前 `3a989291`，63,252,832 B）。

## 2. 已完成（按轮次，只记结论）

| 日期 | 结论 | 证据指向 |
|---|---|---|
| 2026-12-08 | Phase 3.5 维护接管八块收口：`fallback_drop` 真实断网、路由器自身地址 v4/v6 白名单、切备成功自动回切、窗口内重启不再改写 scope、`AutoFailback` 失败分支 + `last_reason`、出口页提示 | 台账 GW-40～47 |
| 2026-12-08 | v6 豁免端到端：数据面 S0–S4 A/B + 真实 `upload` 窗口控制面（`allow_v6` 写 `fd00:0:0:1::1`、ALLOW/DROP 双向命中） | 台账 GW-47 / DP-99 / DP-100 / DT-476 |
| 2026-12-08 | CI 升为 workspace 级 `clippy --all-targets`，修 3 处测试 lint，PR #18 → `main@55cc76d3` | 台账 DT-483 / WT-98 |
| 2026-12-08 | 多 scope 核查：判为**实施项**（三条断点：无建入口 / 全 LAN CIDR / LAN 默认出口单例），默认 scope 未受扰动 | 台账 DP-101 / DT-487 |
| 2026-12-08 | 多 scope 断点 3 复核：`flow_id` 唯一约束只是表象，真因是 `lan_only_default` 全局单例（`wan.rs:86` `find` 取唯一、`wiring.rs:1254` 主动清另一条）；多 scope 须先补数据面按 CIDR 的 TUN 目标集合 | 台账 DT-487；`scope-failover.md` §1.2 |
| 2026-12-08 | 发布失败回滚修复：真因是 `Model → ActiveModel` 转换后只有显式赋值的列进 SET，回滚只写了 `updated_at` 却报成功；改逐列快照写回，事件 `restored` 记实际结果，220 实测切备 409 后行回到 `mihomo/normal/v1` | 台账 DT-484 / DT-486 |
| 2026-12-08 | 补 DB 级单测基座（`sqlite::memory` + 逐列 DDL）：webserver 单测 75 passed，覆盖“整行回滚生效”与“零行必须报 false” | 本页 §5；台账 DT-486 |
| 2026-12-08 | 多 scope 数据面就位：新增 `rt4_lan_scope_map`（LPM trie，key=客户端源地址 CIDR，value=`route4_target_info`），LAN ingress 在 flow 0 时先按 saddr 查 scope 表、命中即算 `has_lan_default`（抢在目的缓存之前）；Rust 侧 pin/spec/init + 整表替换写入函数 + 3 条单测。220 实测：map 参数与骨架一致，最长前缀命中（`10.99.7.77→/24`、`10.99.9.77→/16`）、域外不命中、清理后为空；现役 4215 程序 `map_ids` 已含该表 | `main@eed59b61`；台账 DT-488 / DT-489 / WT-100 |
| 2026-12-08 | 多 scope 成员控制面：新增 `scope_cidr` 表（成员单独落表，不复用 `scope_ref`），`POST /scopes` / `PUT /scopes/{id}/cidrs` / `DELETE /scopes/{id}`，`GET` 回 `ipv4_cidrs`；校验 `E_SCOPE_CIDR_INVALID`（网段形式、1..=32、主机位零）/`E_SCOPE_CIDR_OUTSIDE_LAN`/`E_SCOPE_OVERLAP`（跨 scope 区间重叠）/`E_SCOPE_EGRESS_UNSUPPORTED`（只认 active 的 app TUN）/`E_SCOPE_READONLY`。`rebuild_lan_scope_map` 按库整表重灌，启动改为逐 tick 重试直到 `entries == members`（首版启动回填跑得太早，实测 `entries=0 members=1`） | `main@a4ffe8e1`；台账 DT-497 / DP-104 |
| 2026-12-09 | 多 scope ③ 发布收窄：`publish_mode` 三态（`lan_default_redirect`/`flow_match`/`lan_scope_redirect`），非默认 scope 发布**不造 `flow_configs`**，只写 `system_flow` 指针（`flow_id`/`flow_config_id` 置 NULL）+ `match_summary_json` + 整表重灌 LPM；`scope_publish_cidrs` 非默认取成员、空则拒；`keeps_published_scope_redirect` 防健康刷新打回 `pending`；`create_scope` 事务化写影子行（`readonly=1`）；`DELETE` 只挡真 flow，redirect scope 直接删并回灌 map | 220 `3a989291`；`scope-failover.md` §1.4；台账 DP-105 / DT-500 |
| 2026-12-09 | 应用 TUN 强关联命名：`mihomo-tun` / `singbox-tun`（mihomo profile 与 sing-box config 均硬写），迁移 `m20261209_010000_app_tun_iface_names` 改 `app_wiring.iface_name`（`link_id` 不变）；`tun_link`/probe 先新后旧（旧名打 warn），建 scope 加命名守卫（名字不符 → `422 E_SCOPE_EGRESS_UNSUPPORTED`）；220 重写 profile 后真的建出两个新名、两出口 `active`、默认 scope 回到 `normal/mihomo` | 220 `3a989291`；`scope-failover.md` §1.5；台账 DT-505 / DT-506 |

## 3. 剩余项（按优先级）

| # | 项 | 性质 | 下一步动作 |
|---|---|---|---|
| 1 | 多 scope 分流矩阵 | 验收 | 三步已全部落地（① `rt4_lan_scope_map` ② `scope_cidr` + `/scopes` ③ `lan_scope_redirect` 发布收窄，见 §2）。下一轮用真实客户端源地址（或 netns）打 `tc_route4_lan_ingress`，验证 A 段走 sing-box、B 段仍走默认 mihomo，并对照 `flow_match_map` 未被污染。依据：`scope-failover.md` §1.2–§1.4、台账 DP-105 |
| 2 | `app_stop` / `app_uninstall` 接 quiesce | 缺口 | 与 Phase 3 主动探测一并排 |
| 3 | 主动探测 / 每轮 `proxy_ready` | 缺口 | Phase 3 收尾项 |
| 4 | Phase 4 事件“显示全部”/TUN 详情/拓扑 | 缺口 | UI 轮次 |
| 5 | Phase 6 manifest 引擎 | 未开始 | — |
| 6 | 220 历史备份与旧脚本清理 | 卫生 | 矩阵类验收不再依赖后再删（当前留 `bak-v6arr-*` 作退路） |

## 4. 220 运行态（最近核对 2026-12-09 02:00）

- 三个单元全部 active；现役二进制 `3a989291`（63,252,832 B，官方 CLI 打包，远端回读 sha 一致）。
- 出口网卡：`mihomo-tun`（ifindex 159，`198.18.0.1/30`）、`singbox-tun`（158，`198.19.0.1/30`），旧名已消失；`app_wiring` 两行 `iface_name` 已迁移为新名、`state=active`、`tun_present=true`。
- 迁移记录：`m20261209_010000_app_tun_iface_names`、`m20261208_230000_scope_cidr`、`m20261208_010000_scope_action_switch_to_primary`。
- 唯一 scope 仍是 `default_lan`：`normal` / active=mihomo / `flow_id=0` / `readonly:true` / `last_reason=both_down_recovered`；`flow_configs` 0 行；LAN 默认 16 槽、`flow_match_map` 0 条、`rt4_lan_scope_map` 0 条。
- 验收事实（本版）：残留 redirect scope `0f89cb23` 直接 `DELETE` 200（`map_entries:0`）；新建 group scope `p53-v5` → 201 + map 1 条 → preview `lan_scope_redirect`/`singbox-tun` → publish `flow_id:null`/`flow_config_id:null`/`map_entries:1` → `PUT cidrs` 变 2 条 → `DELETE` 200 + map 0 条；全程默认 scope/16 槽/`flow_match_map` 未扰动。
- 升级窗口（`e85a1a15` → `3a989291`）`app_wiring` 未再掉 `degraded`：probe 新旧名兼认生效。

## 5. 最近流水（只留最近 5 条，更早的看 §2 与台账）

- 2026-12-09 02:00 220 换装 `3a989291` 并跑完多 scope ③ 全链（create→preview→publish→PUT cidrs→delete）与残留 scope 清理，全绿；升级窗口 `app_wiring` 保持 `active`。
- 2026-12-09 01:55 门禁：webserver 80 passed / 1 ignored、migration 35 passed、`clippy -p landscape-webserver --all-targets -D warnings` 绿；构建 LTO 14m55s。
- 2026-12-09 01:45 220 换装 `e85a1a15` 后暴露两件事：probe 只认新名把 `app_wiring` 打 `degraded`（无数据面故障）、`GET /apps/{kind}/profile` 回写清空导入节点；前者改新旧名兼认、后者用 `profile.json.pre-dns-120351` 复原（台账 DT-505 / DT-506）。
- 2026-12-09 01:20 应用 TUN 改名（`mihomo-tun` / `singbox-tun`）落地：迁移改写 wiring、`compile.rs`/`singbox.rs` 硬写新名、`tun_link` 新旧兼认、建 scope 命名守卫；220 重写 profile 后真的建出新名网卡。
- 2026-12-09 00:40 多 scope ③ 实机验收：非默认 scope 发布走 `lan_scope_redirect`（`flow_id:null`）、`flow_configs` 仍 0、`PUT cidrs` 摘要与 map 同步收窄；`DELETE` 对已发布 redirect scope 回 409（无回滚 API），改守卫为只挡真 flow（台账 DP-105）。
