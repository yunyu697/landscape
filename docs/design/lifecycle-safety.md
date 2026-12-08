# 生命周期安全设计：quiesce、stop、disable、uninstall

- 状态：目标契约 v1.1（`disable` 已接 quiesce；`app_stop` / `app_uninstall` 未接，截至 2026-12-07）
- 关联文档：[app-wiring-contract.md](app-wiring-contract.md)、[scope-failover.md](scope-failover.md)、[update-and-maintenance.md](update-and-maintenance.md)

## 1. 背景

截至 2026-12-07，代码里仍有几条会导致断网或黑洞的路径（`disable` 已接 quiesce，`stop` / `uninstall` 未接）：

- `app_stop` 只停进程并 `unregister`，不做 quiesce。
- `app_uninstall` 卸载后不 quiesce，SystemFlow 可能还指向已删除的 TUN。
- `watch_loop` 发现接口不存在时只清 `registered`，不主动撤销旧路由。
- 用户 Flow 允许空出口，命中后 eBPF 丢包。
- 用户 Flow 可以指向应用 TUN。

Phase 2 的目标是：任何停止、卸载、禁用，都先把流量安全移走，再动进程。

## 2. 原则

1. 先撤流量，再停进程。
2. 先编译成功，再执行破坏性动作。
3. 停止不等于故障，不自动切备。
4. 卸载当前接管应用，必须选接管方或明确接受 fallback。
5. 所有操作幂等。
6. 失败只能停在“应用还在跑、流量已撤走”的安全侧。

## 3. quiesce 契约

`quiesce(app_id)` 是独立命令，不直接等于 stop。

执行顺序：

1. 获取应用锁和 scope 锁。
2. 解析该应用参与的所有 scope，标记角色：主用、备用、当前接管。
3. 如果应用是 `active`：
   - 先把 scope 的 `active` 置空；
   - 按 `fallback_action` 编译 SystemFlow 为 direct 或 drop；
   - 发布成功后才继续。
4. 如果应用只是 `standby`：
   - 从 standby 移除；
   - 不影响当前 active。
5. 如果应用是 `preferred_primary` 但当前 active 是别人：
   - 把当前 active 提升为 primary；
   - 避免留下悬空角色。
6. 按 scope mark 清 conntrack。
7. 写 `FailoverEvent`：`event_type` 由调用方传入（`manual_stop`、`maintenance`），`reason` 取 `app_stop`、`app_disable` 或 `kernel_upgrade`。
8. 返回 quiesce 结果，交给 stop 继续。

### 3.1 跨 scope 原子性

一个应用可能同时是 `default_lan` 的主用、某个 group 的备用、某个 device 的 active。quiesce 不能一个 scope 一个 scope 地边撤边停。

规则：

1. 先解析全部 scope，按 `scope_id` 排序。
2. 按同一顺序获取 scope 锁，避免与切换/升级互相死锁。
3. 在内存里为每个 scope 生成新的 SystemFlow revision，全部编译成功后才进入发布。
4. 发布阶段任一 scope 失败：把已发布的 scope 回滚到旧 revision，应用保持运行，返回 409。
5. 全部发布成功后，才允许停进程。
6. 每个 scope 写一条 `FailoverEvent`，共用同一个 `operation_id`。
7. 如果应用在某个 scope 只是 standby，只移除备位，不影响该 scope 的 active。

不允许出现“default_lan 已撤、group 还没撤，进程已经停了”的中间态。

失败处理：

- SystemFlow 编译或发布失败：中止 quiesce，应用保持运行，scope 不变，返回 409。
- conntrack 清理失败：记录警告并重试一次，不中止。
- 事件写入失败：不回滚流量操作，补写审计并标记 `partial`。

## 4. stop 分支

| 应用当前角色 | 停止后 | active | 说明 |
|---|---|---|---|
| 无 scope | 只停应用 | 不变 | 不影响任何流量 |
| `normal` 的主用 | `manual_hold` | 空 | 不自动切备，按 direct/drop 保底 |
| `normal` 的备用 | `normal` | 主用不变 | 只移除备位 |
| `standby_active` 的当前接管 | `manual_hold` | 空 | 主用不自动接回 |
| `standby_active` 的主用但未接管 | `normal` | 备提升为主 | 流量已在备上，只清理角色 |
| `manual_hold` 的主用 | `manual_hold` | 空 | 状态不变 |
| `both_down` | `both_down` | 空 | 状态不变 |

API 语义：

- 默认 `mode=hold`，不自动切备。
- “先切备再停”由 UI 先调用 switch，再调用 stop，不隐式合并。
- 重复 stop 返回 200，状态不变。
- TUN 注销按 `AppWiring` 判断，不再写死 `id == Mihomo`。
- 从 `manual_hold` 重新 start，不自动恢复 active；必须显式 `takeover` 或 `switch`。

### 4.1 巡检与失联

`watch_loop` 不能只清 `registered`：

1. 发现应用 TUN 不存在或 ifindex 变化，先把 `AppWiring.state=degraded`。
2. 如果该应用是 scope 的 active，按异常路径触发 failover，而不是只清登记。
3. 如果应用是 standby，标记备位不可用，主用不变。
4. 接口恢复后重新登记，健康通过后由用户或自动策略恢复，不静默把流量切回。
5. 整个过程写 `FailoverEvent`，`reason=iface_lost` 或 `tun_missing`。

## 5. disable / reenable / enable

现有代码已经有这三个入口，但设计文档之前只写了 stop/uninstall。三个入口的语义必须分清，否则 UI 会把“停一下”和“从系统里摘掉”混为一谈。

| 入口 | 是否撤流量 | 是否停进程 | 是否取消开机自启 | 是否删除数据 | 是否重新登记 |
|---|---|---|---|---|---|
| `stop` | 是 | 是 | 否 | 否 | 否 |
| `disable` | 是 | 是 | 是 | 否 | 否 |
| `reenable` | 否 | 否 | 否 | 否 | 是 |
| `enable` | 运行中时是 | 运行中时重启 | 否 | 否 | 是 |
| `uninstall` | 是 | 是 | 是 | 是 | 否 |

### 5.1 disable

顺序：

1. `quiesce(app_id)`，按第 3 节处理全部 scope。
2. `systemctl disable --now`。
3. 注销应用 TUN。
4. `AppWiring.state=detached`。
5. `enabled=false`。

语义：

- 如果应用是 active：scope 进入 `manual_hold`，不自动切备。
- 如果应用只是 standby：移除备位，active 不变。
- 配置、profile、内核都保留。
- 重复 disable 返回 200，状态不变。

### 5.2 reenable

顺序：

1. 检查 profile 是否存在；不存在返回 `400 E_APP_NO_PROFILE`。
2. 只 `runtime::activate`，装回 unit/目录并登记。
3. `AppWiring.state=reserved`。
4. `enabled=true`。
5. 不启动进程。
6. 不回放 pending impact。

原因：进程没起来就恢复 Flow，规则会把流量导进一个空端口。必须等用户手动 `start` 成功后再恢复。

`reenable` 不参与 scope 角色恢复；它只回答“应用回到系统里了”。

### 5.3 enable（保存配置并登记）

`enable` 带 profile，语义是“保存配置并让它进系统”，不是“启动”。

- 如果应用原本没在跑：`runtime::activate`，只登记，不启动；不恢复 pending impact。
- 如果应用原本在跑：必须按新配置重启。这时会短暂停服，必须走维护接管：
  1. 设置 scope `maintenance=true`；
  2. 有健康 standby 则切备，无备则按 `fallback_action`；
  3. 重启；
  4. 健康通过后按维护恢复规则处理；
  5. `maintenance=false`。

不允许“运行中的应用保存配置直接 restart，不撤流量”，否则一次保存就会触发 failover。

### 5.4 与 stop 的区别

- `stop` 保留开机自启，重启机器后还会起来。
- `disable` 取消开机自启，重启机器后不会起来。
- `reenable` 只装回系统，不启动。
- `start` 才真正拉起进程并恢复 impact。

### 5.5 维护重启共用命令

运行中 `enable` 和内核升级都需要“先撤流量，再重启，再恢复”。抽成同一命令：

```text
maintenance_restart(app_id, reason, action)
```

顺序：

1. `lifecycle-impact` 预检，确认所有 scope 的处理方式。
2. 设置参与 scope 的 `maintenance=true`。
3. 有健康 standby 则切备；无备则按 `fallback_action`。
4. 执行 `action`（重启或换内核）。
5. 等端口和健康检查。
6. 按恢复规则处理：
   - 切到 standby 的（`switch_to_standby`），自动回切被升级的原 active，收敛成 `normal`；
   - 窗口里主动提主的（`switch_to_primary`），保持主位不自动回切；
   - 只是 fallback 的，按 `restore_active_on_success` 恢复。
7. `maintenance=false`，写 `maintenance_end`。

`app_enable` 和 `kernel::start_upgrade` 都必须走这个命令，不允许各自复制一套顺序。

## 6. uninstall 分支

| 应用当前角色 | 卸载条件 | 处理 |
|---|---|---|
| 无 scope | 直接卸 | quiesce → teardown → 删除接线 |
| 备用 | 直接卸 | 移除 standby → teardown |
| 当前接管，且有健康备用 | 必须指定 `reassign_to` | 先切到备用，再 teardown |
| 当前接管，无健康备用 | 必须确认 `fallback_action` | quiesce 到 direct/drop，再 teardown |
| 主用但未接管 | 可直接卸 | 当前 active 提升为 primary，再 teardown |
| 唯一主用且 active | 必须确认 fallback | quiesce 到 direct/drop，scope 转 `manual_hold`，再 teardown |

多 scope 时，按第 3.1 节一次性处理全部 scope；任一 scope 需要 `reassign_to` 但未提供，整个卸载中止，不能先删一半。

`runtime::uninstall` 当前内部会先 `disable`；Phase 2 必须把 quiesce 收到上层编排，`runtime::uninstall` 不再隐式做第二次 quiesce，避免重复事件和角色错乱。

接口：

```http
GET /api/v1/apps/{app_id}/lifecycle-impact?action=uninstall
```

```json
{
  "app_id": "mihomo",
  "scopes": [
    {
      "scope_id": "scope-default-lan",
      "role": "primary",
      "active": true,
      "standby": "sing-box",
      "standby_ready": true,
      "fallback_action": "direct",
      "affected_devices": 12
    }
  ],
  "requires_decision": true,
  "options": ["reassign", "force_fallback"]
}
```

```http
POST /api/v1/apps/{app_id}/uninstall
```

```json
{
  "reassign_to": "sing-box",
  "fallback_action": "direct",
  "confirm": true
}
```

错误：

- 缺少必要决策：`409 E_UNINSTALL_NEEDS_DECISION`
- 接管方不健康：`409 E_REASSIGN_TARGET_NOT_READY`
- 应用正在切换：`409 E_SCOPE_BUSY`

## 7. 失败与补偿

| 失败点 | 处理 |
|---|---|
| SystemFlow 编译失败 | 不停止应用，scope 不变，返回错误 |
| 进程停止失败 | 流量已撤，应用标 `degraded`，不重新接回 Flow |
| TUN 注销失败 | 接线标 `detached_with_error`，不重新接回 Flow |
| 数据库写入失败 | 启动时对账，`watch_loop` 发现进程不存在则补状态 |
| 并发 stop/uninstall | 按 `app_id` 串行化，后到者返回当前状态或 409 |
| 事件写入失败 | 补写审计，标记 `partial` |

任何情况下，不允许“进程已停、SystemFlow 仍 active 指向该应用”。

## 8. 影响面预览

`GET /api/v1/apps/{app_id}/lifecycle-impact` 返回：

- 参与的 scope 列表；
- 当前角色；
- 是否有健康备用；
- 停止/卸载后的 fallback；
- 受影响设备数；
- 需要用户做的选择。

这个接口是 UI 确认弹窗的唯一数据源，前端不再自己拼影响面。

## 9. 测试门禁

- 停主用、有备用：进入 `manual_hold`，备用不被自动激活。
- 停主用、无备用：SystemFlow 转 direct/drop，无黑洞。
- 停备用：scope 保持 `normal`。
- 停当前接管的备用：`manual_hold`，不自动回主。
- 停未接管的主用：备提升为主，状态 `normal`。
- 卸载当前接管、指定健康备用：先切换再删除。
- 卸载当前接管、不指定备用：必须确认 fallback。
- 模拟 SystemFlow 发布失败：stop 中止，应用仍运行。
- 模拟进程停止失败：流量已撤，应用 `degraded`，不重新接回。
- 重复 stop/uninstall：幂等。
- 并发 stop/uninstall：只有一个生效。
- 旧用户 Flow 不因 stop 被误删。
- disable active：scope `manual_hold`，不自动切备，unit 已 disable。
- disable standby：只移除备位，active 不变。
- reenable：只登记不启动，pending impact 不回放；手动 start 后才恢复。
- enable 运行中应用：先维护接管再重启，不产生 failover。
- 一个应用同时 active 在两个 scope：任一 scope 撤流量失败，整个操作中止，应用继续运行。
- 多 scope 发布中途失败：已发布 scope 回滚到旧 revision。
- TUN 被删、进程还在：标 `degraded`，active 触发 failover，不只是清登记。
- `manual_hold` 后 start：不自动恢复 active。
- `maintenance_restart` 中途失败：应用保持运行或可回滚，scope 不留下 `maintenance=true`。

## 10. 完成标准

- 任何停止和卸载都不会产生黑洞。
- 不会留下指向已删除接线的 SystemFlow。
- 不会留下 `active_egress` 指向不存在的应用。
- 自动切换只发生在真实故障，不发生在用户主动停止。
- 所有操作有审计。
