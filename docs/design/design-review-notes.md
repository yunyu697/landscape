# 设计审阅记录：2026-12-06

- 状态：历史审阅记录（2026-12-06），不代表当前实现状态；现状见 [README.md](README.md) 的“当前状态”
- 范围：`docs/design/` 现有 10 份文档 + 2 份参考 SQL + 当前 `apps` 生命周期/升级代码
- 结论：设计主线成立，但原文档漏了 11 项会直接影响实现的边界；已补文档，未改代码

## 1. 审阅方法

1. 逐份读设计文档，列出“已写”“未写”。
2. 对照 `landscape-webserver/src/apps/mod.rs` 的实际入口：`stop`、`disable`、`reenable`、`enable`、`uninstall`。
3. 对照 `landscape-webserver/src/apps/kernel.rs` 的升级流程：镜像测速、校验、替换、出口闸门、回滚。
4. 对照现有 UI/Flow 约束，检查是否存在“设计没写、代码却已经能做”的路径。

## 2. 漏项与处理

| # | 漏项 | 证据 | 处理 |
|---|---|---|---|
| 1 | 只写了 `stop`/`uninstall`，没写 `disable`/`reenable`/运行中 `enable` | `mod.rs` 已有 `app_disable`、`app_reenable`、`app_enable`；`app_enable` 在应用运行时直接 `runtime::start` 重启 | 补 `lifecycle-safety.md` 第 5 节：三者语义、顺序、与 stop 的区别；运行中 `enable` 必须走维护接管 |
| 2 | 升级会停服，但没接 scope 维护接管 | `kernel.rs` 已有多镜像测速、sha256、gzip、版本号、出口闸门、回滚；停服/重启阶段没有 scope 协调 | 新增 `update-and-maintenance.md`：升级前 `maintenance=true`，有备切备，无备 direct/drop；~~升级后不自动 failback~~（2026-12-08 修订：切备成功改为自动回切原 active，切主成功才保持） |
| 3 | 一个应用可能同时服务多个 scope，quiesce 没有原子性 | `scope_ownership` 允许一个 `app_wiring` 对应多个 scope；原文档按单 scope 描述 | 补 `lifecycle-safety.md` 3.1：按 `scope_id` 排序加锁、全部编译成功再发布、任一失败回滚已发布 scope |
| 4 | 应用 TUN 子网只做“唯一”，没做包含关系校验 | `app_wiring.subnet UNIQUE` 只能防重复；现有 CIDR 冲突只校验完全相同 | 新增 `addressing-and-ipv6.md`：与 LAN/WAN/用户 TUN/其他应用 TUN 做双向包含校验；冲突 `422 E_SUBNET_OVERLAP` |
| 5 | IPv6 没有策略，可能“DNS 有 AAAA、数据面静默丢” | 现有 TUN 子网只有 IPv4；原文档未定义 IPv6 | 新增 `addressing-and-ipv6.md`：v1 只代理 IPv4；`ipv6_policy=direct/drop/proxy`，`proxy` v1 返回 422；AAAA 按策略处理 |
| 6 | 设备/组成员变化没有触发路径 | 原文档只写 `default < group < device` 的静态解析 | 补 `scope-failover.md` 1.1：成员变化触发 `scope_reassign`，不记 failover；新增 `POST /scopes/re-resolve` |
| 7 | 已有 owner 时启动第二个应用可能静默接管 | 原文档只写“第二个应用选择 LAN 时弹三选项”，没写启动时的行为 | 补 `scope-failover.md` 4.1：启动只物化，不自动加入默认 LAN；返回 `scope_decision_required` |
| 8 | TUN 注销写死 `mihomo` | `app_stop`/`app_disable`/`app_uninstall` 都有 `if id == AppId::Mihomo { tun_link::unregister(...) }` | 补 `lifecycle-safety.md` 第 4 节：按 `AppWiring` 判断，不再写死应用 |
| 9 | `watch_loop` 发现接口不存在只清 `registered` | 原文档只在背景里提了一句，没有要求触发 failover | 补 `lifecycle-safety.md` 4.1：标 `degraded`，active 触发 failover，不只清登记 |
| 10 | `health()` 没有统一快照契约 | 原文档只列了健康信号，没有字段级 schema | 补 `app-wiring-contract.md` 适配器契约：`HealthSnapshot` 字段；`proxy_ready` 与 `api_ready` 分开 |
| 11 | Phase 1 的 `system_flow.flow_id` 写成 `TEXT`，且回填直接建真实 Flow | 现有 `flow_configs.flow_id` 是 `INTEGER UNSIGNED`（`u32`）；Phase 1 要求零行为变更 | 改为 `system_flow_id` UUID 主键、`flow_id`/`flow_config_id` 可空；Phase 1 只建影子行，Phase 2 才物化 `flow_configs` |

## 3. 已定决策

| 决策 | 取值 | 理由 |
|---|---|---|
| 运行中保存配置 | 先维护接管，再重启 | 避免一次保存触发 failover |
| 升级后是否自动恢复 active | 有备位接管则保持备用；无备位默认恢复 | 有备时避免抢回；无备时用户升级的就是原应用 |
| IPv6 默认 | `direct` | 不破坏 IPv6 网络；UI 明确标注“未代理” |
| 默认保底 | `fallback_action=direct`；防泄漏 scope 显式改 `drop` | 普通 LAN 不能因为代理挂掉就全家断网 |
| 防泄漏 scope | `ipv6_policy=drop` | DNS AAAA 抑制 + 数据面丢弃，避免超时假象 |
| Phase 1 系统 Flow | 只建 `system_flow_id` 影子行，`flow_id`/`flow_config_id` 为空 | 不创建真实 `flow_configs`，保证零行为变更 |
| 更新作业进度 | `update_scope_actions` 按 scope 拆行，`update_jobs` 不存 JSON | 避免整段 JSON 双写；单 scope 失败可单独记录 |
| 作业阶段迁移 | 只允许 7.1 表内迁移，CAS 写 stage；`done`/`failed` 终态 | 防止 worker 任意跳阶段；也避免“回滚成功”被写成“升级成功” |
| 作业类型与通道 | `job_kind=upgrade/rollback/upload`；`channel` 只用于 `upgrade` 的 `stable/preview` | 现有 `channel` 兼职作业类型，导致 `done` 语义和前端分支都分叉 |
| Phase 3.5 作业模型 | 冻结为 7.5：三种 `job_kind`、各自阶段路径、`done`/`failed` 语义、`interrupted_stage` 必填 | 先固定口径再写 Rust，避免边实现边改枚举和终态 |
| 备份不能移走旧二进制 | `backing_up` 只复制/硬链接；`installing` 停服后原子 rename 覆盖 | 先 stop 再 rename 旧文件会留下目标路径缺失窗口，崩溃后旧版本起不来 |
| 重启核对的入口 | `reconciling` 必须记录 `interrupted_stage` | 只落 `reconciling` 会丢掉“中断前是 quiescing 还是 rolling_back”，无法决定中止补偿还是一律失败 |
| 中止补偿后的 scope 行 | `success → reverted` | 升级中止后流量已还给旧 active，不能继续显示 success |
| 应用 TUN 子网冲突 | 拒绝物化，不静默改段 | 应用 TUN 是固定段，改段会破坏闭集契约 |
| 组成员变化 | `scope_reassign`，不算 failover | 计划变更不应进入防抖计数 |

## 4. 仍未覆盖 / 后续

- `tailscale0` 已补 `impact_ifaces`、`health_checks` 和停止/卸载不影响 scope 的规则；实现时仍需核对 systemd unit 与接口名。
- 主动探测已补 `probe()` 契约和默认阈值；具体控制器接口和 TCP 回退实现还没写。
- `ipv6_policy=proxy` 需要应用声明 `ipv6_support=true`；当前闭集全为 false，等未来应用再开。
- `disable`/`reenable` 的前端入口和状态文案已补；HIG 视觉稿还没做。
- 更新作业的 `scope_actions_json` 已拆成 `update_scope_actions` 行，`update_jobs` 不存 JSON；DDL、阶段迁移表、重启恢复表和 `reverted` 补偿态已补，Phase 3.5 再落代码。
- 现有 `kernel.rs` 的 `JobState`/`channel`/`installing` 到新表的映射已补 7.4；作业模型已在 7.5 冻结，代码仍是旧模型，`job_kind`、`error`、`skipped`、阶段拆分都还没落 Rust。
- `maintenance_restart` 已抽成共用命令；代码尚未实现。

## 5. 核对入口

- 设计总览：`docs/design/README.md`
- 生命周期：`docs/design/lifecycle-safety.md`
- 升级维护：`docs/design/update-and-maintenance.md`
- 地址与 IPv6：`docs/design/addressing-and-ipv6.md`
- Scope：`docs/design/scope-failover.md`
- 契约与 schema：`docs/design/app-wiring-contract.md`
- 迁移：`docs/design/phase-1-migration.md`
- 能力清单：`docs/design/app-capability-manifest.md`
- DNS：`docs/design/dns-and-failover.md`
