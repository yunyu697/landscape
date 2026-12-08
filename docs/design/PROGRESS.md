# Landscape 总进度

> **唯一进度入口。** 阶段状态、做完的条目、剩余项、最近流水都只写这里；各设计文档只留契约与结论，不再追加实施过程。
> 契约与验收标准仍在 [README.md](README.md) 的“当前状态”表与各专题文档。

最后更新：2026-12-08 22:45（`main@eed59b61`；220 现役产物 `69d286d3`）

## 1. 阶段状态

| 阶段 | 状态 | 一句话 | 剩余 |
|---|---|---|---|
| Phase 1 数据模型与只读观测 | ✅ 已实现 | 四表迁移、mihomo 回填、只读 API、旧 Flow 诊断 | 无（只读影子，本就不发布真实 Flow） |
| Phase 2 SystemFlow 与应用 TUN 默认 LAN | ✅ 已实现（核心） | preview/publish、`lan_default_redirect`、手动 switch/failback/takeover、重启保持 | `app_stop` / `app_uninstall` 未接 quiesce |
| Phase 3 Scope 状态机与自动故障转移 | 🟡 部分 | 手动四动作、10s 硬健康自动切备、`both_down` 直连/布防、flapping 锁定、v6 豁免（数据面 + 控制面） | 主动探测、每轮 `proxy_ready` |
| Phase 3.5 更新维护作业 | 🟡 部分（八块收口） | 三入口 `update_jobs`、阶段迁移、`reconcile`、矩阵 standby/direct/drop、自动回切、`last_reason`、窗口内重启守卫、出口页提示、v6 控制面端到端；多 scope 的数据面已就位 | 多 scope 控制面（入口 + CIDR 配置 + 按 scope 收窄 match，见 §3）、`standby == active` 展示口径 |
| Phase 4 只读展示页 | 🟡 部分 | `/network/egress` 只读页：KPI、Scope 事实、接线健康、24 条事件、15s 轮询 | 事件“显示全部”、TUN 详情页、拓扑图 |
| Phase 5 sing-box TUN 双活 | ✅ 已实现（核心） | `landscape-tun2`、wiring 回填、挂备、自动切备、stop 撤数据面、Reality 节点链路 | 无 |
| Phase 6 全应用能力清单 | ⬜ 未开始 | — | manifest 引擎、新应用接入检查 |

工程门禁：✅ `fmt` + workspace 级 `clippy --all-targets -D warnings` 已进 CI（PR #18）；✅ 220 跑官方 CLI 产物（当前 `69d286d3`，63,015,616 B）。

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

## 3. 剩余项（按优先级）

| # | 项 | 性质 | 下一步动作 |
|---|---|---|---|
| 1 | 多 scope 能力 | 实施项（Phase 3.6 级） | ①数据面「按 CIDR 的 TUN 目标集合」✅ 已落地（`rt4_lan_scope_map`，见 §2）；②建 scope 入口 + CIDR 配置（含 `422 E_SCOPE_OVERLAP`）；③发布按 scope 收窄 match。②③ 齐了才跑矩阵。依据：`scope-failover.md` §1.2、台账 DP-101 / DT-487 / DT-488 |
| 2 | `app_stop` / `app_uninstall` 接 quiesce | 缺口 | 与 Phase 3 主动探测一并排 |
| 3 | 主动探测 / 每轮 `proxy_ready` | 缺口 | Phase 3 收尾项 |
| 4 | Phase 4 事件“显示全部”/TUN 详情/拓扑 | 缺口 | UI 轮次 |
| 5 | Phase 6 manifest 引擎 | 未开始 | — |
| 6 | 220 历史备份与旧脚本清理 | 卫生 | 矩阵类验收不再依赖后再删（当前留 `bak-v6arr-*` 作退路） |

## 4. 220 运行态（最近核对 2026-12-08 22:35）

- 三个单元 `landscape.service` / `landscape-app-mihomo` / `landscape-app-singbox` 全部 active；现役二进制 `69d286d3`（63,015,616 B，官方 CLI 打包，sha 经远端回读一致）。
- 新增 pin `/sys/fs/bpf/landscape/default/rt4_lan_scope_map`（`lpm_trie`，key 8B / value 8B / 256，`BPF_F_NO_PREALLOC`），当前 0 条（还没有 scope 成员）；现役 `tc_route4_lan_ingress`(id 4215, 7312B xlated) 的 `map_ids` 含该表。
- LAN 默认重定向未受扰动：`rt4_lan_default_map` 仍 16 个 flow-0 槽（目标 ifindex 154，即 mihomo TUN）；`lan_default_drop` 0 条（未布防）。
- 一条 scope `default_lan`：`normal` / active=mihomo / v217 / `last_reason=maintenance_end`；一条 `system_flow`：`flow_id=0` / `compiled_revision=103` / `active`。
- `GET /api/v1/scopes` 仍 `readonly:true`；`/api/v1/system_flows` 仍 404（既定）。

## 5. 最近流水（只留最近 5 条，更早的看 §2 与台账）

- 2026-12-08 22:35 220 换装 `69d286d3`（active，sha 回读一致）；`rt4_lan_scope_map` 已 pin（lpm_trie 8/8/256），LPM 探针四条全 PASS，LAN 默认 16 槽与 drop 未布防保持不变。
- 2026-12-08 22:10 release 打包 `69d286d3`（63,015,616 B，官方 CLI，LTO 16m32s）；`cargo fmt` + `clippy -p landscape-ebpf --all-targets -D warnings` 绿。
- 2026-12-08 21:18 220 换装 `38c81450`（active，sha 回读一致）；重跑切备失败探针：409 后 scope 行回到 `mihomo/normal/v1`，事件 `restored:true` 与事实一致，默认 scope 未扰动。
- 2026-12-08 21:00 新增 `scope_active_snapshot` 并接入维护接管失败回滚；webserver 单测 75 passed、`fmt`/`clippy --all-targets` 绿。
- 2026-12-08 20:40 DB 单测复现 DT-484：`update()` 只写 `updated_at`、`UpdateMany` 零行也报 Ok；根因记 DT-486。
