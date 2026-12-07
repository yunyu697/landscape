# DNS 与故障接管设计

- 状态：目标契约 v1.1（按 scope 的 DNS 失效切换未实现；现状见 [README.md](README.md) 的“当前状态”）
- 关联文档：[scope-failover.md](scope-failover.md)、[app-wiring-contract.md](app-wiring-contract.md)

## 1. 目标

DNS 必须和 scope 的 active 出口保持一致：

- 切换出口后，新 DNS 查询走新出口。
- 缓存不能把旧出口的标记带到新连接。
- 应用自己的 DNS 端口只服务应用内部，不暴露给 LAN。
- 用户 DNS 规则不能指向应用 TUN 或应用 DNS。
- `direct` 和 `drop` 两种 fallback 下，DNS 行为必须可解释。

## 2. DNS 拓扑

```text
LAN client
   │ 53
   ▼
Landscape DNS
   │ upstream
   ├── direct WAN
   └── scope SystemFlow → active egress → app TUN → app proxy
```

应用 DNS：

```text
app → 127.0.0.1:1053/1054 → 127.0.0.1:53 → Landscape DNS
```

规则：

- LAN 只使用 Landscape DNS 的 53。
- 应用 DNS 端口只绑回环，不监听 LAN。
- 应用 DNS 的上游固定为 `127.0.0.1:53`，不能直连外网。
- 用户不能把 LAN DNS 改成应用 DNS。
- 应用 DNS 不参与 scope 主备，只有数据面 egress 参与。

## 3. Scope 判定

DNS 查询按客户端来源确定 scope：

1. 取查询源 IP。
2. 按 `device > group > default_lan` 解析有效 scope。
3. 如果该 scope 有 active，则 DNS upstream 走该 active 的 SystemFlow。
4. 如果 active 为空，按 `fallback_action` 走 direct 或 drop。
5. 没有匹配 scope 的查询走默认 Flow。

不能用“当前应用是谁”来判断 DNS 出口，必须用客户端 scope。

## 4. DNS 标记

DNS 规则只选择 scope，不直接选择应用 egress。

- 规则命中后，应答携带 `scope_id` 和对应 flow mark。
- 后续连接到该应答 IP 时，连接继承同一个 scope mark。
- SystemFlow 的 target 变化时，标记不变，target 自动跟随 active。
- 不允许 DNS 规则把应答标记到应用 TUN。
- 不允许 DNS 规则把应答标记到应用 DNS 端口。

这样切换时只需要改 SystemFlow target，不需要改 DNS 规则。

## 5. 故障切换时序

1. scope 的 active 从 A 切到 B。
2. SystemFlow.target 改为 B，编译 revision + 1。
3. 按 scope 清 DNS 缓存。
4. 按 scope mark 清 conntrack。
5. 新 DNS 查询按 scope 走 B。
6. 新连接按新应答走 B。
7. 写 `FailoverEvent`，UI 显示“DNS 与出口已切换”。

顺序不能反：先清缓存再切 target 会让查询短时间走旧出口；先切 target 再清缓存会让旧缓存继续指向旧标记。

## 6. DNS 缓存

缓存条目必须带 `scope_id`：

```text
cache_key = (scope_id, qname, qtype, qclass)
```

失效时机：

- scope active 变化。
- scope 主备关系变化。
- fallback_action 变化。
- ipv6_policy 变化。
- 应用停止/卸载导致 scope 变化。
- 维护接管开始和结束。
- 用户手动切换。

如果当前缓存实现不能按 scope 标记，降级为全量清空 DNS 缓存。全量清空是安全侧，但会影响所有 scope，必须在事件里标记 `dns_cache_full_flush=true`。

不允许：

- 切换后继续返回旧 scope 的缓存。
- 把全局缓存当成无 scope 缓存。
- 只清 conntrack 不清 DNS。

### 6.1 AAAA 与 IPv6 策略

DNS 缓存键里的 `qtype` 已区分 A 和 AAAA，但策略还要按 scope 判断：

| `ipv6_policy` | AAAA 行为 | 数据面 |
|---|---|---|
| `direct` | 正常返回 | IPv6 走默认 WAN |
| `drop` | 返回 NODATA，或不返回 AAAA | IPv6 丢弃 |
| `proxy` | v1 不适用 | v1 返回 422 |

约束：

- `drop` 下不允许先返回 AAAA、数据面再丢，否则客户端会等超时。
- `direct` 下 UI 必须标注“IPv6 直连，未代理”。
- `ipv6_policy` 变化按 scope 清 DNS 缓存和 conntrack。
- AAAA 过滤不能影响应用自己的 DNS 查询；应用 DNS 只绑回环。

## 7. fallback 行为

| fallback | DNS 行为 | 数据面 | 用户提示 |
|---|---|---|---|
| `direct` | upstream 走默认 WAN | 走默认 WAN | 代理已中断，当前直连 |
| `drop` | upstream 按 drop 处理，不返回新解析 | 丢包 | 代理已中断，当前断网保护 |

`drop` 下不提供旧 scope 的缓存命中，避免用缓存继续放行。DNS 失败和数据失败应同时出现，用户不会看到“能解析但连不上”的假象。

## 8. 应用 DNS 隔离

- mihomo DNS `1053`、sing-box DNS `1054` 只允许回环访问。
- 应用 DNS 的上游固定 `127.0.0.1:53`。
- 应用停止时，只停应用 DNS，不影响 Landscape DNS。
- 应用卸载时，删除应用 DNS 监听，不删除 Landscape DNS 配置。
- tailscale 的 MagicDNS 不进入 Landscape DNS 主路径；如启用，必须单独评审冲突。

## 9. UI 与 API

UI：

- DNS 规则的“出口”只显示 scope，不显示应用 TUN。
- 系统 Flow 卡片显示当前 target 和 DNS 状态。
- 应用详情显示“DNS 仅供应用内部使用”。
- 切换后 toast 明确“DNS 缓存已刷新”。

只读 API：

- `GET /api/v1/dns/scopes?device=...`：设备当前有效 scope 和 DNS 出口。
- `GET /api/v1/dns/cache?scope_id=...`：只读缓存摘要。
- `GET /api/v1/system-flows/{flow_id}`：包含 DNS 匹配摘要。

写接口沿用 scope/system-flow 的只读限制，不新增用户可改的 DNS target。

## 10. 测试矩阵

- A 切 B 后，新 DNS 查询走 B。
- 切换后旧 scope 缓存不再命中。
- 只清 conntrack 不清 DNS 时测试能暴露旧标记。
- `direct` fallback 下 DNS 和数据都直连。
- `drop` fallback 下 DNS 和数据都失败，不命中旧缓存。
- 应用 DNS 端口不能从 LAN 访问。
- 用户 DNS 规则不能指向应用 TUN。
- 用户 DNS 规则不能指向应用 DNS 端口。
- tailscale MagicDNS 开启时不影响默认 LAN DNS。
- `ipv6_policy=direct`：AAAA 正常返回，数据面走默认 WAN。
- `ipv6_policy=drop`：AAAA 返回 NODATA，数据面丢弃，无超时假象。
- `ipv6_policy` 变化后旧 AAAA 缓存不再命中。
- 全量清缓存降级路径可用，并写审计。

## 11. 完成标准

- DNS 出口始终跟随 scope active。
- 切换后没有旧缓存和旧 conntrack 残留。
- 应用 DNS 与 LAN DNS 完全隔离。
- `direct` 和 `drop` 的 DNS 行为与数据面一致。
- 所有 DNS 切换有事件和 UI 提示。
