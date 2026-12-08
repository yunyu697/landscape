# Landscape 总进度

> **唯一进度入口。** 阶段状态、做完的条目、剩余项、最近流水都只写这里；各设计文档只留契约与结论，不再追加实施过程。
> 契约与验收标准仍在 [README.md](README.md) 的“当前状态”表与各专题文档。

最后更新：2026-12-09 06:36（`main@e3213405`；220 现役二进制 `daaee447`，静态页 `index-0oVbfohr.js`）

## 1. 阶段状态

| 阶段 | 状态 | 一句话 | 剩余 |
|---|---|---|---|
| Phase 1 数据模型与只读观测 | ✅ 已实现 | 四表迁移、mihomo 回填、只读 API、旧 Flow 诊断 | 无（只读影子，本就不发布真实 Flow） |
| Phase 2 SystemFlow 与应用 TUN 默认 LAN | ✅ 已实现 | preview/publish、`lan_default_redirect`、手动 switch/failback/takeover、重启保持、三条生命周期入口（stop/disable/uninstall）统一 quiesce、启动成功回挂 scope | 无（非面板 stop 仍由健康循环兜底，属设计边界） |
| Phase 3 Scope 状态机与自动故障转移 | ✅ 已实现 | 手动四动作、10s 硬健康自动切备、`both_down` 直连/布防、flapping 锁定、v6 豁免（数据面 + 控制面）、15s 主动探测（`proxy_ready`/`api_ready`/`controller_ok` 每轮落库） | 无（v6 对称切片见 Phase 3.5） |
| Phase 3.5 更新维护作业 | 🟡 部分（八块收口 + 多 scope 三步 + 矩阵 + 切片回落） | 三入口 `update_jobs`、阶段迁移、`reconcile`、矩阵 standby/direct/drop、自动回切、`last_reason`、窗口内重启守卫、出口页提示、v6 控制面端到端；多 scope 数据面 + 成员控制面 + 发布收窄 + 按源地址的分流矩阵（group/device）+ 切片 scope 健康巡检/自动回落（默认策略即自动）已验收；出口页只读标签与成员展示已按 API 口径对齐 | v6 对称切片（受 220 IPv6 前置条件阻塞，见 §3） |
| Phase 4 只读展示页 | ✅ 已实现 | `/network/egress` 只读页：KPI、分流拓扑、Scope 事实、接线健康、24 条事件、15s 轮询；标题标签消费 `GET /scopes` 信封，只读标签下放到 `default_lan`；切换记录「显示全部」弹层（含例行 Flow 发布，内容区独立滚动、按页拉取）；接线行「详情」抽屉（TUN 子网/ifindex/端口/MTU/接线与链路 ID/健康项）；分流拓扑卡（来源 → 作用域判定 → 当前出口 + 出口池 + 兜底与 v6 口径） | 无 |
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
| 2026-12-09 | 多 scope 分流矩阵（真实源地址）：netns + veth 挂 `br-lan` 作客户端，判据是两块 TUN 的 `rx_bytes` 增量。`group 192.168.5.208/28`：`.209` 只增 `singbox-tun` 5140 B、`mihomo-tun` 0；`.100` 反向，只增 `mihomo-tun` 5140 B。`device 192.168.5.224/27`：`.226` 走 sing-box、`.209` 回落默认，数字同形。两次发布均 `lan_scope_redirect`/`flow_id=null`，删除后 map 0；16 槽与 `flow_match_map` 0 条全程未变，测试网络清理完毕 | `scope-failover.md` §1.6；台账 DT-507 |
| 2026-12-09 | 切片 scope 健康巡检与自动回落：`health_tick` 遍历全部 scope（不再只扫 `default_lan`，仍按各自 `failover_policy` 拦）；单出口 scope 无备位时 active 连续失败 2 次即 `both_down`；`enter_both_down` 备位参数改 `Option`；`both_down_touches_global_lan` 只为默认 scope 放行全局 16 槽/断网开关，切片 scope 改为 `rebuild_lan_scope_map` 撤出成员、回落默认 scope，`last_reason`/`flow.last_error` 记 `both_down_slice_fallback`。220 实测：停 sing-box +35s → scope `both_down`、map 0、`.209` 改走 `mihomo-tun`（Δ5140）；默认 scope 仍 `normal/mihomo`、16 槽与 `flow_match_map` 未动；重启 +45s → 自动 `auto_recover` 并重发布，map 1、`.209` 回 `singbox-tun`（Δ5140）；删除 scope 200、map 0 | 220 `e0196b53`；`scope-failover.md` §1.7 / §5.2；台账 DT-514 / DT-515 |
| 2026-12-09 | 切片 scope 默认策略改为自动：`POST /scopes` 不传 `failover_policy` 时落 `on_unexpected_failure`（`manual` 需显式传），非枚举值在写库前 `422 E_SCOPE_POLICY_INVALID`（避免撞 DB `CHECK` 变 500）；单测 `new_scopes_default_to_automatic_failover`。220 实测：不传策略建 scope → 201 且 `policy=on_unexpected_failure`；发 `drop` → 422；停 sing-box +40s 自动 `both_down_slice_fallback`、map 0、`.209` 回落 mihomo Δ5140；重启 +45s 自动恢复并重发布、map 1、`.209` 回 singbox Δ5140；删除 200、map 0，默认 scope/16 槽未动 | 220 `f329056e`；`scope-failover.md` §1.3 / §1.7；台账 DT-516 |
| 2026-12-09 | 出口页口径对齐：标题「只读」改为消费信封 `membership` 显示「按源 CIDR 归属」，只读标签下放到 `item.readonly`（仅 `default_lan`）；`standby==active` 统一显示「与当前出口同一」；scope 行补成员地址（`ipv4_cidrs`）。220 静态页换 `index-A1YXy4pg.js`（grep 命中两条新文案、资产 200/3,686,505 B），`GET /scopes` 实测 `readonly=false` / `membership=source_cidr` / `default_lan readonly=true` | `main@8ba8ee98`；台账 DT-517 |
| 2026-12-09 | v6 对称切片前置核查：220 `mihomo-tun` 只有 `fe80::/64` link-local、`singbox-tun` 无任何 v6 地址、`ip -6 route show default` 为空；在本机写 `rt6_lan_scope_map` 也没有可验证的 v6 出口与默认路由，故本轮不动 v6 数据面，先记为阻塞项 | 本页 §3 #1；§4 |
| 2026-12-09 | 生命周期收口：`app_stop` / `app_uninstall` 补 `impact::quiesce`（先撤引用再停进程），`app_start` 监听成功后先 `impact::restore` 再 `reattach_after_start`。回挂只认 `preferred_primary_egress`=本接线 + `active_egress` 空 + `state=manual_hold`，写 `normal`/`app_start_reattach` 后重发布，失败逐 scope 回滚。220 造真引用（FLOW 201 指向 `mihomo-tun`，成员 `192.168.5.226/32`）：preview `total=1` → stop `impact disabled=1`、flow `enable=false` → start `restore=1`、`reattach=1`、scope `normal`、flow 回 `true`；LAN 默认槽 stop 0 / start 16；探针 FLOW 已删除、220 回到 0 条 | 220 `707bceca`；`scope-failover.md` §5；台账 DT-518 / WT-106 |
| 2026-12-09 | 出口页补齐只读入口：切换记录加「显示全部」（弹层展示该 scope 全部事件，含例行 Flow 发布；默认面仍 24 条且不含发布），接线行加「详情」抽屉（TUN 子网、ifindex、代理/控制/DNS 端口、MTU、最近检查、接线与链路 ID、健康项）。技术参数只在显式触发后出现；`get_failover_events` 的 `limit` 改为可选（不传取全量）；补 `scope_reattach`/`scope_membership` 事件、`app_start` 等原因与 `api` 发起方标签。220 静态页换 `index-8fTAYEA4.js`（3,692,181 B、资产 200、五条新文案各命中 1）；实测 `failover-events` 234 条、两接线 `active`（ifindex 186/182） | `main@80d74784`；台账 DT-523 / WT-107 / WT-108 / WT-109 |
| 2026-12-09 | Phase 4 收尾·分流拓扑：新增拓扑卡（LAN 来源/scope 成员 → 作用域判定 → 当前出口）+ 出口池（健康点、网卡、健康文案）+ 兜底与 v6 直连口径；连接线用 CSS 绘制，移动端单列堆叠；e2e 增拓扑断言。`vue-tsc`/vitest 86 passed/`vite build` 绿，220 静态页换 `index-CnJZ0yRG.js`（3,695,313 B、资产 200、`分流拓扑`/`出口池` 各命中 1） | `main@d60c5b67`；`scope-failover.md` §12；台账 WT-110 |
| 2026-12-09 | Phase 3 主动探测落库：新增独立 15s 探针循环（`WIRING_PROBE_SECS`），每轮真连控制器（`controller_ok`）、真读 `/proxies`（`api_ready`，复用现读 secret 的 `ctrl_get`）、真发一次 CONNECT（`proxy_ready`）、并探测 mixed/DNS 端口与 ifindex，只写 `health_json`/`ifindex`/`last_health_at`，不动 `state`。220 实测两接线 `checked_at` 严格 15s 递增（…077→…092），mihomo 全 true；sing-box `dns_port_ok=false`（其 config 无 DNS inbound，见 §3 #4）。前端健康总判定纳入 `proxy_ready`/`api_ready`，接线行与详情抽屉新增「代理出口」「控制接口」两项 | `main@941e4794`；`app-wiring-contract.md` §7；台账 DT-524 |
| 2026-12-09 | 事件列表分页与保留：`GET /failover-events` 补 `limit`（默认 50、上限 200）/`offset` 并回 `total`，排序补 `event_id DESC` 保证同秒翻页稳定；`health_tick` 加 6h 闸门清理，每 scope 只留最新 2000 条、单轮最多删 5000 条，按 `event_id` 删避免同秒边界误删（两条 DB 单测）。前端「显示全部」改按页拉取（50/页、上一页/下一页/页码），列表独立滚动、分页控件常显。220 实测 `total=234`、`limit=5` 两页 id 不重叠、缺省页 `limit=50`；探针 `checked_at` 仍 11s 内、scope `ver=226` 未动 | `main@5e79a0f1`；`app-wiring-contract.md` §7.2；台账 DT-525 |
| 2026-12-09 | sing-box DNS 入口补齐：sing-box 1.12 起没有 `dns` 入站类型，改用两个 `direct` 入站（`land-dns` udp / `land-dns-tcp` tcp）共用回环 1054、`override_address/override_port` 改写到 `127.0.0.1:53`（Landscape DNS），route 规则固定插在 `rules[0]` 走 `direct`。`network` 必须显式写：留空时两个协议都不监听（`check` 仍通过、`run` 后端口为空，DT-527）。单测断言两入站字段与规则位置。220 换装 `daaee447` 后 `GET/PUT profile` 重编译出两条入站，`ss` 见 1054 UDP+TCP、UDP/TCP 查询各 `rcode=0 ancount=3`，探针 `dns_port_ok` 由 false 变 true，默认 scope 仍 `normal`/`app_start_reattach`/`ver=226` | `main@e3213405`；`app-wiring-contract.md` §7.3；台账 DT-527 |

## 3. 剩余项（按优先级）

| # | 项 | 性质 | 下一步动作 |
|---|---|---|---|
| 1 | v6 对称切片 | **阻塞（硬件前置）** | 220 上 `mihomo-tun` 只有 link-local `fe80::/64`、`singbox-tun` 无 v6、无 `ip -6 default`，TUN 也没有 v6 业务地址；先补 TUN 全局 v6 地址与 v6 出网链路（Phase 5 扩展），再复用 `scope_cidr` 的 `family` 列 + `rt6_lan_scope_map`，否则写完无法验收 |
| 2 | Phase 6 manifest 引擎 | 未开始 | — |
| 3 | 220 历史备份与旧脚本清理 | 卫生 | 矩阵类验收不再依赖后再删（当前留 `bak-v6arr-*` 作退路，本轮又加 `landscape-webserver.bak-p65-events-*`、`bak-p67-dns-*` 与 `index.html.bak-*`，`static/assets` 旧 `index-*.js` 已到七份） |

## 4. 220 运行态（最近核对 2026-12-09 06:36）


- 三个单元全部 active；现役二进制 `707bceca`（63,279,872 B，官方 CLI 打包，远端回读 sha 一致）；上一版 `f329056e` 已备份为 `landscape-webserver.bak-p51-scope-20261209-0348`；静态页 `index-CnJZ0yRG.js`（3,695,313 B，资产 200）。
- 出口网卡：`mihomo-tun`（每次启动重建，本轮观测 ifindex 185→186，`198.18.0.1/30`）、`singbox-tun`（`198.19.0.1/30`，ifindex 182）；两行 `app_wiring` `state=active`、`tun_present=true`。
- 迁移记录：`m20261209_010000_app_tun_iface_names`、`m20261208_230000_scope_cidr`、`m20261208_010000_scope_action_switch_to_primary`。
- 唯一 scope 仍是 `default_lan`：`normal` / active=mihomo / `flow_id=0` / `flow_state=active` / `readonly:true` / `last_reason=app_start_reattach`；`flow_configs` 0 行；LAN 默认 16 槽、`flow_match_map` 0 条、`rt4_lan_scope_map` 0 条。
- 生命周期实测（本版）：`POST /apps/mihomo/stop` → scope `manual_hold`/active NULL/`reason=app_stop`、`system_flow=disabled`、LAN 默认槽 0、`mihomo-tun` 消失；`POST /apps/mihomo/start` → `tun_link registered`、`scope_reattach.reattached=1`、scope `normal`/`app_start_reattach`、LAN 默认槽 16。探针 FLOW 201（`192.168.5.226/32` → `mihomo-tun`）验证 quiesce/restore：`preview total=1`、stop 后 `enable=false`、start 后 `restore.restored=1` 且 `enable=true`，随后删除探针，`flow_rules` 回 0 条。
- 验收事实（本版）：残留 redirect scope `0f89cb23` 直接 `DELETE` 200（`map_entries:0`）；新建 group scope `p53-v5` → 201 + map 1 条 → preview `lan_scope_redirect`/`singbox-tun` → publish `flow_id:null`/`flow_config_id:null`/`map_entries:1` → `PUT cidrs` 变 2 条 → `DELETE` 200 + map 0 条；全程默认 scope/16 槽/`flow_match_map` 未扰动。
- 升级窗口（`e85a1a15` → `3a989291`）`app_wiring` 未再掉 `degraded`：probe 新旧名兼认生效。
- 分流矩阵（本版实测）：`group 192.168.5.208/28` 与 `device 192.168.5.224/27` 各建一次，scope 内源地址只打 `singbox-tun`（Δrx 5140 B），域外源地址只打 `mihomo-tun`（Δrx 5140 B）；两次发布 `lan_scope_redirect`/`flow_id=null`，删除后 map 0；测试 netns/veth 全部清掉，`br-lan` 挂载设备回到 1 个。
- 切片回落（本版实测）：`group 192.168.5.208/28` → sing-box、无备位、`on_unexpected_failure`；发布后 `.209` 走 sing-box（Δ5140）。停 sing-box +35s：scope `both_down`、`last_reason`/`flow.last_error=both_down_slice_fallback`、map 0、`.209` 回落 `mihomo-tun`（Δ5140），默认 scope 仍 `normal/mihomo`、16 槽/`flow_match_map` 未动。重启 +45s：自动恢复 `normal`、重新发布（map 1），`.209` 回 `singbox-tun`（Δ5140）。删除 scope 200 + map 0，netns/veth 清理。
- 默认策略（本版实测）：`POST /scopes` 不传 `failover_policy` → 201 且 `policy=on_unexpected_failure`；传 `drop` → `422 E_SCOPE_POLICY_INVALID`（未建 scope）。停 sing-box +40s 自动回落（map 0、`.209` 走 mihomo Δ5140），重启 +45s 自动恢复（map 1、`.209` 回 singbox Δ5140）；删除 200、map 0。
- 出口页（本版实测）：`GET /api/v1/scopes` → 顶层 `readonly=false`、`membership=source_cidr`；`default_lan` 行 `readonly=true`、`ipv4_cidrs=[]`、`standby_egress=null`；页面 bundle 内命中「按源 CIDR 归属」「与当前出口同一」各 1 次，资产 200、3,686,505 B。
- 出口页 v2（本轮实测）：bundle `index-8fTAYEA4.js` 命中「显示全部」「接线详情」「TUN 子网」「网卡序号」「全部切换记录」各 1 次，资产 200、3,692,181 B；`GET /failover-events` 回 234 条（事件行含 `scope_reattach`/`app_start`、`system_flow_publish`，前端已补对应标签）；两接线 `subnet`/`mixed_port`/`last_ifindex` 齐全。
- 出口页拓扑（本轮实测）：bundle `index-CnJZ0yRG.js` 命中「分流拓扑」「出口池」各 1 次，资产 200、3,695,313 B；两接线 `active`（`mihomo-tun` ifindex 186、`singbox-tun` 182），默认 scope `normal`/`app_start_reattach`/`ver=226`，`landscape.service` active。
- 出口页拓扑自检（本地）：1440 明/暗与 390 明三档横向溢出均为 0；`topo-lane` 三节点同泳道、390 下单列堆叠、连接线隐藏。
- 主动探测（本轮实测）：现役二进制 `c400d7c0`（63,300,448 B，官方 CLI `build_env/build_server` 产物，远端回读 sha 一致）；`GET /app-wirings` 两行 `health_json` 均含 9 字段，`checked_at` 在 20s 窗口内只前进 15s（06077→06092），`proxy_ready`/`api_ready`/`controller_ok` 由 null 变真值；scope 仍 `normal`/`app_start_reattach`/`ver=226` 未被探针改写。static `index-BhxntXQS.js`（3,695,605 B、资产 200，「代理出口」「控制接口」「Proxy egress」「Controller API」各命中 1）。
- 主动探测口径：`controller_ok = running && TCP 可达控制器端口`，`api_ready = controller_ok && GET /proxies 成功`，`proxy_ready = running && mixed 端口可达 && CONNECT www.gstatic.com:443 成功`；三者分开落库，避免「端口通」被当成「代理可用」。探针只做只读更新，不参与切备决策（切备仍走 `egress_proxy_ready` 实时判定）。
- 事件分页（本轮实测）：现役 `4148cb07`（63,320,992 B，官方 CLI 产物）；`failover-events?scope_id=<default>&limit=5` → `total=234/limit=5/offset=0/items=5`，第一页首条 `scope_reattach`@1796759480，第二页 `offset=5` 首条 id 与第一页末条不同（同秒不重叠）；不传 `limit` → `limit=50/items=50`。保留策略（每 scope 2000）由单测覆盖，现网 234 条未触发清理。static `index-0oVbfohr.js`（3,696,845 B、资产 200，「第 {page} / {pages} 页」「上一页」「下一页」「Page {page} / {pages}」各命中 1）；两条接线探针 `age=11s`、`proxy/api` 全 true，scope 仍 `normal`/`app_start_reattach`/`ver=226`。
- sing-box DNS 入口（本轮实测）：现役 `daaee447`（63,322,848 B，官方 CLI 产物，远端回读 sha 一致；上一版 `4148cb07` 备份为 `landscape-webserver.bak-p67-dns-20261209-0630`）。`PUT /apps/sing-box/profile` 重编译后 `config.json` 含 `land-dns`（udp 1054）/`land-dns-tcp`（tcp 1054），`override_address=127.0.0.1`、`override_port=53`，`route.rules[0]` 为两入站 → `direct`；`ss` 显示 `127.0.0.1:1054` UDP+TCP 均由 sing-box 持有；UDP 与 TCP 查询各回 `rcode=0 ancount=3 bytes=90`；探针 sing-box `dns_port_ok` 由 false 变 true（`age=13s`、`mixed/proxy/api` 全 true），mihomo 1053 未受影响；默认 scope 仍 `normal`/`app_start_reattach`/`ver=226`，`landscape` 与两个 app 单元 active。

## 5. 最近流水（只留最近 5 条，更早的看 §2 与台账）

- 2026-12-09 06:36 sing-box DNS 入口补齐：sing-box 1.12 起无 `dns` 入站类型，改用 `direct` 入站（`land-dns` udp / `land-dns-tcp` tcp）共用回环 1054、改写到 `127.0.0.1:53`，route 规则固定插 `rules[0]` 走 `direct`；`network` 必须显式写（留空时两协议都不监听）。门禁 `fmt` 绿、`landscape-apps` 63 passed、webserver 86 passed / 1 ignored、`clippy --all-targets -D warnings` 绿；220 换装 `daaee447`（63,322,848 B）并 `PUT profile` 重编译，`ss` 见 1054 UDP+TCP、UDP/TCP 查询各 `rcode=0 ancount=3`，探针 `dns_port_ok=true`，scope 仍 `normal`/`ver=226`（台账 DT-527）。
- 2026-12-09 06:05 事件分页与保留：`GET /failover-events` 补 `limit`（默认 50、上限 200）/`offset`/`total`，排序补 `event_id DESC`；`health_tick` 6h 闸门清理每 scope 超 2000 条、单轮 ≤5000，按 `event_id` 删。前端弹层 50/页翻页、列表独立滚动。门禁 `fmt` 绿、webserver 86 passed / 1 ignored、`clippy --all-targets -D warnings`、`vue-tsc`/vitest 86 passed/`vite build`/`egress-scopes.e2e` 全绿；220 换装 `4148cb07`（63,320,992 B）并回读 `total=234` 分页、探针 11s 新鲜、scope 未动，静态页 `index-0oVbfohr.js`（台账 DT-525 / DT-526）。
- 2026-12-09 05:40 Phase 3 主动探测落库：独立 15s 探针把 `controller_ok`/`api_ready`/`proxy_ready`/端口/ifindex 写成 `health_json`，只读更新不动 scope；前端总判定纳入代理/接口两项并加两个标签。门禁 `cargo fmt --check`、webserver 84 passed / 1 ignored、`clippy --all-targets -D warnings`、`vue-tsc`/vitest 86 passed/`vite build`/`egress-scopes.e2e` 全绿；220 换装 `c400d7c0`（63,300,448 B）并回读探针 15s 递增、静态页 `index-BhxntXQS.js`（台账 DT-524）。
- 2026-12-09 04:46 Phase 4 收尾·分流拓扑：拓扑卡（来源/scope 成员 → 作用域 → 当前出口）+ 出口池 + 兜底与 v6 口径，CSS 连接线、390 单列；e2e 拓扑断言通过，220 静态页换 `index-CnJZ0yRG.js` 并回读（3,695,313 B、两条新文案命中、资产 200）（台账 WT-110）。
- 2026-12-09 04:45 Phase 4 两个只读入口收口：切换记录「显示全部」弹层（88vh、内容区独立滚动、含例行 Flow 发布）+ 接线「详情」抽屉（TUN 子网/ifindex/端口/MTU/ID/健康项）；`vue-tsc`、vitest 86 passed、`vite build`、新增 `egress-scopes.e2e.ts` 全绿；220 静态页换 `index-8fTAYEA4.js` 并回读（五条文案命中、资产 200/3,692,181 B）（台账 DT-523 / WT-107 / WT-108 / WT-109）。


