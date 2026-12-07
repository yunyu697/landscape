# Scope 主备与故障接管设计

- 状态：目标契约 v1.3（手动 switch/failback/takeover 与自动切备已实现；`both_down`、主动探测未实现）
- 关联文档：[app-wiring-contract.md](app-wiring-contract.md)、[phase-2-system-flow.md](phase-2-system-flow.md)、[lifecycle-safety.md](lifecycle-safety.md)、[addressing-and-ipv6.md](addressing-and-ipv6.md)

> 本文的三选项、自动接管、flapping、`both_down` 是目标设计；当前代码已实现手动切换、硬健康自动切备与 flapping 锁定，`both_down` 恢复与主动探测仍未实现。实现边界以 [README.md](README.md) 的“当前状态”为准。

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
| `both_down` | 主恢复 | — | `normal` | 主 |
| `both_down` | 主未恢复、备恢复 | — | `standby_active` | 备 |
| `flapping` | 用户 reset | 健康稳定 | `normal` 或 `standby_active` | 按健康 |

### 3.3 语义

- 只有非计划异常才自动切备。
- 用户停止、升级、重启走 `manual_hold` 或 `maintenance`。
- 主恢复只降为备，不自动切回。
- `manual_hold` 下健康事件不改变 active。
- `both_down` 允许按主优先、备其次自动恢复。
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

计划维护：

- `maintenance=true` 时不触发 failover。
- 有健康备位时切备，写 `maintenance` 事件。
- 没有备位时按 `fallback_action` 直连或丢包。
- 维护结束后，切到备位的不自动切回；只是 fallback 的按升级作业的恢复规则处理。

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
- 恢复不自动切回。
- SystemFlow 与 active 始终一致。
- 切换后旧连接不残留。
- 所有切换有事件可查。
