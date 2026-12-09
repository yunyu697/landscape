# v6 对称切片：解阻塞清单与验收矩阵

> 状态：**前置已打通（2026-12-09 21:5x）**——RouterOS 已 `bound` 并拿到 `2408:8256:1475:5ee4::/64`，主路由自身 `ping6` 出网成立。**220 侧 2026-12-09 22:10 复核：地址与默认路由已落，但 v6 仍不通，卡点是 Landscape 自家 eBPF 双向吞 v6（§1.3），不是路由器**；故路径 A 的收口前置是 §2 路径 C 第 1–3 项。
> 本文回答三件事：卡在哪、需要谁动什么、解阻塞后按什么顺序做与怎么算通过。
> 归口进度仍在 [PROGRESS.md](PROGRESS.md) §3 #1，本文不复制进度。

## 1. 卡点（2026-12-09 21:00 复核，实测）

在 220 上直读：

```
ip -6 route show default                     → 空
ip -6 addr show mihomo-tun                   → 只有 inet6 fe80::…/64 scope link
ip -6 addr show singbox-tun                  → 无 inet6
ip -6 addr show（全部接口，筛 2xxx/3xxx）      → 无全局 v6
```

也就是说：路由器自身没有全局 v6 地址、没有 v6 默认路由，两块 TUN 也没有 v6 业务地址。
在这个状态下，v6 切片的任何断言（"这条 v6 源流量走了 mihomo-tun""切备后 v6 回落成功"）都无法得到可复现的出网证据——能写出来的只有"表写入成功 / LPM 成员挂上"这类局部事实，而 v4 侧已经因为同类"局部通过、端到端不成立"返工过两次（DT-609/611 一族）。

结论：**代码不是主要成本，可验证的出网路径才是。**

### 1.1 上游实测（2026-12-09 21:30，RouterOS 主路由 + Sluice 旁路由，全程只读）

拓扑：主路由 RouterOS `10.0.0.1`（`x86`，WAN 是 **PPPoE** `pppoe-out1`），旁路由 Sluice `10.0.0.2`，被测机 220 `10.0.0.220`（`default via 10.0.0.1 dev ens18`）。

| 位置 | 事实 | 含义 |
|---|---|---|
| RouterOS `/ipv6/dhcp-client` | `pppoe-out1` **STATUS = searching...**（`REQUEST=address,prefix`） | 上游一直没回 DHCPv6 租约/前缀，运营商侧没下发 v6 |
| RouterOS `/ip/address` | `pppoe-out1` = `10.41.250.13/32`（私网/CGNAT 段） | WAN v4 本身在 CGNAT 里 → 6in4（HE.net 那种）走不通 |
| RouterOS `/ipv6/address` | 唯一一条全局前缀 `::/64 from-pool=isp6`（br-lan）带 **X（DISABLED）**；其余全是 `fe80::` link-local + `::1/128` | LAN 没有可通告的全局前缀，RA 开着也通告不出东西 |
| RouterOS `/ipv6/nd` | 默认一条（`ra-interval 3m20s-10m`、`ra-lifetime 30m`） | 只差前缀，配置框架已在 |
| RouterOS `/ipv6/route` | 有一条 `DAv ::/0 pppoe-out1` | **不能当"有 v6"的证据**：pppoe-out1 上没有全局 v6 源地址，这条路由无法真正出网 |
| Sluice `10.0.0.2` | 只有 `::1` + `fe80::`；`ping6 2400:3200::1` = 网络不可达 | 旁路由侧同样无 v6 |
| 220 | 只有 4 个 `fe80::`（`br-lan`/`ens18`/`ens19`/`mihomo-tun`）；无 `::/0`；`ping6` = 网络不可达 | 被测机侧零 v6 出口 |

判定（21:30 当时的判断，**21:47 已被实测推翻**）：以为卡点在运营商未下发前缀。实际运营商早就开了 v6，见 §1.2。

### 1.2 真因与打通（2026-12-09 21:36–21:47，主路由实测）

真因是**主路由的 v6 防火墙把 DHCPv6 回包丢了**，不是运营商：

| # | 事实 | 证据 |
|---|---|---|
| 1 | `/ipv6/firewall/filter` 末条 `chain=input action=drop in-interface=pppoe-out1`，把上游回的 UDP 546（Advertise/Reply）全丢 | 90 秒窗口里 drop 计数 `119 包/24 180 B` → `125 包/25 327 B`，增量包长 ~186–200 B，正是 DHCPv6 报文尺寸 |
| 2 | 放行后客户端仍不重试（退避期不因防火墙变化唤醒） | 加规则后 150 秒状态一动不动；`disable`/`enable` 一次后**同一秒**转 `bound` |
| 3 | 真拿到前缀：`2408:8256:1475:5ee4::/64`（租期 3 天，`DAd ::/0 via fe80::8efd:18ff:fef5:72bb`） | `/ipv6/dhcp-client print detail` + `/ipv6/route print` |
| 4 | 前缀池被切成 `/72` 分片，`::/64 from-pool` 取不到地址（条目变 `I`/INVALID） | 打印注记 `address pool error: bad preferred prefix length- requested 64, but pool has 72!` |
| 5 | 改静态 `/64` 落在 br-lan 后，主路由自身 v6 出网成立 | `ping6 2001:4860:4860::8888` 3/3 回、`2400:3200::1` 有回包 |

落地在主路由上的三处改动（都可以逐条回滚）：

1. `/ipv6/firewall/filter` 加 `chain=input action=accept protocol=udp in-interface=pppoe-out1 src-port=547 dst-port=546 comment=dhcpv6-client-in`，插到 drop 之前（**顺序是全部意义所在**，加在末尾等于没加）。
2. 删掉原先那条失效的 `::/64 from-pool=isp6`（flag `I`，从没生效过），换成静态 `2408:8256:1475:5ee4::1/64 interface=br-lan advertise=no comment=landscape-v6`。
3. DHCPv6 客户端 `pool-prefix-length=64`（不改池切分，仅为将来跟池留口），并 `disable`/`enable` 一次触发重协商。

**RA 显式关闭（`advertise=no`）**：Sluice 上是 `accept_ra=1`、v6 未禁用，一旦发 RA 它就会拿到全局 v6 并改出口选路——正是用户说的"会影响代理"。所以当前形态是"主路由有 v6、LAN 主机不发 v6"，Sluice 与 220 实测仍只有 `fe80::`。

**未变项**：v4 全程零影响，改动前后 `ping 223.5.5.5` 都是 0 % 丢包；Sluice 与 220 的 v4 出口、mihomo/sing-box 运行态未动。


### 1.3 220 侧全局 v6 不通的真因（2026-12-09 22:05，220 侧实测）

前面几轮把"220 的 `ping6` 打不出去"记成"路由器收不到包"，是**错的**：在主路由 br-lan 上抓 ICMPv6，能看到成对的 echo request / echo reply（`BC:24:11:8D:5B:0F ↔ BC:24:11:F3:E5:B0`，三个往返）。链路与邻居解析都没问题。真正的拦截在 220 自己身上，是 Landscape 自己的 eBPF：

| # | 事实 | 证据 |
|---|---|---|
| 1 | 出向：220 的 3 个 echo 全被 `tc_route6_pick_wan_in_wan_egress` 丢弃，理由 `DROP default flow v6, no target` | `trace_pipe` 抓到 3 行同名 printk，PID 与 ping 进程一致 |
| 2 | 原因：`rt6_slot_map` 里没有 v6 默认流 target（该表 0 条），v4 有 target 所以 v4 一切正常 | `bpftool map dump pinned /sys/fs/bpf/landscape/default/rt6_slot_map`；`rt6_lan_map` 同为 0 条 |
| 3 | 入向：主路由回的 echo reply 到 220 后，`tc_wan_ingress_intro` 查不到 WAN 分派 trie 的 v6 root，直接 `return TC_ACT_SHOT` | ping 前后 `Icmp6InMsgs` / `Icmp6InEchoReplies` 计数一动不动（回包根本没进协议栈） |
| 4 | link-local 为什么"看起来正常"：`is_broadcast_ip6` 把 `fe80::/10` 当广播，进 intro/route 之前就早退 | `route_common.h` / `base/landscape.h`；实测 LL 双向 0 % 丢 |
| 5 | 反证：把主路由 LAN 的 `/64` 以 `ROUTE_TYPE_LAN, ifindex=ens18` 临时注入 `rt6_lan_map`，出向立刻放行、br-lan 上看到成对 echo/reply；但入向仍被 trie 挡死，`ping` 依旧 100 % 丢 | 注入前后 `bpftool map dump`（0 条 → 1 条）＋ br-lan 抓包；测完已删回 0 条 |

所以路径 A 不是"配个静态地址"就能达成的。要让 220 的全局 v6 真可用，最小是三件事，全部属控制面／loader：

1. `rt6_slot_map` 给默认流（flow 0）发布 v6 target，指向 ens18 这条链；
2. WAN 分派 trie 发布 v6 root（`::/0` 或至少 `2408:8256:1475:5ee4::/64`），否则任何回包在 intro 阶段就被 SHOT；
3. `rt6_lan_map` 把 LAN 的 `/64` 与 220 自己的 `::220/128` 作为 LAN 作用域落盘，让"dst 落在本接口"走 UNSPEC 放行。

这三条正是 §2 路径 C 的第 2 条，也就是说 **C 已不是"可并行"，而是 A 的前置**。


## 2. 剩下的两条路（前缀已在手上，问题只剩"给谁"）

### 路径 A：只给 220 静态 v6（推荐，不动 Sluice）

主路由 br-lan 已有 `2408:8256:1475:5ee4::1/64`（`advertise=no`）。给 220 手工落一份 v6：

- `ip -6 addr add 2408:8256:1475:5ee4::220/64 dev ens18`
- `ip -6 route add default via fe80::be24:11ff:fef3:e5b0 dev ens18`（主路由 br-lan 的 link-local）
- 判定口径：220 上 `ping6 2001:4860:4860::8888` 通、`ip -6 route get 2400:3200::1` 命中默认路由。

**2026-12-09 22:10 实测状态**：前两条已落（地址 `2408:8256:1475:5ee4::220/64`、默认路由 `via fe80::be24:11ff:fef3:e5b0`），但 `ping6` 仍 100 % 丢。真因不在路由器、不在邻居，而在 220 自己的 eBPF（§1.3）。所以本路径要能收口，必须先做 §2 路径 C 的第 1–3 项。

影响面：只有 220；Sluice 与其它 LAN 主机仍然没有 v6，代理选路不受影响。代价：前缀变更（租期 3 天）时要跟着改这两个值。

### 路径 B：LAN 真发 RA（要先把 Sluice 的 v6 关掉）

把静态地址改回 `advertise=yes`，全网 SLAAC 拿 v6。**前提**是先在 Sluice 上关 v6（`sysctl net.ipv6.conf.all.disable_ipv6=1` + `net.ipv6.conf.all.accept_ra=0` 持久化），否则它会被 RA 塞上全局地址、出口选路跟着变——那正是"v6 影响代理"的现场。

影响面：整个 LAN 的 v6 可达性；回滚是一条 `advertise=no`。收益：任何 LAN 客户端都能直接 `curl -6`，v6 切片验收不必依赖单机静态配置。

### 路径 C：先落代码、实机矩阵挂账（可与 A 并行）

不依赖 220 的 v6 条件，可立即做：

1. `scope_cidr` 复用现有 `family` 列，补 v6 成员写入/回灌的存储层与单测（不碰数据面）。
2. **v6 数据面自身成立（A 的前置，见 §1.3）**：`rt6_lan_map` 的 loader/编译路径按 v4 同名结构补齐（LAN `/64` 与主机的 `::/128` 作 `ROUTE_TYPE_LAN` 入表），`rt6_slot_map` 给默认流发布 v6 target，WAN 分派 trie 发布 v6 root；单测覆盖"表项增删、scope 归属、回滚撤成员"。
3. 发布侧按 `family` 收窄 match：v6 scope 只注入 v6 规则，v4 现役行为不变（回归测试必须证明 v4 未受影响）。
4. 文档与契约先行（本文件 + `scope-failover.md` 增补）。
5. 实机矩阵整段标注 `pending-v6-egress`，等 A 或 B 具备再补，**不接受**用回环/dummy 地址充当"已验证"。

## 3. 解阻塞后的验收矩阵（缺一条不算通过）

| # | 场景 | 期望 | 判据（必须可复现） |
|---|---|---|---|
| 1 | 基线 | v6 源流量按默认 scope 走主出口 | 从 LAN v6 客户端 `curl -6` 出网成功；`ip -6 route get` 命中 TUN；抓包见 v6 源地址 |
| 2 | 切片命中 | 指定 v6 源 CIDR 走备出口 | `rt6_lan_scope_map` 有对应成员；客户端出口地址/路径与主出口不同；v4 同源不受影响 |
| 3 | 切备 | 主出口健康失败 → v6 也切到备 | 10s 硬健康触发；切后 `curl -6` 仍通；`failover_event` 落库含 family=v6 |
| 4 | 回落 | 备位不可用 → v6 回落默认 | 回落只撤自身 LPM 成员；v4/v6 双侧路由表复原；客户端出网不中断超过一个探测周期 |
| 5 | 维护窗口 | `fallback_drop` 时 v6 也被丢，路由器自身 v6 免丢 | v6 客户端断、路由器自身仍能 `ping6`；与 v4 白名单同口径 |
| 6 | 回归 | v4 全部既有矩阵不变 | 现有 v4 矩阵逐条复跑通过，`flow_match_map`/`rt4_lan_scope_map` 计数与基线一致 |

## 4. 需要用户拍的一件事

只剩一件：**v6 给不给整个 LAN**。

- 走 A（只配 220 静态）：不碰 Sluice、代理选路零影响，代价是前缀变更要跟手改两个值。→ 我建议先走 A，把 v6 切片验收跑通，再谈要不要全 LAN。
- 走 B（LAN 发 RA）：必须先关 Sluice 的 v6，否则正是"影响代理"的现场；收益是所有 LAN 客户端都能直接出 v6。
- 若暂时都不动：走 C，把实现与单测落地、矩阵挂 `pending-v6-egress`；不会为了"看起来收口"而写没有出网证据的结论。
