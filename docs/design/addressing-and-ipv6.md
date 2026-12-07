# 地址边界与 IPv6 设计

- 状态：目标契约 v1.2（sing-box `landscape-tun2` / `198.19.0.1/30` 已在 `feat/phase5-singbox-tun` 实现；IPv6 策略未扩展）
- 关联文档：[app-wiring-contract.md](app-wiring-contract.md)、[scope-failover.md](scope-failover.md)

## 1. 为什么单写一份

应用 TUN 是自动创建的，用户看不到“填一个不冲突的网段”这一步。冲突必须在设计里提前挡住，不能等内核起来再报错。

IPv6 也不是“以后再说”的边角：如果 v1 只代理 IPv4，却让 IPv6 静默直连，用户会看到“部分网站走了代理、部分没走”，这比明确阻断更难排查。

## 2. 固定地址

| 对象 | 地址/网段 | 说明 |
|---|---|---|
| mihomo TUN | `198.18.0.1/30` | `landscape-tun` |
| sing-box TUN | `198.19.0.1/30` | `landscape-tun2`；已实现，对端 `198.19.0.2` |
| 用户 TUN | 用户自建 | 不得与上述重叠 |
| LAN | 系统接口实际网段 | 不得与上述重叠 |
| WAN | 上游接口实际网段 | 不得与上述重叠 |

应用 TUN 的地址是闭集的一部分，不允许用户编辑，也不允许应用自行改段。

## 3. 重叠校验

安装、首次启动、内核升级后重新物化，都必须做同一套校验。

校验对象：

- 所有 LAN 接口的 IPv4 地址和前缀；
- 所有 WAN 接口的 IPv4 地址和前缀；
- 用户 TUN 的地址和前缀；
- 其他应用 TUN 的地址和前缀；
- 系统保留段：`0.0.0.0/8`、`127.0.0.0/8`、`169.254.0.0/16`、`224.0.0.0/4`、`240.0.0.0/4`。

规则：

1. 不能只比较“完全相同”，必须判断双向包含关系。
2. 应用 TUN 的网段不能包含 LAN/WAN，也不能被 LAN/WAN 包含。
3. 两个应用 TUN 之间不能重叠。
4. 应用 TUN 与用户 TUN 之间不能重叠。
5. 前缀必须是合法值，主机位必须为 0。
6. 应用 TUN 不接受 `/0`、组播、环回、链路本地。
7. 冲突时返回 `422 E_SUBNET_OVERLAP`，并指出冲突对象和冲突网段。
8. 不做静默改段。应用 TUN 是固定段，冲突就拒绝物化，让用户先处理 LAN 或换应用。

## 4. Flow 与 CIDR 的关系

现有 CIDR 冲突只校验“完全相同”，这是不够的。

- eBPF 是 LPM，更具体的规则会覆盖更宽的规则。
- MAC 规则先查，IP 规则后查并覆盖。
- 因此“包含关系”不是配置冲突，而是优先级问题；但应用 TUN 的地址不能落进任何用户 Flow 的匹配范围，否则用户 Flow 可能把应用 TUN 的流量再导回应用，形成环路。

约束：

- 用户 Flow 的 `match` 不能包含任何应用 TUN 的地址。
- 用户 Flow 的 `target` 不能是应用 TUN。
- 应用 TUN 的地址不参与用户 Flow 的出口选择。
- 校验要同时检查精确匹配和包含匹配。

## 5. IPv6 策略

v1 的透明出口只覆盖 IPv4。应用 TUN 不安装 IPv6 默认路由，也不声明 `::/0`。

`ScopeOwnership` 增加：

| 字段 | 类型 | 默认 | 说明 |
|---|---|---|---|
| `ipv6_policy` | enum | `direct` | `direct` / `drop` / `proxy` |

取值：

| 值 | 行为 | 适用 |
|---|---|---|
| `direct` | IPv6 走默认 WAN，DNS AAAA 正常返回 | v1 默认 |
| `drop` | IPv6 丢弃，DNS AAAA 抑制 | 防泄漏 scope |
| `proxy` | IPv6 进应用 TUN | v1 不支持，预留 |

约束：

- v1 `proxy` 返回 `422 E_IPV6_PROXY_UNSUPPORTED`。
- `direct` 时 UI 必须标注“IPv6 直连，未代理”。
- `drop` 时 UI 必须标注“IPv6 已阻断”。
- `ipv6_policy` 变更属于计划变更，必须清 DNS 缓存和 conntrack。
- `fallback_action` 只决定“没有 active 时 IPv4 怎么走”；IPv6 由 `ipv6_policy` 单独决定。
- 如果未来某个应用声明 `ipv6_support=true`，才允许 `proxy`；当前闭集没有这个能力。

## 6. DNS AAAA

DNS 不能只按域名返回 AAAA，还要看查询者落在哪个 scope。

- `ipv6_policy=direct`：AAAA 正常返回。
- `ipv6_policy=drop`：对命中该 scope 的查询返回 NODATA，或不返回 AAAA。
- `ipv6_policy=proxy`：v1 不适用。
- DNS 缓存必须带 scope/policy 维度；策略变更后按 scope 清缓存。
- 不允许“DNS 返回 AAAA、数据面却 drop”造成长时间超时。

## 7. 与 SystemFlow 的关系

SystemFlow 编译器要同时生成 IPv4 和 IPv6 的处置：

- IPv4：按 `active_egress` / `fallback_action`。
- IPv6：按 `ipv6_policy`。
- `proxy` 未支持时，不允许把 IPv6 编译到应用 TUN。
- `drop` 时必须有明确的丢弃计数，便于 UI 显示“已阻断”。

## 8. 测试门禁

- 应用 TUN 与 LAN 完全相同：拒绝。
- 应用 TUN 被 LAN 包含：拒绝。
- 应用 TUN 包含 LAN：拒绝。
- 两个应用 TUN 重叠：拒绝。
- 应用 TUN 与用户 TUN 重叠：拒绝。
- 主机位非 0：拒绝。
- `/0`、组播、环回、链路本地：拒绝。
- 用户 Flow match 包含应用 TUN：拒绝。
- `ipv6_policy=direct`：AAAA 正常，IPv6 走默认 WAN。
- `ipv6_policy=drop`：AAAA 抑制，IPv6 丢弃有计数。
- `ipv6_policy=proxy`：v1 返回 422。
- 切换 `ipv6_policy`：DNS 缓存和 conntrack 按 scope 清理。
- 应用 TUN 不安装 `::/0`。

## 9. 完成标准

- 应用 TUN 不会和任何 LAN/WAN/用户 TUN 重叠。
- 用户 Flow 不会把应用 TUN 再导回应用。
- IPv6 行为在 UI、DNS、数据面三处一致。
- 不存在“DNS 有 AAAA、数据面静默丢”的隐性超时。
