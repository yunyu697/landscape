# Landscape 总进度

> **唯一进度入口。** 阶段状态、做完的条目、剩余项、最近流水都只写这里；各设计文档只留契约与结论，不再追加实施过程。
> 契约与验收标准仍在 [README.md](README.md) 的“当前状态”表与各专题文档。

最后更新：2026-12-08 19:40（`main@d1585789`）

## 1. 阶段状态

| 阶段 | 状态 | 一句话 | 剩余 |
|---|---|---|---|
| Phase 1 数据模型与只读观测 | ✅ 已实现 | 四表迁移、mihomo 回填、只读 API、旧 Flow 诊断 | 无（只读影子，本就不发布真实 Flow） |
| Phase 2 SystemFlow 与应用 TUN 默认 LAN | ✅ 已实现（核心） | preview/publish、`lan_default_redirect`、手动 switch/failback/takeover、重启保持 | `app_stop` / `app_uninstall` 未接 quiesce |
| Phase 3 Scope 状态机与自动故障转移 | 🟡 部分 | 手动四动作、10s 硬健康自动切备、`both_down` 直连/布防、flapping 锁定、v6 豁免（数据面 + 控制面） | 主动探测、每轮 `proxy_ready` |
| Phase 3.5 更新维护作业 | 🟡 部分（八块收口） | 三入口 `update_jobs`、阶段迁移、`reconcile`、矩阵 standby/direct/drop、自动回切、`last_reason`、窗口内重启守卫、出口页提示、v6 控制面端到端 | 多 scope（实施项，见 §3）、`standby == active` 展示口径 |
| Phase 4 只读展示页 | 🟡 部分 | `/network/egress` 只读页：KPI、Scope 事实、接线健康、24 条事件、15s 轮询 | 事件“显示全部”、TUN 详情页、拓扑图 |
| Phase 5 sing-box TUN 双活 | ✅ 已实现（核心） | `landscape-tun2`、wiring 回填、挂备、自动切备、stop 撤数据面、Reality 节点链路 | 无 |
| Phase 6 全应用能力清单 | ⬜ 未开始 | — | manifest 引擎、新应用接入检查 |

工程门禁：✅ `fmt` + workspace 级 `clippy --all-targets -D warnings` 已进 CI（PR #18）；✅ 220 跑官方 CLI 产物（当前 `34ca20c0`，63,010,976 B）。

## 2. 已完成（按轮次，只记结论）

| 日期 | 结论 | 证据指向 |
|---|---|---|
| 2026-12-08 | Phase 3.5 维护接管八块收口：`fallback_drop` 真实断网、路由器自身地址 v4/v6 白名单、切备成功自动回切、窗口内重启不再改写 scope、`AutoFailback` 失败分支 + `last_reason`、出口页提示 | 台账 GW-40～47 |
| 2026-12-08 | v6 豁免端到端：数据面 S0–S4 A/B + 真实 `upload` 窗口控制面（`allow_v6` 写 `fd00:0:0:1::1`、ALLOW/DROP 双向命中） | 台账 GW-47 / DP-99 / DP-100 / DT-476 |
| 2026-12-08 | CI 升为 workspace 级 `clippy --all-targets`，修 3 处测试 lint，PR #18 → `main@55cc76d3` | 台账 DT-483 / WT-98 |
| 2026-12-08 | 多 scope 核查：判为**实施项**（三条断点：无建入口 / 全 LAN CIDR / `flow_id=0` 单槽），默认 scope 未受扰动 | 台账 DP-101；本页 §3 |

## 3. 剩余项（按优先级）

| # | 项 | 性质 | 下一步动作 |
|---|---|---|---|
| 1 | 发布失败未回滚 scope 行（事件写 `restored:true`，行仍 `standby_active`/v2） | 缺陷（待定位） | 补单测「publish 返回 Err 时 scope 行回到 `old`」+ 核对 `affected_rows`；台账 DT-484 |
| 2 | 多 scope 能力 | 实施项 | ①建 scope 入口（含 `422 E_SCOPE_OVERLAP`）②按 scope 收窄 CIDR ③`flow_id` 按 scope 分配；之后才跑矩阵；台账 DP-101 |
| 3 | `app_stop` / `app_uninstall` 接 quiesce | 缺口 | 与 Phase 3 主动探测一并排 |
| 4 | 主动探测 / 每轮 `proxy_ready` | 缺口 | Phase 3 收尾项 |
| 5 | Phase 4 事件“显示全部”/TUN 详情/拓扑 | 缺口 | UI 轮次 |
| 6 | Phase 6 manifest 引擎 | 未开始 | — |
| 7 | 220 历史备份与旧脚本清理 | 卫生 | 矩阵类验收不再依赖后再删（当前留 `bak-v6arr-*` 两份作退路） |

## 4. 220 运行态（最近核对 2026-12-08 19:35）

- 三个单元 `landscape.service` / `landscape-app-mihomo` / `landscape-app-singbox` 全部 active。
- 一条 scope `default_lan`：`normal` / active=mihomo / v217 / `last_reason=maintenance_end`；一条 `system_flow`：`flow_id=0` / `compiled_revision=103` / `active`。
- `GET /api/v1/scopes` 仍 `readonly:true`；本轮探针插入的 `group` scope 已删除，DB 回到 1 scope + 1 flow。

## 5. 最近流水（只留最近 5 条，更早的看 §2 与台账）

- 2026-12-08 19:35 多 scope 探针收尾：删两行、删 DB 快照与 `/tmp/p48_*.py`，220 回到 1 scope。
- 2026-12-08 19:24 台账新增 DP-101 / DT-484，`sync_toc` 四份 OK，`.backup` 压回 18。
- 2026-12-08 19:13 文档升版：`scope-failover` v1.5、`phase-3.5` v1.13、`README` v1.21，推送 `d1585789`。
- 2026-12-08 18:56 PR #18 合并 `55cc76d3`；README v1.20 推送 `9c9ecbda`。
- 2026-12-08 18:40 `clippy --all-targets` 本地转绿（3 处测试 lint 修完）。
