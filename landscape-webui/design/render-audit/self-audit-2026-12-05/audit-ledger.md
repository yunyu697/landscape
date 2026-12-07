# Landscape 界面自查台账（HIG 单皮肤）

- 基准：DPP 1.9.1（`da463df`，2026-12-05 核对）
- 首轮建立：2026-12-05，对应报告 `ui-self-audit-2026-12-05.md`
- 规则：每轮复核全部未关闭项，不允许只报新增；`deferred` 必须写理由与复查触发条件
- 状态四值：`open` / `deferred` / `fixed` / `wontfix`

| ID      | 级别 | 问题一句话                                                                                           | 状态     | 首见       | 最近核对   | 延后理由                                                                                                  | 复查触发                                       |
| ------- | ---- | ---------------------------------------------------------------------------------------------------- | -------- | ---------- | ---------- | --------------------------------------------------------------------------------------------------------- | ---------------------------------------------- |
| AUD-00  | P1   | 门禁 36/36 全绿，但只覆盖 6 个选择器，控件/表单/表格未入判据                                         | fixed    | 2026-12-05 | 2026-12-05 | —                                                                                                         | 每次改 `audit-targets.json` 或加控件后         |
| AUD-01  | P1   | 输入/下拉圆角 12px（`base.css:356-366` 的 `!important`）覆盖 HIG 6px                                 | fixed    | 2026-12-05 | 2026-12-05 | —                                                                                                         | 删除该段并复测 config/login/conn               |
| AUD-02  | P1   | 连接页两层导航常驻；总上行/下行在汇总条与 KPI 各出现一次                                             | fixed    | 2026-12-05 | 2026-12-05 | —                                                                                                         | 合并导航或删重复后                             |
| AUD-03  | P1   | mihomo 状态与版本各出现两次（标题区 + 状态行）                                                       | fixed    | 2026-12-05 | 2026-12-05 | —                                                                                                         | 改标题区/状态行后                              |
| AUD-04  | P1   | 登录页未 HIG 化：卡 r18、输入 24/r12、主按钮 24 全宽、品牌文字贴边 10,1                              | fixed    | 2026-12-05 | 2026-12-05 | —                                                                                                         | 登录页改版后                                   |
| AUD-05  | P2   | 表格行 37px（合同 32），操作按钮 20 撑高                                                             | fixed    | 2026-12-05 | 2026-12-05 | —                                                                                                         | 行盒或操作单元内距调整后                       |
| AUD-06  | P2   | `/metrics/dns` 11 张指标卡 r8 / pad 16 18，其余页 r7                                                 | fixed    | 2026-12-05 | 2026-12-05 | —                                                                                                         | 删局部 8px 后                                  |
| AUD-07  | P2   | 空态图标 34px #c2c2c2（1.75:1）；3 页空态只有「暂无…」                                               | fixed    | 2026-12-05 | 2026-12-05 | —                                                                                                         | 空态组件统一后                                 |
| AUD-08  | P2   | 设置页目录横向溢出（240/236），常显横向滚动条                                                        | fixed    | 2026-12-05 | 2026-12-05 | —                                                                                                         | TOC 容器样式调整后                             |
| AUD-09  | P2   | 16–19.5px 图标按钮低于 24 命中区（刷新/搜索/拓扑工具）                                               | fixed    | 2026-12-05 | 2026-12-05 | —                                                                                                         | 图标按钮统一 28 外框后                         |
| AUD-10  | P2   | 页面标题位置/字重不统一（顶栏 vs 内容 h1；about 700）                                                | fixed    | 2026-12-05 | 2026-12-05 | —                                                                                                         | 标题规范定稿后                                 |
| AUD-11  | P2   | 两套错误页视觉（琥珀圆 vs emoji）；返回按钮对比 3.88:1                                               | fixed    | 2026-12-05 | 2026-12-05 | —                                                                                                         | 错误页统一后                                   |
| AUD-12  | P2   | 拓扑徽标漏英文原始枚举（`up`/`unknown`/`unsupport`），与中文界面混排                                 | fixed    | 2026-12-05 | 2026-12-05 | `FlowNode.vue` 徽标走 `link_state`/`dev_type`/`wifi_mode`，`TopologyDetailPanel.vue` 加 `wifiModeLabel()` | —                                              |
| AUD-12b | P2   | 拓扑图只画「桥成员」一种关系，WAN 口与 tun 天然无边（已定位：非数据缺陷，是语义缺口）                | fixed    | 2026-12-05 | 2026-12-05 | 新增「路由核心」枢纽节点：WAN 根口上联、其余根口下联，桥成员保留 L2 虚线；不新增后端字段                  | 新增接口关系类型或改边语义后                   |
| AUD-13  | P3   | 主题菜单混装外观与登录背景参数，「关闭」语义冲突                                                     | fixed    | 2026-12-05 | 2026-12-05 | `ThemeMenu.vue` 背景段独立 + i18n 改「无/None」                                                           | —                                              |
| AUD-14  | P3   | 侧栏父子同时浅蓝 pill，层级被拉平                                                                    | fixed    | 2026-12-05 | 2026-12-05 | 父级删 `aria-current` + `hig.css :has(.rail-child)` 去底                                                  | —                                              |
| AUD-D01 | P3   | 40×20 文字按钮命中区 <24（技能阈值）                                                                 | deferred | 2026-12-05 | 2026-12-05 | 20 为 HIG kit small 控件合同值，桌面指针场景可接受；改大会破坏已批密度                                    | 进入触控/遥控器场景，或用户反馈点击困难        |
| AUD-15  | P2   | mihomo 配置文件页动作按钮 22×11，文字被 overflow 裁（`sw 27 > cw 22`）                               | fixed    | 2026-12-05 | 2026-12-05 | `.cfg-actions` gap 10 + `padding:0` 压塌 tiny 钮 → 改 wrap + gap 4 + 24 高 / 12px / r6                    | 改配置列表动作行或按钮尺寸后                   |
| AUD-16  | P2   | mihomo 日志页深链 `?tab=log` 恒空（watch 无 immediate，`loadLogs` 0 次，异常被吞）                   | fixed    | 2026-12-05 | 2026-12-05 | watch 加 `{ immediate: true }`；实测复采渲染 201 行                                                       | 改页签切换/日志加载逻辑后                      |
| AUD-17  | P2   | mihomo 状态头不轮询：12.5s 仅 1 次 status 请求，内核停了仍显示运行中                                 | fixed    | 2026-12-05 | 2026-12-05 | 新增 5s `pollStatus()`（busy 跳过、失败保留旧值）；实测 1.8/6.8/11.8s                                     | 改状态刷新策略或加全局轮询后                   |
| AUD-18  | P2   | 设置页场景卡在 HIG 下「白卡白底 + 0 边框」，5 张未选卡没有面，像纯文本不可点（mihomo/sing-box 共用） | fixed    | 2026-12-05 | 2026-12-05 | M3 靠色阶分面、HIG 页底与卡面同为 `#fff` → 补 `0.5px var(--hig-separator)`，选中卡改填充 + 透明描边       | 改 `.scene-card` / `.option-card` 底色或换肤后 |
| AUD-19  | P1   | sing-box 编译把 `route.rule_set` 写成对象，1.14 要求数组，保存即被内核判 FATAL，应用无法启动         | fixed    | 2026-12-05 | 2026-12-05 | 改数组 + 每项自带 `tag`；`sing-box check` 通过后才落盘                                                    | 改 sing-box 规则集渲染或升内核大版本后         |
| AUD-20  | P1   | 远程 rule-set 首下走「默认出站」（代理），节点未通即自举死锁；1.14 把首下失败当 FATAL                | fixed    | 2026-12-05 | 2026-12-05 | 保存时后端 `curl -4` 预下载到 `rule-sets/<tag>.srs`，编译产物改 `type:local`；启动不再联网                | 改规则集缓存策略或内核支持离线包后             |
| AUD-21  | P2   | 共用 `MihomoInsight` 硬编码 `get_insight("mihomo")`，sing-box 详情页读的是 mihomo 的快照             | fixed    | 2026-12-05 | 2026-12-05 | 组件收 `kind` prop，`get_insight` / `run_speedtest` 都按传入 kind                                         | 改详情页组件复用方式后                         |
| AUD-22  | P2   | sing-box 组是嵌套的（`LAND-PROXY→LAND-AUTO→节点`），节点表为空、组节点数虚高、当前出口显示组名       | fixed    | 2026-12-05 | 2026-12-05 | `collect_egress_nodes` 递归取叶子；`resolve_egress` 顺着 `now` 解析到真实节点；连接链同样解析             | 改组结构或换内核后                             |
| AUD-23  | P3   | sing-box 连接规则未命中显示 `final`，与中文界面混排（mihomo 为 `Match`）                             | fixed    | 2026-12-05 | 2026-12-05 | `fmt_rule` 把 `final` 映射为「最终规则 / Final」，其余原样                                                | 改规则命中字段或内核改名后                     |

## 变更记录

- 2026-12-05 界面自查（Landscape HIG 单皮肤，HEAD `40d7eb93`）：新建台账，登记 AUD-00～AUD-14 与 AUD-D01；本轮 0 修复，全部待处理。
- 2026-12-05 按建议顺序修复第①～③步（220 实机复测）：
  - AUD-01：删 `base.css` 控件 12px 段与页签圆角，`hig.css` 新增 controls 段按合同写值；实测 `/config` 输入 24/r6、下拉 28/r7、文本域 57.1/r6。
  - AUD-05：`hig.css` 压 td 内 `.n-flex` row-gap 0；`/domains/certs` 数据行 37→33（32 + 0.5 分隔线，±2 内）。
  - AUD-00：门禁从 6 选择器扩到 47 断言（表单控件、表格标签、chip，含 7 个合同 token），反证注入 12px 能报红、恢复后 0 未达标。
  - AUD-02：`LiveMetric.vue` 删顶部汇总条，`ConnectViewSwitcher` 合单行（高 24，链接 18/13/r5）；`/metrics/conn/live` 5 卡 224×78 等距，总上行/下行各 1 处。
  - AUD-03：`MihomoInsight.vue` 删重复状态与版本；`/apps/mihomo` 运行中 1 处、`v1.19.34` 1 处。
  - AUD-04：登录页卡 r7 哑光（去 blur/玻璃覆盖）、标题 17/22 600、品牌 13/16 600 内缩 16、标签置顶 13、输入 24/r6、按钮 88×24 右对齐、页脚 32/11；亮暗底色 `#fff` / `rgb(38,38,41)`。门禁 0 未达标。
- 2026-12-05 第二轮续（按建议顺序 2）：AUD-06、AUD-09。
  - AUD-06：`DNSDashboard.vue` 的 `.summary-stat` / `.panel` 圆角 8→`var(--hig-r-7)`、内距 16 18→16；实测 4 张汇总卡与 10 张面板卡均 r7 / pad 16，门禁新增 `dns-card` / `dns-panel` 两条断言。
  - AUD-09：`hig.css` 新增 `--hig-ctl-h:24` 与图标按钮命中区规则（tiny/small/medium + `[aria-label]`），表格单元格内图标钮单独提到 24（td 行仍 32）；实测刷新 16→24、设置 20→24、拓扑节点钮 16→24、搜索此 IP 18×20→24×24，全站复扫仅剩 `/config` 输入框内嵌清除钮 24×18（跟随 24 高输入框，不单列为图标按钮）。门禁新增 `图标按钮 1440` 与 `图标按钮 mihomo 1440` 两条，共 59 条断言 0 未达标。
- 2026-12-05 第三轮（按建议顺序 3）：AUD-10、AUD-07、AUD-08、AUD-11，共 67 条断言 0 未达标。
  - AUD-10：实测 36 路由后把口径从「标题只在顶栏」修订为「内容区页面标题 17/22 600 一次 + 卡片标题 15/20 600」；`hig.css` 增 `.n-card .n-card-header__main` 15/20 600（Naive 默认 18/500），`Apps.vue` 24→17、`AppDetail.vue` 24→17/22、`About.vue` h1 30/700→17/22/600、h2 20/700→15/20/600、`GeoDatabase.vue` 14→15/20 600。实测 `/apps` 17/22、`/apps/mihomo` 17/22、`/about` 17/22 + 15/20、`/geo/domain` 15/20、全站卡片头 15/20 600（亮/暗同值）。
  - AUD-07：`hig.css` 空态图标统一 24px + `--hig-text2`（黑 55%，白底 4.7:1，替掉 34px #c2c2c2 的 1.75:1）；`EnrolledDevice`、`Firewall`、`CertAccounts` 三处空态补「怎么才会有」提示行（新增 `device.empty_hint`、`common.no_firewall_rules_hint` 中英文案）。实测三页图标 23.8×23.8、`rgba(0,0,0,.55)`，提示行齐全。
  - AUD-08：`Config.vue` 目录去内联 `width:100%`，改 `:deep(.n-anchor){width:100%;box-sizing:border-box}`、链接 `border-radius: var(--hig-r-6)`，容器 `overflow-x:hidden`、圆角 16→`var(--hig-r-7)`；实测 `.config-toc` scrollWidth=clientWidth=236，横向滚动条消失。
  - AUD-11：新增 `components/feedback/StatusPage.vue`，两套错误页共用 48px 线性图标（`warning` 琥珀 / `error` 红）、标题 17/22 600、说明 13/18、按钮 28 高实心文字（`rgba(0,0,0,.85)` on 透明，对比 ≫4.5:1）；图标源补 `triangle-alert`/`circle-x`/`search-x` 三角色并重生成 `lucide.gen.ts`（28 角色）。实测 404 与 `/unavailable` 同构，按钮 28 高。
  - 门禁新增 5 个用例（页面标题、关于页标题、卡片标题、空态、错误页）共 8 条断言，总数 67。
- 2026-12-05 按建议顺序推进第四轮（AUD-14 → AUD-13，220 实机 1440 亮/暗复测）：
  - AUD-14：`LandscapeSiderBar.vue` 父级按钮删除 `aria-current="page"`（`on` 只留给无子项分组）；`hig.css` 新增 `.rail-group.is-active:has(.rail-child) .rail-parent { background: transparent }`，hover 仍 `--hig-hover`。实测父项 bg 透明、文字 590 + 图标 accent，子项独占 pill；`/config` 的「系统设置」pill 回归通过。
  - AUD-13：`ThemeMenu.vue` 登录背景整块包进 `.panel-section`（12/12/0.5px separator），与「外观」分段；`common.login_bg_mode.off` zh「关闭」→「无」、en「Off」→「None」。实测面板 352 无溢出、两标签 11/500、5 个背景选项无「关闭」。
  - 门禁 67 条断言 0 未达标；本轮改动提交后 `git status --porcelain` 为空。
- 2026-12-05 按建议顺序推进第五轮（AUD-12 文案 → 门禁补回归 → AUD-D01 维持）：
  - AUD-12（文案）：`FlowNode.vue` 的 `status_text` 改走 `topology.link_state.*`（缺键回落 other），`role_tags` 的 dev_type / wifi_type 改走 `topology.dev_type.*` / `topology.wifi_mode.*`（`te()` 判存在再回落原文）；`TopologyDetailPanel.vue` 新增 `wifiModeLabel()`；zh/en 补 dev_type 与 wifi_mode 两组文案。实测 `/topology` 13 枚徽标全中文（不支取代 unsupport），原始枚举反查 0 命中。边模型拆为 AUD-12b 待产品确认。
  - AUD-00：门禁加 `c.styles` 结构断言分支（absentAttr / attr+equals / text 数组 / prop equals/notEquals，支持 click 先开浮层），新增「侧栏选中 1440」与「主题菜单 1440」两用例 7 条断言，总 74 条 0 未达标。
  - AUD-D01 维持 deferred，理由与复查触发不变。
- 2026-12-05 AUD-12b 根因定位（只查证，未改代码）：边集只表达桥从属关系。后端 `controller_id` 取自内核 `IFLA_MASTER`（`netlink/convert.rs:40,144`），前端仅按它建边（`stores/iface_node.ts:436-454`）；220 实测 `ens19.controller_id=4（br-lan）`，`ens18` 与 `landscape-tun` 均为 null，故 1 条边是模型必然结果，不是数据缺失。
- 2026-12-05 AUD-12b 根因修复（第六轮，220 实机 1440 亮/暗 + 390 移动）：
  - 模型：`compute_layout` 增 `include_core`（默认 false 兼容旧调用），新增 `core` 节点与真实上联/下联边；四列列距 152→112（内容 1229）。store 追加 `core` 节点与 `relation-uplink` / `relation-downlink`，桥成员边补 `relation-l2`。
  - 渲染：新增 `topology/RouterCoreNode.vue`（148×104 哑光卡）；`NetFlow.vue` 注册 `#node-router-core`、核心不淡化、上联/下联 1.2px 细实线无动画、左下补图例；`MobileTopology.vue` 补「→ 路由核心」并把残留 `--m3-*` 令牌换成 `--hig-*`。
  - 实测：节点 4→5、边 1→4、孤立点 2→0；fit 后 zoom 0.859，最右卡 1376 < 1440，无裁切。
  - 顺带修复：`ensureContentWithinView()` 解决 `fitView` 在未测量时锁 1.0 导致右列被裁；`ensureSelectionVisible()` 改为从 `document` 取 `.topology-side-panel`（原 `shell.querySelector` 恒空 → 选中卡被面板盖住）。实测选中卡 712–914 < 面板左边界 916。
  - 测试：`pnpm test` 18 通过；`pnpm build`（含 `vue-tsc`）通过；门禁 74 条 0 未达标。
- 2026-12-05 第七轮 mihomo 四页签取证（220 实机 1440 亮/暗，HEAD `0c72c273` 之上）：
  - 新登记 AUD-15 / AUD-16 / AUD-17，均当场修复并复采通过。
  - AUD-15：`AppDrawer.vue` `.cfg-actions` 改 `flex-wrap:wrap; justify-content:flex-end; gap:4px`，`:deep(.n-button)` 改 `padding:0 6px; min-height:24px; font-size:12px; border-radius:var(--hig-r-6)`；实测动作钮 22×11 → 36–48×24，溢出 5→0。
  - AUD-16：`AppDetail.vue` 日志 watch 加 `{ immediate: true }`；实测 `logBox=true`、201 行、`.log-box` 1104×564、纵向 3919 可滚。
  - AUD-17：`AppDetail.vue` 新增 `statusTimer = setInterval(pollStatus, 5000)`（卸载清理、busy 跳过、失败保留旧值）；实测 status 请求 1.8/6.8/11.8s。
  - 复核：设置 1104×760 / 规则 1104×802 / 配置文件 1104×365.4 溢出均为 0；`.cfg-badge` 对比度亮 21:1、暗 15.09:1；门禁 74 条 0 未达标；`pnpm build` 通过，部署 220（index `index-CbgYBkQl.js`）。
  - §5「mihomo 只测信息页」缺口关闭；状态来源表 mihomo 行刷新间隔由「未核实」改为 5s 实测；「停内核后界面如何」仍记未验证（未做实验）。

- 2026-12-05 第八轮 sing-box 第 1–2 步（能力探测 + 去假开关，220 实机 1440）：
  - 能力探测：在 220 用 sing-box 1.14.7 起临时实例开 `experimental.clash_api`（127.0.0.1:19090）逐接口实测：`/version`（meta/premium 均为 true）、`/proxies`（含 GLOBAL/Selector/URLTest 与 history/now/all）、`PUT /proxies/PROXY` 204、`/proxies/PROXY/delay` 返回 `{"delay":3276}`、`/connections`、`/rules`、`/configs`、`/traffic`、`/memory` 均可用；`/providers/proxies` 为 `{}`、`/providers/rules` 为 `[]`。用完 `pkill` + 删临时配置。
  - 三条差异登记（待接 insight 时处理）：连接「规则」列未命中为 `final`（mihomo 为 `Match`）；`/configs` 的 `mixed-port` 为 0，端口须读 profile/接口；`/rules` 的 `proxy` 带 `route(PROXY)` 包装，展示需剥壳。
  - AUD-18：`AppDrawer.vue` `.scene-card/.option-card` 补 `0.5px var(--hig-separator)`，选中卡 `border-color:transparent`；实测亮 `rgba(0,0,0,.1)` / 暗 `rgba(255,255,255,.12)`，卡高 122 不变、溢出 0，mihomo 与 sing-box 同值。
  - 去假开关：新增 `src/apps/capabilities.ts`（mihomo `tun/clashSubscription/insight=true`、`configExt=yaml`；sing-box 三者 false、`json`；tailscale 全 false）；`AppDrawer.vue` 订阅分段与 TUN 行按能力渲染、加载 profile 强制 `sub_mode="nodes"`、payload 强制 `tun_enabled:false`、下载扩展名取 `configExt`、说明文案分流 `proxy_only_note_singbox`；`AppDetail.vue` insight 判据改能力位。实采 `sing-box-settings`：订阅页签 false、TUN 标签 false、说明 true、开关 0、溢出 0；`mihomo-settings` 三项仍 true/1/0（未回退）。

- 2026-12-05 第九轮 sing-box 第 3–4 步（insight 接 clash_api，220 实机跑通）：
  - 后端：`insight.rs` 控制器按 kind 取址（mihomo 9095 / sing-box 9096），密钥按 `config.yaml` 的 `secret:` 或 `config.json` 的 `experimental.clash_api.secret` 读取；`configs.mixed-port=0` 时端口用 `SB_MIXED_PORT`；DNS 段对 sing-box 直接回「不接管」。
  - 编译：`sing-box` 配置新增 `experimental.clash_api`（127.0.0.1:9096，密钥跟 profile）；`mod.rs` 保存时给 sing-box 也生成并继承 `controller_secret`；`impact.rs` 端口补 9096。
  - AUD-19：`route.rule_set` 由对象改数组（每项带 tag），修前保存即被 `sing-box check` 拦下（`cannot unmarshal object into []option.RuleSet`）。
  - AUD-20：远程规则集改本地：保存时 `curl -4` 预下载 `geosite-cn.srs` / `geoip-cn.srs` 到 `rule-sets/`，编译产物为 `type:local`；修前首下走默认出站（代理）直接 FATAL，修后启动 10s 内完成、不再联网。
  - AUD-21：`MihomoInsight.vue` 收 `kind` prop 并用于 `get_insight` / `run_speedtest`；`AppDetail.vue` 传入当前 kind。
  - AUD-22：insight 增加 `collect_egress_nodes` 递归收集叶子、`resolve_egress` 顺 `now` 解析真实出口；实测 `groups=3`、`nodes=1（probe）`、`selected=probe`、`errors=[]`。
  - AUD-23：连接规则 `final` 在前端映射为「最终规则 / Final」。
  - 实测：sing-box `listening:true`、`active:true`、监听 `127.0.0.1:7892`、`mode=Rule`；1440 亮/暗截图无横向溢出、页面无 mihomo 内容；门禁 74 条 0 未达标。测试后已停止服务、删除临时 profile/config/rule-sets 与 unit，恢复 `not-found / inactive`。
- 2026-12-05 第十轮 sing-box 三项体验收口（220 实机 1440 亮/暗，HEAD `9b270644` 之上）：
  - AUD-24（组 chip 叶子化）：`insight.rs` 为每个 `groups[]` 增 `now_leaf = resolve_egress(proxies, now)`，`selected` 直接取叶子；`MihomoInsight.vue` chip 显示 `now_leaf`，`title` 保留 `原组 → 叶子 · N 个节点`，无 `now_leaf` 回落 `now`。实测 `LAND-PROXY.now=LAND-AUTO`、`LAND-MEDIA.now=LAND-PROXY`、`LAND-AI.now=LAND-PROXY`，三者 `now_leaf=probe`；页头「当前走 probe」，chip 显示 `LAND-MEDIA · probe` / `LAND-AI · probe`。
  - AUD-25（规则集手动刷新）：`ensure_singbox_rule_sets(..., force)` 返回 `Vec<(tag, bytes)>`，新增 `POST /api/v1/apps/{kind}/rule-sets/refresh`（仅 sing-box，读 profile → `compile_singbox` → 强制重下）；设置页规则区新增「更新缓存」，仅 sing-box 且已勾选规则集时显示。实测 200 返回 4 项（geosite-cn 60939 / geoip-cn 34259 / geosite-category-ads-all 8192 / geosite-google 7817），4 个 `.srs` mtime 全部前进；toast「已更新 4 份规则集，重启应用后生效」，`title` 说明只更缓存、不改配置、下次内核启动生效。
  - AUD-26（保存失败明细）：规则集下载失败改为「规则集下载失败，配置未保存：下载 {tag} 失败（{url}）：{curl stderr}…」；`AppDrawer.vue` 新增 `apiErrorText()`——axios 拦截器已把后端理由拆成 `response.data` 再 reject，catch 到的就是裸字符串，只读 `e.response.data` 会退化成「启用失败」。`runSave` / `runEnable` / `refreshRuleSets` 统一走该函数。220 临时把 `raw.githubusercontent.com` 指向 `127.0.0.1` 后实测 400，toast 完整显示 URL 与 `curl: (7) Failed to connect … port 443`，恢复 hosts 后复测通过。
  - 验证：`pnpm build`（`vue-tsc` + vite）通过，产物 `index-C8c7aZUh.js` / `index-EFCZKQV-.css`，部署 220 后 `/api/version` index sha 一致；`cargo test -p landscape-webserver apps::insight::tests` 2 通过；release `cargo build --release -p landscape-webserver` 22m46s 完成并部署（二进制 sha256 `ec174846187192a4…`）；门禁 74 条 0 未达标。
  - 收尾：测试后停止 sing-box、删临时 profile/config/rule-sets 与 systemd unit，`/etc/hosts` 与 `/tmp` 备份已还原/清理，服务恢复 `not-found / inactive`。

- 2026-12-05 第十一轮 sing-box 规则集刷新按当前表单 + 缓存年龄（220 实机，HEAD `2930a482` 之上）：
  - AUD-27（刷新按当前表单）：`app_rule_sets_refresh` 改收可选 JSON body，优先生效当前表单的 `MihomoProfile`，无 body 的 curl 调用才回落到落盘 profile。修前只读已保存配置，用户新勾规则集但未保存时点「更新缓存」会静默下载旧集合。实测落盘只有 `ads`（缓存 3 份）时，POST 未保存的 `ads+google` body 返回 4 项（geosite-cn 60939 / geoip-cn 34259 / geosite-category-ads-all 8192 / geosite-google 7817），`geosite-google.srs` 落盘，而 GET profile 的 `rule_sets` 仍只有 `ads`；界面真实点击 Telegram 后刷新，toast「已更新 5 份规则集」，勾选数 2→3。
  - AUD-28（缓存摘要）：GET profile 对 sing-box 增 `rule_sets_cache[]`（tag / exists / bytes / updated_at），规则区显示「缓存 4 份 · 最老 9 分钟前」，`title` 逐项列出大小与年龄；未勾任何规则集时隐藏，避免默认基线 geosite-cn/geoip-cn 被误报成缺缓存。保存/启用后只重取缓存 meta，不覆盖未保存表单。
  - 错误语义：下载失败文案拆为保存「配置未保存」/刷新「缓存未更新」，两者都保留 tag、URL、curl stderr。临时把 `raw.githubusercontent.com` 指到 `127.0.0.1` 实测刷新 400，返回「规则集下载失败，缓存未更新：下载 geosite-cn 失败（…）：curl: (7) …」，恢复 hosts 后复测 200/4 项。
  - 验证：`pnpm build`（`vue-tsc` + vite）通过（`index-DZtHTqt5.js` / `index-Dc2qc6Y6.css`）；release `cargo build --release -p landscape-webserver` 21m17s，二进制 54,313,856 B / sha256 `94989647596721b9…`，部署 220 后 `/api/version` 二进制与 index sha 均一致；门禁 74/74 通过；1440 亮/暗与 390 均 `scrollWidth=innerWidth`（1440 / 390），`rs-cache-line` 1076×16 / 314×16，规则块 `block-line` 390 下 scrollWidth=clientWidth=314。
  - 补记（2026-12-05 21:12）：无 body 回落实测发现 `Option<Json>` 在缺 `Content-Type` 时直接 415，根本走不到 fallback；改为 `Bytes` 手动解析，空/空白 body 才读落盘 profile。release 增量重编 15m36s，最终二进制 54,313,920 B / sha256 `2c0a8528aa860c60…`，部署 220；无 body 与带 body 均进入下载链路（本次 GitHub 直连 curl 28 超时，返回 400「缓存未更新」，不是 415 或解析失败）。
