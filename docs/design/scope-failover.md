# Scope 主备与故障接管设计

- 状态：目标契约 v1.13（手动 switch/failback/takeover、自动切备与 `both_down` 直连/恢复、主动探测落库均已实现；`group` / `device` 两档的建入口、成员配置（§1.3）、数据面 `rt4_lan_scope_map`（§1.2）、非默认 scope 发布收窄（§1.4）、按源地址的分流矩阵（§1.6）与切片 scope 的健康巡检/回落（§1.7）均已落地并实测，新建 scope 缺省即自动（`failover_policy` 省略 = `on_unexpected_failure`）；应用 TUN 命名契约见 §1.5；主动探测实现口径见 §5.1 末尾）
- 关联文档：[app-wiring-contract.md](app-wiring-contract.md)、[phase-2-system-flow.md](phase-2-system-flow.md)、[lifecycle-safety.md](lifecycle-safety.md)、[addressing-and-ipv6.md](addressing-and-ipv6.md)

> 本文的三选项、自动接管、flapping、`both_down` 是目标设计；当前代码已实现手动切换、硬健康自动切备、`both_down` 直连兜底/主优先恢复、flapping 锁定、`fallback_action=drop` 的真实打丢（eBPF 开关 map）与主动探测落库。实现边界以 [README.md](README.md) 的“当前状态”为准。

## 1. Scope 解析

Scope 用来回答“哪些设备由哪个出口接管”。

| 类型 | 范围 | 优先级 |
|---|---|---|
| `default_lan` | 全部 LAN | 最低 |
| `group` | 指定设备组 | 中 |
| `device` | 单设备 | 最高 |

规则：

- `default_lan` 全局唯一。
- `group` 之间成员不能重叠。
- `device` 可以覆盖 group，但必须是显式配置。
- 一个设备最终只落在一个有效 scope。
- 解析顺序：`device > group > default_lan`。

### 1.1 成员变化

设备加入/移出 group、group 被删除、device 覆盖被取消，都要重新解析有效 scope。

规则：

- 解析结果没变：只刷新成员缓存，不动流量。
- 解析结果变了：按计划变更处理，记 `scope_reassign`，不记 failover。
- 新 scope 没有健康 active：按 `fallback_action` 转 direct/drop。
- 变更涉及的设备按 scope 清 conntrack 和 DNS 缓存。
- 不增加 `switch_count_1h`，不触发 `flapping`。
- 如果写入时发现 group 成员重叠，直接拒绝 `422 E_SCOPE_OVERLAP`；迁移期已有重叠的设备进隔离列表，不静默按优先级选一个。

触发点：

- group 成员增删；
- device 覆盖增删；
- group 删除；
- 设备从 LAN 上线/下线导致有效 scope 变化。

接口：

```http
POST /api/v1/scopes/re-resolve
```

```json
{
  "device_id": "aa:bb:cc:dd:ee:ff",
  "reason": "group_membership_changed"
}
```

返回每个受影响 scope 的旧/新 active、是否 fallback、是否清理了 conntrack。

### 1.2 多 scope 的现状（2026-12-08 核查：三条断点，2026-12-09 已全部补齐）

`group` / `device` 两档只是 schema 与契约里的预留，代码侧一条都没接。三条互相独立的断点，缺一条都跑不起来：

| # | 断点 | 代码位置 |
|---|---|---|
| 1 | 建不出来：只由 `ensure_default_scope` 插 `default_lan`，`GET /scopes` 恒 `readonly:true`，无创建入口；`scope_ownership` 也没有“这个 scope 拥有哪些 LAN CIDR”的配置列 | `wiring.rs` 907 / 2203 |
| 2 | match 不认 scope 边界：一律取 `get_ipv4_lan_cidrs()`（全 LAN），`match_summary()` 只抄 `scope_kind` | `wiring.rs` 1160 / 1041 |
| 3 | **LAN 默认出口是全局单例**：app TUN 的 LAN 承载走 `lan_only_default`，`lan_only_default_route()` 用 `find` 取唯一一条，发布新 TUN 时还会主动清掉另一条 TUN 的该标志；`flow_id=0` 唯一约束只是这个单例语义投影到 DB | `wiring.rs` 1216/1254；`landscape-core/src/route/wan.rs` 86/326 |

第 3 条的复核结论（2026-12-08）：`system_flow.flow_id` 撞唯一约束只是表象，**给第二个 scope 分配 flow 1 不会换来第二条 LAN 承载路径**。多 scope 要真正可用，必须先补数据面的「按 CIDR 的 TUN 目标集合」能力（让 `rt4_lan_default_map` 能表达「这段 CIDR 走这个 TUN」），或让通用 flow 路径能解析 chain-0 的 TUN 目标（现在 `ensure_supported_target_chain` 明确拒绝）。这属于 Phase 3.6 级的实现，不是参数调整；诊断过程见台账 DT-487。

第 3 条的数据面已补（2026-12-08，`main@eed59b61`）：

- 新增 pinned map `rt4_lan_scope_map`（`BPF_MAP_TYPE_LPM_TRIE`，key = `{u32 prefixlen; u32 addr}` 的客户端**源**地址，value 与槽位表同为 `route4_target_info`，256 条，`BPF_F_NO_PREALLOC`）。
- `tc_lan_ingress_route` 在 `flow_id == 0` 时先按 `saddr` 查该表；命中就用它的目标，未命中才落到 `rt4_lan_default_map`。命中同时计入 `has_lan_default`，所以目的地址缓存不会抢在 scope 判断之前把包发走。
- 写入语义：Rust 侧 `replace_lan_scope_targets_v4` 整表替换（成员关系由 DB 拥有，删 scope 不能留下继续偷流量的前缀），拒绝 `/0`（全 LAN 归默认 scope），地址按网络字节序存。
- 于是「默认 scope 仍是全 LAN 单例」这一约束被保留，多出来的 `group` / `device` scope 用 CIDR 切片表达，不再需要第二条 `lan_only_default`。
- 220 实测：map 参数与骨架一致；`10.99.7.77` 命中 `/24` 目标、`10.99.9.77` 落 `/16` 目标、`10.100.1.77` 不命中、清理后为空；现役 `tc_route4_lan_ingress` 的 `map_ids` 已含该表，LAN 默认 16 槽与断网开关未变。

断点 2 已于 2026-12-09 补齐（发布时按 scope 收窄 match，见 §1.4）。下面这段是补齐前的实测记录，保留作背景。

220 实测（直插一条 `group` scope + `pending` flow）：`GET /scopes` 能列出两条；`POST /scopes/{id}/switch {"to":"standby"}` 回 **409 `E_SYSTEM_FLOW_PUBLISH_FAILED`**（`UNIQUE constraint failed: system_flow.flow_id`）；默认 scope 全程 `normal` / mihomo / v217 未扰动；删行后回到 1 scope + 1 flow。过程与台账见 [PROGRESS.md](PROGRESS.md) §3、DP-101、DT-484。

因此多 scope 的正确顺序是：数据面「按 CIDR 的 TUN 目标」（✅ 已完成）→ 建 scope 入口（含 CIDR 配置与 `422 E_SCOPE_OVERLAP`）（✅ 已完成，见 §1.3）→ 发布时按 scope 收窄 match（✅ 已完成，见 §1.4）→ 最后才跑矩阵。

### 1.3 成员控制面（2026-12 起的新契约）

成员单独一表，不动 `scope_ownership` 的列：

```sql
CREATE TABLE scope_cidr (
  scope_id   TEXT NOT NULL,
  cidr       TEXT NOT NULL,     -- 规范化 a.b.c.d/len
  prefixlen  INTEGER NOT NULL,
  created_at INTEGER NOT NULL,
  PRIMARY KEY (scope_id, cidr),
  CHECK (prefixlen BETWEEN 1 AND 32),
  FOREIGN KEY (scope_id) REFERENCES scope_ownership(scope_id) ON DELETE CASCADE
);
```

不复用 `scope_ref` 的原因：`scope_ref` 被 `ux_scope_ref(scope_kind, COALESCE(scope_ref,''))` 约束成单值，且语义是 app/device 归属；成员是集合。

接口：

| 方法 | 路径 | 语义 |
|---|---|---|
| `POST` | `/scopes` | 建 `group` / `device` scope，body 含 `scope_kind`、`scope_ref`、`cidrs[]`、可选 `active_egress` / `standby_egress` / `failover_policy`（缺省 `on_unexpected_failure`，`manual` 需显式传） |
| `PUT` | `/scopes/{id}/cidrs` | 整组替换成员（先删后插，再整表重灌） |
| `DELETE` | `/scopes/{id}` | 删 scope（连成员；只有仍持有**真实 flow** 的 scope 拒绝，`lan_scope_redirect` 直接删并回灌 map） |
| `GET` | `/scopes`、`/scopes/{id}` | 响应新增 `ipv4_cidrs` |

校验（全部 `422`，`409` 只用于只读/冲突写入）：

- `E_SCOPE_CIDR_INVALID`：非 `a.b.c.d/len`、前缀越界、主机位非零（错误信息给出规范形式）。
- `E_SCOPE_CIDR_OUTSIDE_LAN`：成员必须整段落在路由器拥有的 LAN 前缀内（否则写进 LPM 表永不命中，只是掩盖配错）。
- `E_SCOPE_OVERLAP`：同请求内互相相交，或与**其它** scope 已占前缀相交；默认 scope 不占具体前缀（它就是 LAN 的剩余部分），不参与比较。`/0` 一律拒绝。
- `E_SCOPE_EGRESS_UNSUPPORTED`：出口必须是 `active` 的 mihomo / sing-box 接线（普通链路要走 slot 路径，两条路径不能混）。
- `E_SCOPE_POLICY_INVALID`：`failover_policy` 只接受 `manual` / `on_unexpected_failure`（后者也是缺省值）；其它值在写库前拒绝，避免撞 DB `CHECK` 变成 500。
- `E_SCOPE_READONLY`（409）：`default_lan` 不能删、不能改成员。

数据面同步：`rebuild_lan_scope_map` 按库整表重灌 `rt4_lan_scope_map`（成员 × scope 当前 `active_egress` 的路由目标），在**启动、建 scope、改成员、删 scope、switch/failback 成功之后**各跑一次。该 map 是 rebuild 型，重启即空——不回填等于重启后切片客户端静默回落默认 scope。

### 1.4 发布模式：非默认 scope 只做 LPM，不造 flow

`publish_mode(scope_kind, app_id, iface_name, link_chain_id)` 是唯一判定点（publish 与 preview 共用同一套），三态 + 一类错误：

| 模式 | 条件 | 产物 |
|---|---|---|
| `lan_default_redirect` | `default_lan` + app TUN（chain 0） | flow 0 的 16 槽指向该 TUN，`system_flow.flow_id=0` |
| `flow_match` | `default_lan` + 物理链路 | 真 `flow_configs` 行 + `flow_match_map` |
| `lan_scope_redirect` | 非默认 scope + app TUN | **不造 `flow_configs`**：`system_flow` 指针的 `flow_id` / `flow_config_id` 置 NULL，写 `match_summary_json` 后整表重灌 `rt4_lan_scope_map` |
| `UNSUPPORTED_TARGET` | 任何 scope + 非 app TUN 出口 | 拒绝发布 |

非默认 scope 不能走 flow 的原因：flow 0 是默认出口的全局单例（`lan_only_default` 全局唯一），覆盖全 LAN 会遮蔽它；只覆盖自己那段又会和 LPM 表争同一段流量（命中 `flow_match_map` 的包走通用 slot，而 app TUN 没有 egress 链）。所以 scope 发布只做「指针 + 摘要 + LPM 表」，`system_flow` 的一行对应一个 scope，`flow_id` 允许 NULL（SQLite `UNIQUE` 不约束多个 NULL）。

match 收窄：`scope_publish_cidrs(state, db, scope)` 取 `ipv4_cidrs`——默认 scope 取全 LAN（空则拒绝发布），非默认取 `scope_cidr` 成员（空则拒绝；含非法成员报错）。发布事件 `system_flow_publish` 记 `mode: lan_scope_redirect` 与 `map_entries`。

健康刷新不得把已发布的 redirect scope 打回 `pending`：`sync_system_flow` 先按 `keeps_published_scope_redirect(state, flow_id, flow_config_id, target_egress, wiring_id)` 判定（`flow_id` 与 `flow_config_id` 皆 NULL、出口仍是同一 active app TUN 才提前返回）。

撤销路径：redirect 没有可回滚的 flow，它唯一的回滚就是删除——`DELETE /scopes/{id}` 只挡仍持有**真实 flow** 的 scope（`flow_config_id.is_some()`），redirect scope 直接删 `system_flow` + 成员并整表重灌 `rt4_lan_scope_map`，响应带 `map_entries`。

### 1.5 应用 TUN 命名契约

应用创建的 TUN 网卡名必须与应用强关联，规则 **`<应用>-tun`**，让人 `ip link` 一眼认出归属：

| 应用 | 网卡名 | 由谁写死 |
|---|---|---|
| mihomo | `mihomo-tun` | 生成的 profile 硬写 `tun.device`（忽略导入配置的 tun 段） |
| sing-box | `singbox-tun` | 生成的 config 硬写 `inbounds[].interface_name` |

- 内核 `IFNAMSIZ` 限 15 字节，所以不加 `landscape-` 前缀；旧名 `landscape-tun` / `landscape-tun2` 只差序号、看不出归属，已由迁移 `m20261209_010000_app_tun_iface_names` 改写 `app_wiring.iface_name`（`link_id` 不变）。
- **身份只认 `link_id` + app_id + `link_chain_id`**，网卡名只用于两件事：发现 netlink 设备（`tun_link.rs` 先查新名、再认旧名，过渡期两个名字都在）；建 scope 时核对（`ensure_scope_egress` 名字不等于本应用应得名字、或路由未登记 → `422 E_SCOPE_EGRESS_UNSUPPORTED`）。
- 因此改名字不会改路由归属；反过来，名字不对时 scope 创建会显式失败，而不是静默把成员跳过（跳过等于客户端悄悄回落默认出口，最难查）。

### 1.6 实测：按源地址的分流矩阵（2026-12-09，220）

方法：在路由器上建 netns，用 veth 挂进 `br-lan` 作客户端，源地址分别取 scope 成员内 / 外，目的地址相同（`223.5.5.5`）。判据是两块 TUN 的 `rx_bytes` 增量：包被 tc 程序按 saddr 选中哪个目标，就只会进那一块 TUN。

| scope | 源地址 | 命中 | `mihomo-tun` Δrx | `singbox-tun` Δrx |
|---|---|---|---|---|
| `group` `192.168.5.208/28` → sing-box | `192.168.5.209` | scope | 0 | 5140 |
| 同上 | `192.168.5.100` | 默认 | 5140 | 0 |
| `device` `192.168.5.224/27` → sing-box | `192.168.5.226` | scope | 0 | 5140 |
| 同上 | `192.168.5.209` | 默认 | 5140 | 0 |

两次发布都回 `published.mode=lan_scope_redirect`、`flow_id=null`，`system_flow.state=active`，`flow_configs` 0 行；两次删除都回 200 且 map 归 0；全程 LAN 默认 16 槽与 `flow_match_map` 0 条未变；清理后 `br-lan` 挂载设备回到 1 个、无 netns/veth 残留。

### 1.7 非默认 scope 的健康巡检与回落（v1.11）

默认 scope 的 `both_down` 是“全 LAN 断网/直连”，切片 scope 不能这么做——它只覆盖一段 CIDR，把全 LAN 打直连或打丢都是越权。因此两者共用状态机，但数据面后果不同：

| 项目 | 默认 scope（`default_lan`） | 切片 scope（`group` / `device`） |
|---|---|---|
| 巡检范围 | `health_tick` 遍历**全部** scope（原先只扫 `default_lan`） | 同左 |
| 自动性 | 按自身 `failover_policy`（默认 scope 为 `on_unexpected_failure`） | 按自身 `failover_policy`；`POST /scopes` 不传时同样是 `on_unexpected_failure`（`manual` 需显式传；其它值 `422 E_SCOPE_POLICY_INVALID`） |
| 单出口（无 standby） | active 连续失败 2 次即进 `both_down`（不再要求“主备都有才巡检”） | 同左 |
| 进 `both_down` 的数据面 | 清 16 槽 `lan_only_default` → 物理 WAN；`fallback_action=drop` 时布防 `lan_default_drop` | **只** `rebuild_lan_scope_map` 把自身成员从 LPM 撤出（`active_egress=NULL` 后成员自动消失），该段流量回落默认 scope；**不动** 16 槽、**不动** 断网开关 |
| `last_reason` / `system_flow.last_error` | `both_down_direct` / `both_down_drop` | `both_down_slice_fallback`（scope 与 flow 同一个标签） |
| 恢复 | 主优先、备其次；`apply_scope_switch(force)` 并重新发布 | 同左；恢复即重写 `system_flow` 指针并重灌 LPM |

实现要点：

- `enter_both_down(..., expected_alternative: Option<&str>)`：只有备位存在时才校验“备位配置匹配 + 备位硬健康”，单出口 scope 直接进回落。
- `both_down_touches_global_lan(scope_kind)`：仅 `default_lan` 为真，是“谁能动全局 LAN”的唯一判定点；切片 scope 走 `rebuild_lan_scope_map` + 指针禁用。
- 回落不是终态：切片 scope 的成员在 `both_down` 期间仍由 `scope_cidr` 持有，出口恢复后下一次健康 tick 自动 `auto_recover` 并重新发布，客户端无需改配置。

实测（2026-12-09，220；`group` `192.168.5.208/28` → sing-box，无备位，`failover_policy=on_unexpected_failure`）：

| 阶段 | scope 状态 | `last_reason` | `rt4_lan_scope_map` | 16 槽 | `.209` 流量去向 |
|---|---|---|---|---|---|
| 发布后 | `normal` / active=sing-box | `null` | 1 | 16 | sing-box Δ5140 |
| `systemctl stop landscape-app-sing-box` +35s | `both_down` / active=NULL | `both_down_slice_fallback` | 0 | 16 | mihomo Δ5140（回落默认） |
| `systemctl start` +45s | `normal` / active=sing-box | `both_down_recovered` | 1 | 16 | sing-box Δ5140（自动重发布） |

对照项：默认 scope 全程 `normal` / active=mihomo、`flow_match_map` 0 条、`lan_default_drop` 未布防；测试后删除 scope（200、`map_entries=0`），netns/veth 清理，`br-lan` 挂载设备回到 1 个。

注意判据要分开取证：`rt4_lan_scope_map` 在**建/改/删 scope 后就会重灌**，所以「流量已经走 scope」不能证明发布成功——发布要看响应体与 `system_flow` 行（见台账 DT-507）。


## 2. 角色模型

| 角色 | 含义 |
|---|---|
| `preferred_primary` | 用户首选主用 |
| `standby` | 已接入的备用 |
| `active` | 当前实际承载流量 |

约束：

- 同一 scope 同一时刻只有一个 `active`。
- `active` 只能是 primary、standby 或 null。
- 主备可以是同一个应用吗？不允许。
- 备位必须 `AppWiring.state=active` 且 `proxy_ready=true`。

## 3. 状态机

### 3.1 状态

- `normal`：主用正常。
- `standby_active`：备已接管。
- `manual_hold`：用户主动暂停或等待选择。
- `both_down`：无可用出口。
- `flapping`：切换过于频繁，锁定。

### 3.2 转移表

| 当前 | 触发 | 条件 | 结果 | active |
|---|---|---|---|---|
| `normal` | 主异常 | 备健康、策略自动、冷却通过 | `standby_active` | 备 |
| `normal` | 主异常 | 无备或备不健康 | `both_down` | 空 |
| `normal` | 主异常（切片 scope，无备） | 连续失败 2 次 | `both_down`，成员撤出 LPM、回落默认 scope | 空 |
| `normal` | 主异常 | 有备但策略手动 | `manual_hold` | 空 |
| `normal` | 备异常 | — | `normal` | 主不变 |
| `normal` | 用户停止主 | — | `manual_hold` | 空 |
| `normal` | 用户停止备 | — | `normal` | 主不变 |
| `normal` | 用户切到备 | 备健康 | `standby_active` | 备 |
| `standby_active` | 备异常 | 主健康 | `normal` | 主 |
| `standby_active` | 备异常 | 主也异常 | `both_down` | 空 |
| `standby_active` | 主恢复 | — | `standby_active` | 备，不自动切回 |
| `standby_active` | 用户 failback | 主健康 | `normal` | 主 |
| `standby_active` | 用户停止主但主未接管 | — | `normal` | 备提升为主 |
| `standby_active` | 用户停止当前接管的备 | — | `manual_hold` | 空 |
| `manual_hold` | 用户接管备 | 备健康 | `standby_active` | 备 |
| `manual_hold` | 用户切主 | 主健康 | `normal` | 主 |
| `manual_hold` | 用户启动首选主用 | 主健康 | `normal` | 主 |
| `manual_hold` | 主自动恢复 | — | `manual_hold` | 空，不自动恢复 |
| `both_down` | 主恢复 | 硬健康 + CONNECT 成功 | `normal` | 主 |
| `both_down` | 主未恢复、备恢复 | 硬健康 + CONNECT 成功 | `standby_active` | 备 |
| `flapping` | 用户 reset | 健康稳定 | `normal` 或 `standby_active` | 按健康 |

### 3.3 语义

- 只有非计划异常才自动切备。
- 用户停止、升级、重启走 `manual_hold` 或 `maintenance`。
- 维护窗口（内核升级/回滚/上传）里没有健康候选时，按 `fallback_action=direct` 清 LAN 默认后写 `manual_hold` + `active_egress=NULL` + `last_reason=maintenance_direct`，作业成功且 `restore_active_on_success=1` 时切回 `before_active`；`both_down` 只用于意外的双出口失效，两者共用清路由步骤但不共用状态。
- 主恢复只降为备，不自动切回。
- `manual_hold` 下健康事件不改变 active。
- `both_down` 允许按主优先、备其次自动恢复。
- `both_down` 对切片 scope 的语义是“本段成员回落默认 scope”，不是整 LAN 断网；全局 16 槽与 `lan_default_drop` 只由 `default_lan` 触碰。
- `flapping` 期间冻结自动切换，直到用户 reset 或冷却结束。

## 4. 三选项冲突

B 启动后选择默认 LAN，而 A 已接管，显示三个选项：

| 选项 | 结果 |
|---|---|
| 切换到 B | B 成为新的 `preferred_primary`，A 降为 `standby`，立即切换，A 不自动切回 |
| A 异常时自接管 | A 保持主，B 成为 `standby`；B 的 TUN 保持 active，但 SystemFlow 不指向它 |
| 取消 | B 不进入默认 LAN，可继续分配给组或设备 |

默认聚焦“A 异常时自接管”，但三个选项必须同时可见。

### 4.1 启动不自动加入默认 LAN

- 第一个应用启动、默认 LAN 没有 owner：自动接管。
- 已有 owner 时，第二个应用启动只完成物化和健康检查，不自动加入默认 LAN。
- `start` 返回 `scope_decision_required` 和三个选项；用户不选，应用仍可作为 group/device 出口。
- 用户选“取消”时，应用保持未分配，不影响默认 LAN。
- 应用从 `manual_hold` 启动，不自动恢复 active；需要显式 `takeover` 或 `switch`。
- 这样“启动 B”不会静默抢走 A 的 LAN。

## 5. 故障判定

健康信号：

- 进程存活。
- mixed 端口可连。
- controller 可访问。
- TUN 存在且 ifindex 有效。
- DNS 端口可用。
- `proxy_ready`：有可用出口节点。
- `api_ready`：控制器 API 可读。
- 可选主动探测：控制器延迟测试或轻量 TCP 探测。

判定参数：

- 硬健康检查（进程、端口、TUN）：连续 2 次失败、间隔 10 秒，判定异常。
- 主动探测：连续 2 次失败、间隔 60 秒，作为辅助信号。
- 连续 3 次成功、间隔 30 秒，判定恢复。
- 切换后 30 秒冷却。
- 1 小时最多 3 次，超限进入 `flapping`。
- 每个健康事件带 `health_epoch`，过期事件丢弃。

主动探测：

- 默认只在存在 standby 的 scope 开启。
- 默认 60 秒一次。
- 没有备位时不做额外探测，避免无意义开销。
- 探测由 adapter 的 `probe()` 提供，不直接由 scope 引擎拼应用 API。

### 5.1 探测契约

| 字段 | 默认 | 说明 |
|---|---|---|
| `method` | `controller_delay` | 控制器节点延迟测试；失败回退 TCP |
| `target` | 当前 active 节点 | 不固定外部域名，避免误判 |
| `timeout_ms` | 3000 | 单次超时 |
| `interval_s` | 60 | 探测间隔 |
| `failure_threshold` | 2 | 连续失败次数 |
| `success_threshold` | 3 | 连续成功次数 |
| `only_when_standby` | true | 无备位不探测 |

规则：

- 探测只作为健康信号之一；探测失败可以单独触发切换，但不把进程标死。
- 进程状态仍以硬健康检查为准；探测失败只把 egress 标 `degraded`。
- 进程、端口、TUN 三项任一硬失败，直接进入异常，不用等探测。
- 控制器 API 不可用时，`api_ready=false`；有备位时按异常处理。
- 探测失败不写 `failover`，只有真正切换才写。
- 探测结果带 `health_epoch`，过期结果丢弃。
- 探测不经过被测应用 TUN，避免自己证明自己。

实现现状（2026-12）：

- 落库探针是**接线级**独立循环（15 秒），不是 §5.1 的节点延迟探测；它只产 `HealthSnapshot` 布尔事实，写 `health_json`，**不驱动切换**。
- 切换判定仍是实时 `egress_proxy_ready`（mixed 端口真发 `CONNECT www.gstatic.com:443`，4 秒超时），与 10 秒 `health_tick` 同节拍，避免探针超时叠进切换决策。
- `api_ready` 用现读生效配置 `secret` 的 `ctrl_get("/proxies")` 判定，配置重生成换密钥不会误报 401。
- 前端健康总判定对 `proxy_ready`/`api_ready` 同时生效：端口通但代理不通、或控制器不可读，都会显示「部分异常」。

计划维护：

- `maintenance=true` 时不触发 failover。
- 有健康备位时切备，写 `maintenance` 事件。
- 没有备位时按 `fallback_action` 直连或丢包。
- 维护结束后，切到备位的不自动切回；只是 fallback 的按升级作业的恢复规则处理。

### 5.2 `both_down` 实现（v1.4）

进入条件：`auto_failover_allowed` 放行，active 硬健康连续失败达到 2 次，standby 不满足“硬健康 + 可 CONNECT”，或没有 standby。

数据面：

1. 拿 `SCOPE_PUBLISH_LOCK`，重读 scope 并复核 active / standby 仍不可用，避免与手动切换竞争。
2. `fallback_action=direct`：遍历 `MIHOMO_TUN_LINK_ID`、`SINGBOX_TUN_LINK_ID`，清掉仍带 `lan_only_default` 的 route 后 `insert_ipv4_link_route`；最后一张清掉时 `refresh_default_router` 调 `del_lan_default_slots_v4()`，`rt4_lan_default_map` 归零，LAN 回落到物理 WAN。
3. 若有旧 `flow_config_id`，按 UUID `delete_flow_cascade`，再 `reconcile_flow_match_map(..., &[])` 清 LAN-only 匹配。
4. 更新 scope：`active_egress=NULL`、`state=both_down`、`last_reason` 与 `system_flow.last_error` 同源（`both_down_direct` / `both_down_drop` / `both_down_slice_fallback`）、`version+1`；保留 `standby_egress` 供恢复。不更新 `last_switch_at` / `switch_count_1h`。
5. 更新 `system_flow`：`flow_id=NULL`、`flow_config_id=NULL`、`target_egress=NULL`、`state=disabled`、`compiled_revision+1`、`last_error` 同上。
6. 写 `failover_event`：`event_type=both_down`、`reason=both_down`、`actor=system`，detail 带 `fallback_action`、`standby_egress`、`compiled_revision`。

非默认 scope 的 `both_down`（切片回落，v1.11）：

- 步骤 2、3 的全局动作全部跳过（`both_down_touches_global_lan` 只为 `default_lan` 返回真）：不清 16 槽、不撤/不布 `lan_default_drop`、不删全局 flow。
- 改为调用 `rebuild_lan_scope_map`：`active_egress=NULL` 的 scope 不再贡献成员，这一段源地址在 LPM 表里落空，自然走默认 scope。
- `system_flow` 仍置 `disabled`，`last_error=both_down_slice_fallback`，界面据此区分“整 LAN 回落”与“切片回落”。
- 恢复同上：候选硬健康 + 可 CONNECT 后 `apply_scope_switch(force=true)` 重新发布，`system_flow` 回 `active`、LPM 成员回填，`last_reason=both_down_recovered`。

恢复：

- 每 10 秒健康轮询在 `state=both_down` 时只做恢复：先 `preferred_primary_egress`，再 `standby_egress`，去重。
- 候选必须 `egress_hard_healthy && egress_proxy_ready`，复用 `apply_scope_switch` 发布，事件 `auto_recover / both_down_recovered / system`。
- 恢复调用带 `force=true`，跳过 30 秒冷却与 1 小时 3 次上限；同时把 `switch_count_1h` 归零、`last_switch_at` 置空，避免恢复本身耗尽下一轮故障转移预算。
- 主恢复回 `normal`，仅备恢复回 `standby_active`。

`standby_active` 下的 active 失败：

- `standby_egress` 就是当前 active，不能把它再当备位；真正的候选是 `preferred_primary_egress`。
- 主健康且 CONNECT 成功时切回主，事件 `auto_failback / active_unhealthy / system`，状态回 `normal`。
- 主也不可用时才进入 `both_down`，避免“备用接管后备用再挂”被误判为双挂并直连。

`fallback_action=drop` 的真实打丢（已实现）：

- 数据面用一个独立的开关 map `lan_default_drop`（`BPF_MAP_TYPE_HASH`，key 恒为 0、value 非 0 即布防），不改动 `rt4_lan_default_map` / `route4_target_info` 的布局，避免 pinned map value size 变更导致复用失败。
- 白名单 `lan_default_drop_allow_v4`（key `__be32` 目标地址、value `u8`）：布防时由用户态把**路由器自己的 LAN IPv4 地址**（`ipv4_lan_ifaces` 里除 `WanReachable` 之外的 `iface_ip`）整批写入，撤防清空；每次布防先清旧条目，LAN 地址变了不会留过期豁免。
- `tc_lan_ingress_route.bpf.c` 的 v4 ingress 在广播判断之后、LAN cache 查询之前插一段判断：`flow_id == 0` 且开关布防时，命中白名单打 `ALLOW lan default v4 to router by drop switch` 并继续原路径，未命中才 `TC_ACT_SHOT`。位置必须在 cache 之前，否则记着旧 WAN slot 的缓存能绕过开关。v6 没有白名单，整体照旧丢弃。
- 布防时机：`both_down` 且 `fallback_action=drop`（`last_error=both_down_drop`）、以及维护窗口没有健康候选且 `fallback_action=drop`（`fallback_drop` 动作行）。两处都**先布防再写 DB**，失败时立刻收枪，不给“库里已断网、数据面还在走物理 WAN”的窗口。
- 撤防时机：任何一次成功发布（`publish_active_scope_locked` 两条成功返回）都撤枪，幂等；`fallback_drop` 的释放是“先回切成功、再撤枪”，回切失败则保持断网。
- 面板重启：开关 map 每次启动重建（`recreate_pinned_map`），启动时按 DB 补一次布防（`maintenance=1 + last_reason=maintenance_drop`，或 `system_flow.last_error=both_down_drop`），避免重启等于偷偷放行。
- 语义边界：丢的是 **flow 0 的 LAN 入口流量里目的地不在白名单**的那部分；到路由器自身 LAN 地址（面板 6443 / DNS 53 / SSH 22）的包放行，保证 LAN 侧还能撤销 `drop`。不是 `FlowTarget::Drop` 那套按规则丢包。IPv6 与 `ipv6_policy=drop` 无关，仍整体丢弃。

历史记录（本轮实现前）：`drop` scope 曾只落 `both_down_drop_pending`、不清 map，靠死 TUN ifindex 事实丢包，属未完成语义。

面板 stop 的数据面撤销：

- `app_stop` / `app_disable` / `app_uninstall` 对 mihomo 调 `tun_link::unregister`，对 sing-box 调 `unregister_singbox`，分别撤两条 link route。
- 撤 active 出口的 route 会触发 `refresh_default_router`：没有 `lan_only_default` 时 `del_lan_default_slots_v4()`，避免面板 stop 留下死 ifindex。
- 三条入口都在**停之前**调 `impact::quiesce`：先把指着该应用入口（mixed/controller 端口、`mihomo-tun` / `singbox-tun` 网卡）的 FLOW、挂在这些 FLOW 上的目的 IP 规则、转进这些端口的静态 NAT 记快照并置灰，再停进程。`app_disable` 一直如此；`app_stop` 与 `app_uninstall` 此前漏了这一步，导致「停一下再启」把规则留在死端口上、且没有快照可回放。
- 启动成功（`listening=true`）时 `impact::restore` 按快照回放；随后 `reattach_after_start` 把**因这台应用停掉而被摘空**的 scope 挂回去：只认 `preferred_primary_egress` 等于本接线、`active_egress` 为空、`state=manual_hold` 三种条件同时成立，写 `state=normal` / `last_reason=app_start_reattach` 后重新发布；发布失败逐个 scope 回滚指针，`scope_reattach.failed` 如实返回。用户自己切走过（`standby_active` 或指向别的出口）的 scope 一律不动。
- 非面板 stop（崩溃、systemd 直接停）仍由健康循环兜底：先切备，主备都不行再进 `both_down` 清 map；面板重启不会自动回挂 scope，需用户手动启动应用（这正是 `reattach_after_start` 的触发点）。

## 6. SystemFlow 编译器

每次 scope 状态变化都走同一套流程：

1. 解析 scope 的实际设备集合。
2. 按 `device > group > default` 取最具体 scope。
3. 校验组之间不重叠。
4. 生成匹配规则：设备、CIDR、MAC、DNS 规则统一编译。
5. 取 IPv4 `target = active_egress`。
6. IPv4 target 为空时按 `fallback_action` 生成 direct 或 drop。
7. IPv6 按 `ipv6_policy` 生成 direct/drop，v1 不允许编译到应用 TUN。
8. 若 `flow_id` 为空：普通 WAN target 按现有 Flow 分配器分配，创建 `flow_configs` 行，回填 `flow_id` / `flow_config_id`；mihomo TUN 走 6.1 的 LAN-only 分支，不创建 `flow_configs`。Phase 1 影子记录不执行此步。
9. 普通 WAN target：`compiled_revision + 1`，先写 pending；mihomo TUN 不写 pending，走 6.1。
10. 普通 target 原子发布到 eBPF；mihomo TUN 先插入带 `lan_only_default` 的路由，再写 `active`。
11. 发布成功后更新 `target_egress`、`state=active`。
12. 失败则保留旧 revision，`state=error`，写事件。

IPv6 的地址边界、AAAA 和策略见 [addressing-and-ipv6.md](addressing-and-ipv6.md)。

约束：

- `SystemFlow.target` 永远等于 `active_egress`。
- failover 只改 target，不改匹配规则。
- 用户不能直接写系统 Flow。
- 发布失败不能把 active 改一半。

### 6.1 应用 TUN 作为默认 LAN 出口

mihomo TUN 的 `link_chain_id=0`，不能走通用 WAN egress slot；它通过 flow 0 + `rt4_lan_default_map` 成为默认 LAN 出口：

1. `preview` 返回 `mode=lan_default_redirect`、`publishable=true`、`target_chain_id=0`。
2. 校验 `proxy_ready` 且至少一个节点 alive，或 mixed 端口真实 CONNECT 成功。
3. 给 TUN route 打 `lan_only_default=true`，写 `rt4_lan_default_map` 的 flow 0 slot 0–15；不写 `rt4_slot_map` 的 flow 0。
4. `system_flow` 写 `flow_id=0`、`flow_config_id=NULL`、`state=active`；不创建 `flow_configs`。
5. 若旧发布是普通 Flow，删除旧 `flow_configs` 并清空 `flow_match_map`，防止非 0 flow 先命中。
6. `tc_lan_ingress` 在查 LAN cache 前先查 `rt4_lan_default_map`；命中则跳过 cache，走 `pick_wan` 的 LAN default 分支。
7. 主机与管理面仍走内核物理默认路由；`tc_wan_egress_route` 不引用 LAN default map。

`sync_system_flow()` 不得把已发布的 LAN-only Flow 写回 `pending`；重启时 `tun_link` 只在 `state=active` 下恢复 `lan_only_default`。完整契约与验收见 [phase-2-system-flow.md](phase-2-system-flow.md)。

## 7. conntrack 与流量切换

切换 active 后必须：

1. 按 scope mark 清 conntrack。
2. 按 scope 清 DNS 缓存。
3. 更新 SystemFlow revision。
4. 写 `FailoverEvent`。
5. 推送 UI 状态。

DNS 的 scope 标记、缓存失效和 direct/drop 行为详见 [dns-and-failover.md](dns-and-failover.md)。

不清 conntrack 会出现“新连接通了、旧连接还断着”；不清 DNS 会出现“域名还解析到旧出口”。

## 8. fallback 策略

| 值 | 行为 | 适用 |
|---|---|---|
| `direct` | active 为空时走默认 WAN | 默认，避免全家断网 |
| `drop` | active 为空时丢包 | 需要防泄漏的 scope |

UI 必须明确提示：

- `direct`：代理已中断，当前直连。
- `drop`：代理已中断，当前断网保护。

## 9. 测试矩阵

- 首次启动自动接管 LAN。
- 第二个应用三选项分别生效。
- 已有 owner 时启动第二个应用：不自动加入默认 LAN，返回 `scope_decision_required`。
- `manual_hold` 下启动应用：不自动恢复 active，需显式 takeover。
- 主异常自动切备，SystemFlow target 和 conntrack 同步。
- 手动停止不自动切备。
- 主恢复不自动切回。
- failback 正常回到主用。
- 备用不健康时不能设为主备。
- `both_down` 主恢复优先。
- 主备双停后 `rt4_lan_default_map` 为 0，`system_flow.state=disabled`。
- `both_down` 下只起主，14 秒内回 `normal`、map 恢复 16 条。
- `both_down` 恢复不受 30 秒冷却与 1 小时 3 次上限阻挡，且恢复后预算清零。
- `standby_active` 下停 active 备、主健康：自动回 `normal`，不误进 `both_down`。
- 面板 stop active sing-box 后 map 为 0，不留死 ifindex。
- VLESS Reality 节点链接经面板保存后，mixed 7892 的真实出口 IP 等于节点服务器。
- LAN 命名空间经 `rt4_lan_default_map` → `landscape-tun2` → Reality 节点出网，trace 的 `ip` 为节点地址。
- 停 mihomo 后自动切到 sing-box，LAN 命名空间仍能经真实节点出网；主恢复后 failback 回 mihomo。
- `fallback_action=drop` 双停后：`lan_default_drop` 有 1 个元素（key 0）、`lan_default_drop_allow_v4` 自动写入 `192.168.5.1`；LAN ingress 对非路由器目的实丢（`DROP lan default v4`），对路由器自身地址放行（`ALLOW lan default v4 to router`），恢复后两张 map 均为 0 元素。
- `fallback_action=drop` 维护窗口无健康候选：`update_scope_actions` 落 `fallback_drop/success/drop/restore_active=1`，scope `manual_hold` + `last_reason=maintenance_drop`，流程 `disabled` + `last_error=maintenance_drop`，窗口内开关布防；作业成功释放后回切 `before_active` 并撤枪。
- 1 小时超过 3 次切换进入 `flapping`。
- 维护期间不触发 failover。
- 发布失败保留旧 revision。
- preview 对 mihomo TUN 返回 `lan_default_redirect`，对非 mihomo chain-0 返回 `unsupported`。
- mihomo TUN 发布后 LAN 走 TUN，主机默认路由不变，SSH 22 不断。
- 连续两次重启后 LAN-only Flow 仍 active，`rt4_lan_default_map` 仍 16 条。
- LAN 旧缓存命中不能绕过 LAN-only 默认。
- 设备移入 group：有效 scope 变化，记 `scope_reassign`，不记 failover。
- 设备移出 group：回到 default_lan，按 default 的 active/fallback 处理。
- group 成员变化但有效 scope 不变：只刷新缓存，不动流量。
- `ipv6_policy=direct`：IPv6 不进应用 TUN。
- `ipv6_policy=drop`：IPv6 丢弃，DNS AAAA 抑制。

## 10. 完成标准

- 一个 scope 永远只有一个 active。
- 异常能切备，手动停止不自动切。
- `standby_active` 下恢复不自动切回。
- `both_down` 下按主优先、备其次自动恢复；主备都不可用时 LAN 不黑洞。
- SystemFlow 与 active 始终一致。
- 切换后旧连接不残留。
- 所有切换有事件可查。

## 11. 出口页只读展示契约（v1.33）

- 默认面只给结论：切换记录取该 scope 最近 24 条且剔除 `system_flow_publish`，时序按 `occurred_at` 倒序；接线行只显示子网、代理端口、`ifindex` 与健康标签。
- 技术层要显式触发：`显示全部` 弹层才展示该 scope 全部事件（含例行 Flow 发布），`详情` 抽屉才展示接线 ID/链路 ID/控制端口/DNS 端口/MTU/最近检查时间。
- 数据来源只读：`GET /app-wirings`、`GET /scopes`、`GET /failover-events`；页面无写入口，15s 静默轮询。
- 已知边界：`GET /failover-events` 当前按 scope 过滤后整份返回，忽略 `limit`，也无 `offset`/`total`；事件长期线性增长时的分页与保留策略列在 PROGRESS §3。
- 弹层与抽屉都不得改变 scope/active/system_flow，只消费快照。

## 12. 出口页分流拓扑契约（v1.34）

- 一条泳道三节点：`来源`（该 scope 的 `ipv4_cidrs`，默认 scope 为空时显示「默认全部 LAN」）→ `作用域判定`（`scope_kind` 标签 · `state` · `last_reason`）→ `当前出口`（`active_egress` 解析成 应用 · 网卡，附 `subnet` 与 `mixed_port`）。
- 连接线只用 CSS 绘制（线段 + 三角），不使用字符箭头；`state` 不改变节点颜色，避免把「状态色」当装饰。
- `出口池` 平铺全部 `GET /app-wirings` 项：健康点（`ok/partial/down/unknown` → 绿/黄/红/灰）+ 应用 + 网卡 + 健康文案；只交代「有几个出口、各自是否可用」，不重复详情抽屉里的端口/MTU。
- 页脚两句固定口径：`fallback_action`（直连 / 维护期断网）与「IPv6 跟随默认作用域直连、不做切片」。
- 响应式：≥760px 三节点同泳道；<760px 单列堆叠并隐藏连接线；任何宽度不得横向溢出。
- 拓扑只读，数据与事件卡共用 15s 轮询快照；不新增写入口，不改变 scope 状态。