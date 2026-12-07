# Phase 2：SystemFlow 发布与应用 TUN 默认 LAN 出口

- 状态：Implemented v1.0（2026-12-07，220 实测）
- 适用分支：`feat/m3-redesign`
- 关联文档：[scope-failover.md](scope-failover.md)、[app-wiring-contract.md](app-wiring-contract.md)、[addressing-and-ipv6.md](addressing-and-ipv6.md)
- 实现提交：`6ebb834a`（发布与 chain-0 门禁）、`645fbd9e`（LAN cache 绕过与重启保护）

## 1. 目标与边界

Phase 2 只解决一件事：把 scope 的 `active_egress` 发布成真实可执行的系统 Flow。

- 普通 WAN egress：写 `flow_configs`，分配非 0 `flow_id`，按 `rt4_slot_map` 的 flow slot 转发。
- 应用 TUN（当前仅 mihomo）：不写 `flow_configs`，由 flow 0 + `rt4_lan_default_map` 承载默认 LAN，主机与管理面仍走物理 WAN。
- 两者共用 `system_flow` 状态、`scope_ownership.version` 与 `FAILOVER_EVENT` 审计，不新增第二套发布状态。

非目标：

- 不把应用 TUN 写进内核默认路由。
- 不让 `tc_wan_egress_route` 参与 LAN 默认选择，避免误判本机/管理面流量。
- 不支持 mihomo 以外的 chain-0 目标；sing-box TUN 接入留到 Phase 5。

## 2. 目标分类

`preview_system_flow` 先把 active egress 分成四类，`mode` 与 `publishable` 一一对应：

| 条件 | `mode` | `publishable` | 说明 |
|---|---|---|---|
| `app_id=mihomo` 且 `link_chain_id=0` | `lan_default_redirect` | true | 走 LAN-only 默认，不写 `flow_configs` |
| `chain_id != 0` | `flow_match` | true | 走通用 WAN egress slot |
| `chain_id = 0` 且非 mihomo | `unsupported` | false | 没有 egress root，发布会把 LAN 打黑 |
| route 未注册 | `unregistered` | false | TUN 尚未物化或路由表未同步 |

`target_chain_id` 始终回显实际 `link_chain_id`，没有 route 时为 `null`。`ipv4_cidrs` 来自当前 LAN 地址表；为空时 preview 与 publish 都拒绝，避免编译出空匹配。

## 3. 发布流程

### 3.1 通用 WAN egress

1. 校验 `link_chain_id != 0`。
2. 取 LAN CIDR，做 WAN/管理面重叠校验。
3. 创建或复用 `flow_configs`，按 `FlowRuleService` 分配 `flow_id`，回填 `flow_config_id`。
4. 写 `system_flow.state=active`、`compiled_revision+1`。
5. 发布到 eBPF slot；失败保留旧 revision 并回滚。

### 3.2 mihomo TUN / LAN-only 默认

1. 校验 `app_id=mihomo` 且 `link_chain_id=0`；其他 chain-0 目标返回 `E_SYSTEM_FLOW_UNSUPPORTED_TARGET`。
2. 校验 mihomo 有可用节点：`proxy_ready=true`，且至少一个节点 `alive=true` 或 mixed 端口真实 CONNECT 成功。
3. 给 TUN route 打 `lan_only_default=true`，由 `refresh_default_router` 写入 `rt4_lan_default_map` 的 flow 0 slot 0–15；`rt4_slot_map` 的 flow 0 仍是物理 WAN。
4. 不创建 `flow_configs`；`system_flow` 写 `flow_id=0`、`flow_config_id=NULL`、`state=active`、`compiled_revision+1`。
5. 若之前是普通 Flow，先删旧 `flow_configs`，再清空 `flow_match_map`，防止非 0 flow 继续命中同一 LAN CIDR。
6. 写 `system_flow_publish` 事件，`detail_json.mode=lan_default_redirect`。

`rt4_lan_default_map` 的定义在 `landscape-ebpf/src/bpf/route/route4_lan_default.h`，只有 `tc_lan_ingress` 读取；`tc_wan_egress_route` 不引用它，因此主机主动发包和管理面回程不会跟随 TUN。

### 3.3 LAN cache 顺序

`tc_route4_lan_ingress` 必须在 `route4_search_cache_in_lan` 之前判断 LAN-only 默认：

```text
flow 0 + rt4_lan_default_map 命中
  -> 跳过 LAN cache
  -> learn_src_ip_mac
  -> tc_route4_lan_redirect_check_in_lan
  -> route4_flow_verdict
  -> tc_route4_pick_wan_in_lan（优先 LAN default，miss 回退 slot map）
```

否则切换前缓存的 `ens18 / mark 0` 会在 cache 命中后直接 `bpf_redirect(ens18)` 并返回，`pick_wan` 永远不执行，表现为“map 写对了但 LAN 仍直连”。

## 4. 重启与幂等

`sync_system_flow()` 是应用健康刷新入口，不是用户发布入口。它不能把用户已发布的 active Flow 降级：

- 当 `state=active`、`flow_id=Some(0)`、`flow_config_id=NULL`、`target_egress=当前 mihomo wiring` 时，直接返回，不写 `pending`。
- `tun_link::register_in` 只在 `system_flow.state=active` 时把 `lan_only_default` 重新挂回 TUN route；`pending` 不会被自动激活，避免 clean baseline 被误发布。
- 重启后由 `refresh_default_router` 重建 `rt4_lan_default_map`，再把 flow 0 留在物理 `rt4_slot_map`。

判定抽成纯函数 `keeps_published_lan_default(...)`，单测 `lan_default_survives_app_health_sync` 覆盖 active/0/null/同 wiring 为 true，pending、flow 1、不同 wiring 为 false。

## 5. API 契约

### 5.1 Preview

```http
GET /api/v1/scopes/{scope_id}/system-flow/preview
```

成功 200：

```json
{
  "scope_id": "2b450a68-cfc5-46ee-a4f9-887d836991ec",
  "target_egress": "ad0149ea-4a7c-463f-abf1-cf1d572ef52e",
  "target_iface": "landscape-tun",
  "target_chain_id": 0,
  "ipv4_cidrs": ["192.168.5.0/24"],
  "publishable": true,
  "reason": null,
  "mode": "lan_default_redirect"
}
```

`reason` 只在 `publishable=false` 时是字符串。

### 5.2 发布与切换

`POST /api/v1/scopes/{scope_id}/switch`：

```json
{ "to": "primary", "expected_version": 3 }
```

- `to=primary|standby`；`expected_version` 可选，不匹配返回 409 `E_VERSION_CONFLICT`。
- 目标与当前已发布 active 相同时返回 200，`noop=true`，`published.noop=true`，不递增 revision。
- `manual_hold` 下用 `POST /api/v1/scopes/{scope_id}/takeover`；非 `manual_hold` 返回 409 `E_SCOPE_DECISION_REQUIRED`。
- 切回主用：`POST /api/v1/scopes/{scope_id}/failback`。
- 解除 flapping：`POST /api/v1/scopes/{scope_id}/reset-flapping`；成功后 scope `version+1`。

### 5.3 错误码

| 错误码 | HTTP | 场景 |
|---|---|---|
| `E_SYSTEM_FLOW_UNSUPPORTED_TARGET` | 409 | 非 mihomo 的 chain-0 目标 |
| `E_SYSTEM_FLOW_PUBLISH_FAILED` | 409 | 无 LAN CIDR、mihomo 无可用节点、数据库发布失败等 |
| `E_MANAGEMENT_CIDR_OVERLAP` | 409 | LAN CIDR 与 WAN/管理面地址重叠 |
| `E_STANDBY_NOT_READY` | 409 | scope 没有 active egress 或备位未就绪 |
| `E_VERSION_CONFLICT` | 409 | `expected_version` 不匹配 |
| `E_FLAPPING_LOCKED` | 409 | scope 处于 flapping |
| `E_FAILOVER_COOLDOWN` | 409 | 切换冷却未结束 |

统一响应体：`{ "code": "...", "message": "...", "detail": {...} }`。前端只按 `code` 分支，不解析中文 `message`。

## 6. 验收矩阵（220 实测）

数据面：

- `rt4_lan_default_map` 16 条，flow 0 slot 0–15 → `ifindex=4 / landscape-tun / link_chain_id=0`。
- `rt4_slot_map` flow 0 仍是 `ifindex=2 / ens18 / link_chain_id=1`。
- LAN `curl https://api.ipify.org` → `45.32.139.184`，与本机 mixed 代理出口一致。
- LAN `curl https://www.gstatic.com/generate_204` → 204。
- LAN `ping 223.5.5.5` 20 包，`landscape-tun` RX/TX 各 +20，ICMP 进入 TUN。
- 主机 `ip route` 仍是 `default via 10.0.0.1 dev ens18`，`ip rule` 无额外规则，SSH 22 全程可用。

控制面：

- `switch to primary` 同目标 → 200 `noop=true`。
- `failback` 同目标 → 200 `noop=true`。
- `takeover`（normal）→ 409 `E_SCOPE_DECISION_REQUIRED`。
- `switch to standby`（无备位）→ 409 `E_STANDBY_NOT_READY`。
- `switch` + `expected_version=999` → 409 `E_VERSION_CONFLICT`。
- `reset-flapping` → 200，scope version `2→3`，`system_flow` 仍 active。
- 连续两次 `systemctl restart landscape` 后：`system_flow=active / flow_id=0 / flow_config_id=null / compiled_revision=5`，map 16 条，LAN 仍走代理。

## 7. 已知缺口

- `preview_system_flow` 对“scope 不存在”仍返回 409 `E_SCOPE_DECISION_REQUIRED`，语义上应为 404 `E_SCOPE_NOT_FOUND`；修复前前端不要把它当“需要三选一”处理。
- preview 目前不预检 mihomo 的 `proxy_ready` 与 alive 节点，可能出现 `publishable=true` 但 publish 才报 `E_SYSTEM_FLOW_PUBLISH_FAILED`。发布前仍以 publish 的错误为准。
- 物理出口的 active Flow 在服务重启后仍会被 `sync_system_flow` 写回 `pending`；本轮只保护 LAN-only TUN，未改普通 Flow 的重启语义。
- 外部 6443/6300/80 的可达性未在本次复测范围内；22 管理面已验证不受 TUN 影响。

## 8. 实施记录

- 2026-12-07：`6ebb834a` 落地 SystemFlow 发布、TUN chain-0 门禁与 preview。
- 2026-12-07：`645fbd9e` 修复 LAN cache 绕过与重启打回 `pending`，新增 `rt4_lan_default_map`、`keeps_published_lan_default` 与单测。
- 最终二进制：`ce7d635ad3e345bd64a817bc115cfe72b9bac5df20dcf1178ac9ab7397c7209e`。
- 220 部署日志：`/root/.landscape-router/deploy-clean-20261207-0828.txt`。
- 220 最终验证日志：`/root/.landscape-router/final-verify-20261207-0916.txt`。
