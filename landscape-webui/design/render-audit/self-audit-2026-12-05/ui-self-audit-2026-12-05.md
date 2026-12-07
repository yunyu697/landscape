# Landscape 界面自查报告（HIG 单皮肤）

- 标准依据：DPP 1.9.1（`da463df`，`tools/parity/kits.py check` 报「已是最新」，2026-12-05）
- 范围：`landscape-webui`，分支 `feat/m3-redesign`，HEAD `40d7eb93`（上一提交 `372ed7af`）
- 运行环境：10.0.0.220 实机（HTTPS 6443，经本机 16443 隧道 + 无头 Chrome 1440×900 / 1100×900，DPR 1，窄带另取 DPR 2）
- 核对方式：完整核对（36 条声明路由 + 登录页），**本轮只查不修**
- 对照物：`design-baseline/hig-{light,dark}-{1440,1100}.html`（唯一已批设计基准）与 HIG 合同值（控件 16/20/24/28/36、圆角 4/5/6/7/9、表头 30/11、行 32/13、tag 16/10）

## 1. 概览

| 项                  | 值                                                                                                       |
| ------------------- | -------------------------------------------------------------------------------------------------------- |
| 声明路由 / 实际可达 | 36 / 35（`/self-monitor/memory` 因 `capability: mem_track` 未开启被守卫送到 `/unavailable`，属门禁生效） |
| 采集页面            | 37 个面（36 路由 + 登录页 × 亮/暗）                                                                      |
| 台账未关闭          | open 0，deferred 1（AUD-D01），其余 16 条 fixed                                                          |
| 本轮新发现          | 15 条（P1 5 / P2 8 / P3 2）+ 1 条按合同延后项                                                            |
| 本轮已修            | 0（按技能默认「先不修代码」）                                                                            |

PACES 覆盖率（分母为设计矩阵，非全部可能组合）：

| 维度     | 覆盖                 | 说明                                                                                          |
| -------- | -------------------- | --------------------------------------------------------------------------------------------- |
| 关键路径 | 4/6                  | 已过：登录、首屏、应用详情（信息面）、主题浅→深切换并持久化；未过：新建规则提交、危险操作确认 |
| 状态     | 5/8                  | 已过：空态、暗色、折叠、错误页、选中态；未过：loading/失败重试、hover、弹层关闭               |
| 环境     | 4/8                  | 1440 亮全站；1440 暗 4 页；1100 亮 1 页；DPR2 窄带 2 处。未过：1100 暗、2x 全页、其它 DPI     |
| 判据     | 7 类                 | 溢出/文本裁切/卡片一致性/形状值域/命中区/对比度/居中；未做像素扫线与常驻高度预算              |
| 证据     | 37 页 JSON + 15 张图 | 数值在 `pages.json` 与本报告，截图同目录                                                      |

**判据体检（本轮最重要的结论）**：现有门禁 `node e2e/design-audit.mjs` 在 220 上仍然 **36/36、0 项未达标**，但同一时刻量到输入框 12px 圆角、表格行 37px——因为 `design/audit-targets.json` 只映射了 rail / rail-item / rail-icon / rail-label / topbar / panel 六项，**没有任何一条判据覆盖 input、select、button、table、chip**。这不是产品「没问题」，是尺子没量到（技能「判据健康度」第一条）。反证：本轮同一套量法把 `/metrics/dns` 的 8px 卡、`/config` 的 12px 输入、`/domains/certs` 的 37px 行都抓了出来，说明量法本身有效，缺的是门禁覆盖面。

## 2. 与参照物的差异清单

对比对象：`hig-light-1440` / `hig-dark-1440` / `hig-light-1100` 三份设计基准，逐区块并排 + 数值比对。

| 区块                   | 设计基准                          | 应用实测                                         | 结论                              |
| ---------------------- | --------------------------------- | ------------------------------------------------ | --------------------------------- |
| 侧栏 rail（展开）      | 256 / item 239×32 / r6 / 13px     | 256 / 239×32 / r6 / 13px                         | 无差异                            |
| 侧栏 rail（折叠 1100） | 76 / 图标 16 居中                 | 76 / 图标 16 居中                                | 无差异（`mihomo-1100-light.png`） |
| 顶栏                   | 52 / 动作 28×28 / 图标 16         | 52 / 28×28 / 16                                  | 无差异（`crop-topbar-2x.png`）    |
| 页面级页签             | 24 高 / r5 / gap 2                | 24 / r5 / gap 2                                  | 无差异                            |
| 内容卡                 | r7 / 内距 16 / 7px 投影           | 7px（首页、mihomo、flow、docker、about、config） | 无差异                            |
| 指标卡                 | r7                                | **r8、pad 16 18（/metrics/dns 11 张）**          | 差异（AUD-06）                    |
| 按钮                   | r5（small）/ r6（regular）        | 5/6，实测生效                                    | 无差异                            |
| 输入框 / 下拉          | r6（regular）/ r5（small）        | **r12（全部）**                                  | 差异（AUD-01）                    |
| 表格                   | 表头 30 / 11；行 32 / 13          | 表头 30 / 11 一致；**行 37 / 13**                | 差异（AUD-05）                    |
| 分段控件               | 24 高 / r5 / subtle 底            | 24 / r5 / subtle，选中 card 底                   | 无差异                            |
| 空态                   | why + how（参照 `/dns/redirect`） | 3 页只有「暂无…」                                | 差异（AUD-07）                    |

登录页在 HIG 基准里没有对应面，不做「像不像」比对，按 PACES 单列（AUD-04）。

## 3. 功能—入口—展示 对账表

| 功能            | 路由                     | 入口                       | 展示要点（实测）                              | 结论                     |
| --------------- | ------------------------ | -------------------------- | --------------------------------------------- | ------------------------ |
| 系统概览        | `/`                      | 侧栏首项                   | h1 24/600，5 卡 r7，2 个页面级页签            | 一致                     |
| 网络拓扑        | `/topology`              | 顶栏页签                   | 4 节点 / 1 条边，工具栏 4 个 16×16 图标       | 展示不符（AUD-12）       |
| 分流策略        | `/flow`                  | 侧栏                       | 1 卡，操作按钮 40×20                          | 一致（20 高记 deferred） |
| 设备管理        | `/mac-binding`           | 侧栏                       | 空态「暂无设备绑定信息」                      | 展示偏差（AUD-07）       |
| IP 分配         | `/network/lan-devices`   | 网络状态                   | 表格 + 添加 16×16                             | 偏差（AUD-09）           |
| 路由表          | `/network/routes`        | 网络状态                   | 空态含原因与触发条件                          | 一致                     |
| 上游 PD         | `/network/ipv6-pd`       | 网络状态                   | 空态含运营商前提                              | 一致                     |
| 防火墙          | `/firewall-nat/firewall` | 防火墙与 NAT               | 创建 + 说明 + 空态图标 34px #c2c2c2           | 偏差（AUD-07）           |
| IPv4 NAT        | `/firewall-nat/nat/v4`   | 防火墙与 NAT               | 3 卡，编辑/删除 40×20                         | 一致                     |
| IPv6 NAT        | `/firewall-nat/nat/v6`   | 防火墙与 NAT               | 1 卡 + 表格                                   | 一致                     |
| 上游 DNS        | `/dns/upstream`          | DNS                        | 1 卡 + 表格                                   | 一致                     |
| 重定向/广告拦截 | `/dns/redirect`          | DNS                        | 空态「还没有…点左上角创建…」                  | 一致（正面样例）         |
| GeoSite         | `/geo/domain`            | Geo 数据库                 | h1 为「GeoSite 条目 0」（标题混入计数）       | 展示偏差                 |
| GeoIP           | `/geo/ip`                | Geo 数据库                 | 同上                                          | 展示偏差                 |
| DNS 服务商      | `/domains/dns-providers` | 域名与证书                 | 空态含 why/how                                | 一致                     |
| DDNS            | `/domains/ddns`          | 域名与证书                 | 空态含 why/how                                | 一致                     |
| ACME 账户       | `/domains/cert-accounts` | 域名与证书                 | 空态「暂无 ACME 账户」                        | 偏差（AUD-07）           |
| 证书管理        | `/domains/certs`         | 域名与证书                 | 表头 30/11，行 37，操作 40×20                 | 偏差（AUD-05）           |
| 服务网关        | `/gateway`               | 侧栏（capability gateway） | 空态含 why/how，设置 20×20                    | 一致                     |
| Docker          | `/docker`                | 侧栏                       | 1 卡，镜像/关闭监听 40×20                     | 一致                     |
| 应用管理        | `/apps/manage`           | 应用                       | 3 卡，停用/详情 40×20                         | 一致                     |
| mihomo          | `/apps/mihomo`           | 应用                       | 5 个分段页签；状态与版本各出现两次            | 偏差（AUD-03）           |
| sing-box        | `/apps/sing-box`         | 应用                       | 「这个应用没有信息面。」                      | 偏差（空态措辞）         |
| tailscale       | `/apps/tailscale`        | 应用                       | 同上                                          | 偏差（空态措辞）         |
| DNS 指标        | `/metrics/dns`           | 监控分析                   | 11 张卡 r8 / pad 16 18                        | 偏差（AUD-06）           |
| 活跃连接        | `/metrics/conn/live`     | 监控分析                   | 两层导航；总上行/总下行两处；行 44            | 偏差（AUD-02）           |
| 连接历史        | `/metrics/conn/history`  | 监控分析                   | 同上，6 卡                                    | 偏差（AUD-02）           |
| 网卡指标        | `/metrics/conn/iface`    | 监控分析                   | 2 卡 + 16 高 chips                            | 一致                     |
| 源 IP           | `/metrics/conn/src`      | 监控分析                   | 搜索图标 18×18                                | 偏差（AUD-09）           |
| 目的 IP         | `/metrics/conn/dst`      | 监控分析                   | 搜索 18×18 / GeoIP 19.5×19.5                  | 偏差（AUD-09）           |
| 系统设置        | `/config`                | 侧栏                       | 10 卡；目录横向滚动条；33 个输入 r12          | 偏差（AUD-01/08）        |
| 关于            | `/about`                 | 侧栏                       | 7 卡；h1 24/700（其它页 600）                 | 偏差（AUD-10）           |
| 内存监控        | `/self-monitor/memory`   | 无导航入口                 | `mem_track` 未开启，直访跳 `/unavailable`     | 门禁生效（非缺陷）       |
| 页面不可用      | `/unavailable`           | 路由守卫                   | 琥珀圆 + 24px 标题 + 返回 24 高               | 偏差（AUD-11）           |
| 404             | 任意未匹配               | 兜底                       | 72px emoji + 24px 标题 + 返回首页             | 偏差（AUD-11）           |
| 登录            | `/login`                 | 未登录                     | 卡 400×228 r18；输入 376×24 r12；主按钮 24 高 | 偏差（AUD-04）           |

## 4. 问题清单

### AUD-00（判据缺口，P1，fixed）

- **现象**：门禁 36/36 全绿，同时存在 AUD-01/05/06。
- **证据**：`node e2e/design-audit.mjs` 输出「0 项未达标 / [ok] 全部通过」；`design/audit-targets.json` 仅 6 个 map。
- **根因**：判据只覆盖骨架与卡片圆角，未覆盖控件、表单、表格、chip。
- **修复方向**：把 `.n-input`、`.n-base-selection`、`.n-button`、`.n-data-table-td/-th`、`.app-head__chip`、`.tabs__item` 进 `audit-targets.json`，并给每条断言加"反证注入"自测（改坏一个值必须红）。

### AUD-01（P1，fixed）输入/下拉圆角 12px，覆盖 HIG 令牌 6px

- **PACES**：`(P=表单填写, A=形状属于控件值域, C=HIG 亮/暗 × 1440, E=常态, S=输入框/下拉)`
- **证据**：`/config` `.n-input` 计算 `border-radius:12px`、`--n-border-radius:6px`（主题值已写对却被压掉）；`/config` 33 个 `.n-input`、5 个 `.n-base-selection` 全 12px；`/metrics/conn/*` 各 4+4；mihomo 1；登录 2。
- **根因（到行）**：`src/styles/base.css:356-366` 仍是 M3 遗留规则 `.n-input / .n-base-selection { border-radius:12px !important }`；`:369-383` 的 `.n-tabs` 也是 12px。HIG 主题 `src/theme/hig.ts:233-239` 写的是 6px，被 `!important` 覆盖。
- **修复方向**：删掉 12px 系列，改 `var(--hig-radius-control, 6px)`（small 5px）；`:has(:focus-visible)` 与 suffix 圆角同步。

### AUD-02（P1，fixed）连接页两层导航 + 同一事实两处表达

- **PACES**：`(P=看实时连接, A=导航单行/事实唯一, C=1440 亮, E=有数据, S=页面/表格)`
- **证据**：`conn-1440.png`：第一行「实时/历史」，第二行「连接/网卡/源 IP/目的 IP」，两层都常驻；顶部汇总「总上行: 45.92 Kbps / 总下行: 64.30 Kbps」与 KPI 卡「总上行 45.92 Kbps / 总下行 64.30 Kbps」重复；KPI 卡宽高不齐（前三张窄、后两张宽）。
- **根因**：页面装配把两组导航平铺（`实时/历史` 为 mode，`连接/网卡/…` 为 view）；汇总条与 KPI 卡各自渲染同一字段。
- **修复方向**：合并为一层（mode 做成页面级分段，view 做二级下拉/分段右侧），汇总条删一组；KPI 统一同宽同高。
- **修复方向优先级**：先删重复（汇总条），再并导航。

### AUD-03（P1，fixed）mihomo 状态与版本重复

- **PACES**：`(P=判断应用是否在跑, A=同一事实唯一 P0 表达, C=1440 亮/暗, E=运行中, S=标题区/状态行)`
- **证据**：`mihomo-1440-light.png`：标题旁「运行中」chip + 下方状态行「● 运行中」；版本「v1.19.34」同样出现两次（标题旁 + 状态行）。
- **根因**：标题区与状态条各取一次同一字段。
- **修复方向**：标题区只留名称 + 操作；或状态行只留「更新于 + 刷新」，删重复状态/版本。

### AUD-04（P1，fixed）登录页未纳入 HIG

- **PACES**：`(P=登录, A=控件形状/命中区/品牌区对齐, C=1440 亮/暗, E=空表单, S=登录卡)`
- **证据**：卡 400×228、`r18`（内容卡为 7）；输入 wrapper 376×24、`r12`；主按钮 376×24、`r6`，全宽实心蓝；左上「Landscape」为 14px 文本，位置 `x=10, y=1`，无内距（`login-light.png` / `login-dark.png`）。
- **根因**：登录页仍走 `lg-card` + Naive 默认控件，没有接入 HIG 令牌；12px 同时被 AUD-01 的 base.css 规则命中。
- **修复方向**：登录卡 r12（面板类可高于卡片，但需登记偏离）；输入 28 高 r6；主按钮 28 高 r6、不做全宽（或全宽但高度 28）；品牌区给 16 内距或改为 rail 同款 logo。

### AUD-05（P2，fixed）表格行 37px，合同 32px

- **PACES**：`(P=扫表, A=行高/密度属于合同, C=1440 亮, E=1 行与多行, S=表格)`
- **证据**：`/domains/certs`、`/domains/ddns` 表头 30/11 正确，`td` 37、`tr` 37；操作列按钮 20 高把行撑开（td 内容仅 16px 文本，操作单元 20 + 上下留白）。
- **根因**：`hig.ts:246-256` 已写 `tdHeight:32px / tdFontSize:13px`，但行高由单元内容（按钮 20 + 行内 padding）撑到 37，覆盖值没约束住内容。
- **修复方向**：行内操作按钮保持 20，去掉单元上下额外 padding，或给 `td > .n-ellipsis` 固定 32 行盒；验收加"行高 = 32±1"。

### AUD-06（P2，fixed）`/metrics/dns` 指标卡 r8 / pad 16 18

- **PACES**：`(P=看 DNS 指标, A=同层卡片四项一致, C=1440 亮, E=有数据, S=卡片)`
- **证据**：`/metrics/dns` 11 张卡 `r8 padding 16px 18px`；全站其它页 7 张/6 张卡为 `r7`；根因行 `DNSMetric.vue:720`、`DNSMetricPage.vue:218`、`AppDetail.vue:896` 局部写 `border-radius:8px`。
- **修复方向**：改 `var(--hig-radius-card)`（7px）与统一内距；把 8px 从局部样式删掉，避免第三套值。

### AUD-07（P2，fixed）空态图标过淡 + 3 处空态只有「暂无…」

- **PACES**：`(P=首次进入空模块, A=空态含 why/how 且图标可辨, C=1440 亮, E=0 条, S=空态)`
- **证据**：`.n-empty__icon` 34×34、`#c2c2c2`（对白底 1.75:1），为 Naive 默认图片占位图形，与 Lucide 体系不一致；`/mac-binding`「暂无设备绑定信息」、`/firewall-nat/firewall`「暂无黑名单规则」、`/domains/cert-accounts`「暂无 ACME 账户」均只有一句。
- **正面参照**：`/dns/redirect`、`/domains/ddns`、`/network/ipv6-pd` 已写清「为什么没有 + 怎么才会有」。
- **修复方向**：空态统一用 `AppIcon` + 现有三条文案模板；图标至少 `--hig-text2`（≥4.5:1）。

### AUD-08（P2，fixed）设置页目录横向溢出

- **PACES**：`(P=跳转设置分区, A=无横向滚动条, C=1440 亮, E=目录长列表, S=右侧 TOC)`
- **证据**：`.config-toc` `scrollWidth 240 / clientWidth 236`，`overflow-x:auto`，截图底部常显横向滚动条与两端箭头（`config2.png`）。
- **根因**：`n-anchor` 224 宽 + rail/padding 累计超出容器 4px。
- **修复方向**：容器 `overflow-x:hidden` 并给内层 `padding-right` 或 `scrollbar-width:none`；补一条「TOC scrollWidth ≤ clientWidth」判据。

### AUD-09（P2，fixed）16–19.5px 图标按钮低于 24 命中区

- **PACES**：`(P=行内操作/刷新/拓扑工具, A=命中区 ≥24, C=1440 亮, E=列表有数据, S=表格行/工具栏)`
- **证据**：`/metrics/conn/src` 搜索 18×18 ×2；`/dest` 18×18 + 19.5×19.5；`/metrics/conn/history` 刷新 16×16；`/network/lan-devices` 添加 16×16；`/topology` 工具栏 4 个 16×16；`/config` 开关 24×18。
- **说明**：40×20 的文字按钮（编辑/删除/详情）命中 HIG small=20 合同，**不按本条报**，见 deferred。
- **修复方向**：图标按钮外框保持 28×28（顶栏已是 28），图标仍 16；表格行操作可用 28 高透明按钮。

### AUD-10（P2，fixed）页面标题位置与字重不统一

- **PACES**：`(P=定位当前页, A=标题层级一致, C=1440 亮, E=各页, S=顶栏/内容首行)`
- **证据**：`/config`「系统设置」只在顶栏（内容区无 h1）；`/apps/mihomo`、`/apps/manage`、`/about`、`/geo/*` 在内容区有 h1 24px；`/flow`、`/firewall`、`/domains/*` 内容区无 h1。`/about` h1 `font-weight:700`，其余 600。
- **修复方向**：定一条：内容页统一「顶栏 breadcrumb + 内容 h1 24/600」；单页模块可省 h1 但需在规范里写明；`/about` 改 600。

### AUD-11（P2，fixed）两套错误页视觉 + 返回按钮对比度不足

- **PACES**：`(P=遇到不可用/404, A=同一体系且 AA, C=1440 亮, E=错误态, S=整页空态)`
- **证据**：`/unavailable` 用琥珀圆 72px；404 用 72px emoji 🤔；返回按钮 24 高、accent 文字 `#007aff` on 16% accent 底，对比 **3.88:1**（13px，AA 需 4.5）。
- **修复方向**：统一为 `AppIcon` 线性图标 + 同一色（warn/err）；按钮改 28 高、实心 accent 或 `text` on subtle；对比度入判据。

### AUD-12（P2，fixed）拓扑徽标英文/拼写混排 + 节点缺失连线

- **PACES**：`(P=看网络拓扑, A=关系完整/文案本地化, C=1440 亮/暗 + 390 移动, E=当前 4 节点, S=图画布/节点徽标/移动列表)`
- **证据（修前）**：`.vue-flow__node` = 4（ens18 / br-lan / ens19 / landscape-tun），`.vue-flow__edge` = 1（`4-3`，br-lan→ens19）；ens18 与 landscape-tun 无任何连线。徽标文本 `up / unknown / unsupport`（`unsupport` 拼写错误，且与中文界面混排）。
- **修复（文案）**：`FlowNode.vue` 的 `status_text` 改走 `topology.link_state.*`（缺键回落 `other`）；`role_tags` 的 `dev_type` / `wifi_type` 改走 `topology.dev_type.*` / `topology.wifi_mode.*`，`te()` 判存在再回落原文；`TopologyDetailPanel.vue` 加 `wifiModeLabel()` 同映射。i18n 中英文补 `dev_type`（以太网/PPPoE/隧道/IPv6 隧道/回环/不支持）与 `wifi_mode`（接入点/客户端/监听/直连/未指定）。说明：`unsupport` 并非手写拼错，它来自 `DeviceType::UnSupport` 的 `#[serde(rename_all="lowercase")]` 序列化值，界面层做映射才是正解。
- **修复（边模型 AUD-12b）**：新增显式「路由核心」枢纽节点，见 6.4 / 6.5。WAN 根口 → 核心为上联，核心 → 其余根口（bridge / tun / 独立 LAN 口）为下联，桥成员仍是 L2 虚线；图上不再有语义不明的孤立点，也没有编造「WAN 直连某个桥」的假关系。
- **残留**：无。移动端（<960）列表同步显示「→ 路由核心 / ↔ br-lan」，视觉与文案本轮一并收口。

### AUD-13（P3，fixed）主题菜单混装外观与登录背景参数

- **证据（修前）**：`theme-menu.png` 352×402，含「外观」分段 + 「登录背景」5 个选项（网络/星座/柔光/网格/关闭）+ 4 个滑块；「关闭」与关闭浮层语义冲突。
- **修复**：背景整块收进 `.panel-section`（`margin-top:12px / padding-top:12px / border-top:.5px solid var(--hig-separator)`），与「外观」用分隔线断开；`login_bg_mode.off` 中文「关闭」→「无」、英文「Off」→「None」，`login_bg_hint.off` 文案不动。
- **实测（220 实机，1440 亮/暗）**：面板 352×426.9（内容 320 + 两侧 16）；标签两枚「外观 / 登录背景」11/500 `rgba(0,0,0,.55)`（暗 `rgba(255,255,255,.55)`）；分隔线亮 `1px rgba(0,0,0,.1)`、暗 `1px rgba(255,255,255,.12)`（声明 0.5px，DPR1 渲染取整 1px）；分段按钮 24/r5、背景按钮 24/r6、滑块行均 24 高；5 个背景选项文字为「网络/星座/柔光/网格/无」，无「关闭」；面板 `scrollWidth = clientWidth = 352`，滑块数值列距右内边 16px，无溢出。

### AUD-14（P3，fixed）侧栏父子同时高亮，层级被拉平

- **证据（修前）**：`firewall-1440-light.png`：父「防火墙与 NAT」与子「防火墙」同为浅蓝 pill。
- **修复**：父级按钮删掉 `aria-current="page"`（`on` 只留给无子项分组）；`hig.css` 追加 `.rail-group.is-active:has(.rail-child) .rail-parent { background: transparent }`，hover 仍为 `--hig-hover`。
- **实测（220 实机，1440 亮/暗）**：亮色父项 bg `rgba(0,0,0,0)`、文字 `rgba(0,0,0,.85)`/590、图标 `rgb(0,122,255)`、框 240×32 r6；子项「防火墙」bg `rgba(0,122,255,.12)`、文字 `rgb(0,122,255)`/600、28 高 r5、左内距 24。暗色父项 bg `rgba(0,0,0,0)`、文字 `rgba(255,255,255,.9)`、图标 `rgb(10,132,255)`；子项 bg `rgba(10,132,255,.24)`。无子项分组（`/config` 的「系统设置」）仍保留 pill：bg `rgba(0,122,255,.12)`、文字 accent。

### 已排除的误报（不入台账）

- 登录暗色输入框「发棕」：像素采样为 `rgb(38,38,41)` 中性色，周围蓝色背景造成的对比错觉，不是缺陷（技能「量法本身会骗人」）。
- 表格表头 30/11 与设计一致，不报。
- 空列表里的「—」是占位图形，不按正文对比度报。

## 5. 本轮未覆盖

**Not-tested**

- 新建/编辑/删除表单的提交、校验、失败重试（防火墙、DDNS、证书、NAT 均未真正写入）。
- 弹窗/抽屉的打开→关闭、遮罩层、焦点陷阱（只测了主题菜单打开）。
- mihomo「信息」页签的分流面板逐项交互（测速、域名检查的点击流程）；设置/规则/配置文件/日志四页签已在第七轮补齐（见 §6.6）。
- 1100 暗色、2x 全页、125%/150% DPI；滚动到中/底的粘性表头与浮层遮挡。
- 像素扫线（1px 缝）与常驻高度预算（DPP §7.4 SP1–SP7 只做了重复表达的手工判断，未逐条算）。
- 键盘完整 Tab 序列（只测前 5 个焦点：skip link ×2 + 侧栏 3 项，焦点环 2px accent 正常）。

**Blocked**

- `/self-monitor/memory`：`capability: mem_track` 未开启，页面被守卫重定向，无法评展示。
- 生产数据下的极端态（超长节点名、1000+ 连接行）未构造。

**状态来源（逐字段）**

| 状态                        | 生产者                            | 刷新                                                                     | 失败表现                           | 停生产者实验               |
| --------------------------- | --------------------------------- | ------------------------------------------------------------------------ | ---------------------------------- | -------------------------- |
| mihomo「运行中 / v1.19.34」 | 后端 `/api/v1/apps/<kind>/status` | 5s 轮询（`AppDetail.vue` `statusTimer`）；实测请求落在 1.8 / 6.8 / 11.8s | 瞬时失败保留上次读数，不误判为已停 | **未验证**（未真的停内核） |
| 顶栏「自动刷新」            | 前端定时器                        | 未核实                                                                   | 未验证                             | **未验证**                 |
| 连接数 / 速率               | 后端实时接口                      | 秒级（页面有刷新采样）                                                   | 未验证                             | **未验证**                 |

状态类结论本轮只能给「同屏一致」层面的判断（AUD-03 是重复表达，不是互相否定）；mihomo 状态头的刷新间隔已实测为 5s 轮询（AUD-17），但「生产者停止后界面如何」仍未做实验，按技能要求记未验证，不记通过。

## 6. 修复进度（2026-12-05 第二轮）

按上一版建议顺序推进第①～③步，均在 220 实机（1440 亮/暗）复测，代码未提交。

| 步                | 项                       | 实测结果                                                                                                                                               |
| ----------------- | ------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------ |
| ① 控件形状 + 门禁 | AUD-01 / AUD-05 / AUD-00 | `/config` 输入 24/r6、下拉 28/r7；`/domains/certs` 行 33（合同 32、容差 ±2）；门禁 47 断言 0 未达标，反证注入 12px 报红                                |
| ② 连接页与 mihomo | AUD-02 / AUD-03          | 导航单行 24 高、链接 18；5 张 KPI 224×78 等距；总上行/下行与 mihomo 状态/版本各 1 处                                                                   |
| ③ 登录页 HIG 化   | AUD-04                   | 卡 400×220 / r7 / 哑光无 blur；标题 17/22 600；品牌 13/16 600 内缩 16；标签 13、输入 366×24 r6；按钮 88×24 r6 右对齐；页脚 32/11；暗底 `rgb(38,38,41)` |

第三轮：AUD-10（标题两级制）、AUD-07（空态图标 + 三处提示文案）、AUD-08（目录横向溢出）、AUD-11（错误页合并）已修，门禁扩到 67 条断言 0 未达标。

第四轮：AUD-14（父级去 pill）、AUD-13（主题菜单分区 + 关闭→无）已修；剩余 AUD-12 与 AUD-D01，状态见台账。

第五轮：AUD-12 文案部分（徽标本地化）已修，边模型拆为 AUD-12b 待产品确认；门禁补 2 个用例 7 条断言（74 条 0 未达标）。

### 6.1 第三轮实测（220 实机，1440 亮/暗）

- **AUD-10 口径修订**：原提「标题只在顶栏」经 36 路由实测不成立（顶栏 52 高内只有 13px 面包屑，页面身份标题实际落在内容区），改为「内容区页面标题 17/22 600 出现一次 + 卡片标题 15/20 600」。`/apps`、`/apps/mihomo` 24/600→17/22/600；`/about` h1 30/700→17/22/600、h2 20/700→15/20/600；`/geo/domain` 14→15/20；全站 `.n-card-header__main` 由 Naive 默认 18/500 压到 15/20 600（亮 `rgba(0,0,0,.85)`、暗 `rgba(255,255,255,.9)`）。
- **AUD-07**：空态图标 34px `#c2c2c2`（1.75:1）→ 24px `--hig-text2`（黑 55%，4.7:1）；`/mac-binding`、`/firewall-nat/firewall`、`/domains/cert-accounts` 各补一条操作提示（13/18）。
- **AUD-08**：`.config-toc` scrollWidth 240→236 = clientWidth 236，横向滚动条消失；目录容器圆角 16→7，链接圆角 10→6。
- **AUD-11**：新增 `StatusPage.vue`，404（`search-x` 琥珀）与 `/unavailable`（`circle-x` 红）同构：图标 48、标题 17/22 600、说明 13/18、按钮 28 高 `rgba(0,0,0,.85)` 文字；原 3.88:1 的 accent-on-16% 按钮已移除。

### 6.2 第四轮实测（220 实机，1440 亮/暗）

按建议顺序推进 AUD-14 → AUD-13；AUD-12 仍等产品确认边模型，未动代码。

- **AUD-14**：`/firewall-nat/firewall` 父项「防火墙与 NAT」去掉 `aria-current="page"` 与 pill，剩图标 accent + 文字 590；子项「防火墙」独占 pill（亮 `rgba(0,122,255,.12)` / 暗 `rgba(10,132,255,.24)`，28 高 r5）。无子项分组回归通过（`/config` 的「系统设置」仍 pill）。
- **AUD-13**：主题菜单出现可见分隔线，背景参数整体归入「登录背景」段；「关闭」改「无」，英文 `None`；面板无横向溢出（352/352）。
- **门禁**：67 条断言 0 未达标（`audit.md` 中 `^\| ` 行 69 − 2 行表头）。

### 6.3 第五轮实测（220 实机，1440 亮）

按建议顺序推进 ①AUD-12 文案 ②门禁补回归 ③AUD-D01 维持 deferred。

- **AUD-12 文案**：`/topology` 13 枚节点徽标全部中文 ——「已连接 / 状态未知 / 不支持 / 以太网 / 网桥 / 未分区 / WAN / LAN」；脚本按原始枚举白名单（`up/down/unknown/dormant/testing/notpresent/unsupport/ethernet/ppp/tunnel/loopback/Ap/Station/Unspecified/Monitor/P2p`）反查，命中 0 条。无线模式（Ap/Station）本机无无线节点，映射未在实机出现，只保证键存在与 `te()` 回落逻辑。
- **门禁新增**：`侧栏选中 1440`（父项无 `aria-current`、子项 `aria-current=page`、父项 bg 透明、子项 bg 非透明）与 `主题菜单 1440`（`.panel-section` 上边线 `solid` 且宽 ≠0、最后一个背景项文案属「无/None」）共 7 条；脚本为此新增 `c.styles` 分支，支持 `absentAttr` / `attr+equals` / `text`（数组或单值）/ `prop+equals` / `prop+notEquals`，并支持 `c.click` 先开浮层再断言。
- **门禁结果**：74 条断言 0 未达标（`audit.md` 中 `^\| ` 行 76 − 2 行表头）；两条新用例实测值：父项 bg `rgba(0,0,0,0)`、子项 bg `rgba(0,122,255,.12)`、分隔线 `1px solid rgba(0,0,0,.1)`、背景项末位「无」。
- **AUD-D01**：维持 `deferred`，理由与复查触发不变（40×20 为 HIG small 控件合同值，桌面指针场景可接受）。

### 6.4 AUD-12b 边模型取证与根因（2026-12-05，`ea3d5a8c`）

结论：**1 条边不是数据缺失，是图的语义就这么定义的** —— 边只表达「桥成员」一种关系。

- 后端 `LandscapeInterface.controller_id` 直接取自内核 netlink `LinkAttribute::Controller`（即 `IFLA_MASTER`）：`landscape/src/netlink/convert.rs:40`（写入）、`:144`（落结构体）。
- 前端 `iface_node.ts` 只用 `controller_id` 建边，且要求 controller 本身也在这批节点里；没有 controller 的口一律无边。
- 220 实测 `GET /api/v1/interfaces/all_old`：`br-lan` index=4，`ens19` controller_id=4（唯一一条边），`ens18` / `landscape-tun` 为 null；`landscape-tun` 的 dev_type 是 `unsupport`、dev_status `unknown`（TUN 口在 netlink link_type 里没有对应枚举）。
- 因此「WAN 口连到桥」「tun 连到应用」这两类关系在当前模型里**没有数据来源**：前者是 IP 转发/routing 关系，后者是 flow/app 关系，都不落 `IFLA_MASTER`。

方案比选（否决「只补说明 / 只补虚线」的折中做法）：

1. 只补说明 —— 用图例解释「缺边」，画面不变。**否决**：语义缺口还在，用户仍要自己脑补 WAN 与 tun 的位置。
2. 补 WAN→br-lan 转发虚线 —— 前端可算，但把「三层转发」画成与「二层从属」并列的边，关系类型混在一条线上。**否决**：需要额外的语义标签才能区分，等于用视觉约定补模型。
3. 后端补 tun↔flow/app 字段 —— 属接口契约变更，成本最高，且只解决 tun 一半。**本轮不做**。
4. **采纳：显式「路由核心」节点** —— 把「所有口的汇聚点」建成图上一等公民，WAN 根口是它的上联、其余根口是它的下联；桥成员边保持原义（L2 虚线）。关系来源仍是已有的 `zone_type` + `controller_id`，不新增字段、不伪造「WAN 直连某桥」。

### 6.5 第六轮实测：路由核心落地（220 实机，1440 亮/暗 + 390 移动）

**模型层**：`compute_layout(devs, heights, include_core)` 新增第 3 参（默认 `false` 保持既有 6 个用例与其它调用兼容）。`include_core` 时 dagre 加 `core` 节点，用真实边 `WAN 根 → core`（上联）与 `core → 其余根口`（下联）驱动分列，替代原来「隐形 WAN→core 根」的排序 hack；列间距从 152 收到 112（四列 275 + 112 + 148 + 112 + 235 + 112 + 235 ≈ 1229）。store 的 watch 以 `include_core=true` 调用，并追加 `core` 节点与 `relation-uplink` / `relation-downlink` 边；桥成员边补 `relation-l2` 与 `data.relation`。

**渲染层**：新增 `topology/RouterCoreNode.vue`（148×104，`--hig-card` 哑光底、0.5px separator、28×28 图标块、标题 13/16 600、副行 10/13 `--hig-text3`、`tabular-nums`）。`NetFlow.vue` 注册 `#node-router-core`；核心节点不参与淡化，边淡化按对端判断；上联/下联改 1.2px 细实线无动画、`stroke-opacity .5`，桥成员保留虚线动画；左下补图例「桥成员 / 上联出口 / 下联接入口」。

**实测（本机 220，`all_old` 4 口 + 核心）**：

| 断言                 | 修前                                    | 修后                                                             |
| -------------------- | --------------------------------------- | ---------------------------------------------------------------- |
| `.vue-flow__node` 数 | 4                                       | **5**（ens18 / br-lan / ens19 / landscape-tun / core）           |
| `.vue-flow__edge` 数 | 1                                       | **4**（`core-2` 上联、`core-4`、`core-36` 下联、`4-3` L2）       |
| 孤立节点（度 0）     | 2（ens18、landscape-tun）               | **0**                                                            |
| 1440 画布宽 / 内容宽 | 1104 / 1049 且 zoom 被锁 1.0 → 右列裁切 | 1104 / 1229，fit 后 **zoom 0.859**，最右卡片右边界 1376 < 1440   |
| 核心节点盒           | —                                       | 148×104 → 屏幕 127×89 @0.859                                     |
| 图例                 | 无                                      | 238×27，「桥成员 / 上联出口 / 下联接入口」，与 minimap 间距 14px |

**顺带修掉的两个真缺陷**（都是本轮实测暴露，不是新功能）：

- **fit 不收敛导致右列被裁**：`fitView` 在节点尚未测量时保持 `zoom=1`，四列内容（1229）超出画布（1104），ens19 被切掉 125px。`NetFlow.vue` 新增 `ensureContentWithinView()`：按实测包围盒二次收敛，`zoom ∈ [0.78, 1]` 且内容居中；实测 1440 全量可见、1100 宽走移动列表分支。
- **面板打开时选中节点被盖住**：`ensureSelectionVisible()` 用 `shell.querySelector(".topology-side-panel")` 取面板，但面板与画布是同级节点 → 恒为 `null`，`right_limit` 退化成画布右边界，选中卡整张藏在面板下（修前 br-lan 绝对定位 943–1178，面板左边界 916）。改从 `document` 取面板后实测选中卡 712–914 < 面板 916，完整可见。

**移动端（390）**：列表态显示 `→ 路由核心`（WAN / br-lan / tun）与 `↔ br-lan`（ens19）；`dev_kind` / 状态 / 关系文案全部走 i18n；`MobileTopology.vue` 残留的 `--m3-*` 令牌（HIG 构建下未定义，卡片无底色无描边）替换为 `--hig-*`，实测卡片 `--hig-card` 底 + 0.5px separator + r7。

**测试**：`pnpm test` 18 用例通过（新增「四列结构」与「不带核心保持旧三列」两条）；`pnpm build`（含 `vue-tsc`）通过；门禁 74 条断言 0 未达标。

### 6.6 第七轮实测：mihomo 四页签取证（220 实机，1440 亮/暗）

§5 里「mihomo 只测信息页」的缺口这轮补齐：设置 / 规则 / 配置文件 / 日志四页签各采 1440 亮暗，逐页量面板尺寸、横向溢出、控件盒、滚动能力与文字对比度。同时把状态头的刷新间隔从「未核实」测成实数。

| 页签     | 面板（1440）                  | 横向溢出          | 关键实测值                                                                                                                                                    |
| -------- | ----------------------------- | ----------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 设置     | 1104×760                      | 0                 | 输入 1104×24、r6、13px；3 个文字钮 20 高；接入方式 3 卡 + 分流场景 3 卡                                                                                       |
| 规则     | 1104×802                      | 0                 | 13 张规则包卡，5 列 × 3 行（末行 3 张）；文案「0 / 13 已启用」「0 项已启用」与卡片数一致                                                                      |
| 配置文件 | 1104×365.4                    | 修前 5 处 → **0** | 动作钮 22×11 → **36–48×24**（12px / r6）；列表行 badge 与 meta 对比度亮 21:1 / 暗 15.09:1，meta 亮 19.29 / 暗 13.92（对最不利底）                             |
| 日志     | 修前 129.9（空态）→ **591.5** | 0                 | `.log-box` 1104×564、201 行、12/19.2、`overflow:auto`、纵向 3919 可滚、`scrollWidth == clientWidth` 无横向裁切；亮底 `rgb(245,245,247)`、暗底 `rgb(44,44,47)` |

四页签里查出并修掉三处真缺陷（都是取证时才暴露，不是新功能）：

- **AUD-15 配置文件动作按钮被压成 22×11，「切换/下载/原件」文字被裁**：`.cfg-actions` 的 `gap:10px` 加上 `:deep(.n-button){padding:0}`，让 tiny 文字钮高度退化成 11px；实测按钮 `scrollWidth 27 > clientWidth 22`，动作行 `sw 166 > cw 161`。改为 `flex-wrap:wrap + gap:4px`、按钮 `padding:0 6px; min-height:24px; font-size:12px; border-radius:var(--hig-r-6)`；复采五颗钮 36×24 / 36×24 / 36×24 / 48×24 / 36×24，溢出 0，亮暗同值。
- **AUD-16 深链 `?tab=log` 日志页恒空**：`AppDetail.vue` 的 `watch(() => tab.value === "log", …)` 没有 `immediate`，深链进入时 `tab` 初始化已是 log，watch 永不触发，`loadLogs()` 一次都没跑；异常又被 `catch {}` 吞掉，页面只显示「还没有日志。」而 `GET /api/v1/apps/mihomo/logs?lines=20` 实回 20 行（含 12-05 12:08:48 的 `dns resolve failed: SERVFAIL`）。加 `{ immediate: true }` 后复采 `logBox=true`、渲染 201 行。
- **AUD-17 状态头不轮询，「更新于」冻结**：12.5s 观察窗内只有 1 次 `status` 请求，页面常驻时内核挂了仍显示「运行中」。新增 5s `pollStatus()`（`busy` 时跳过，失败保留上次读数），实测请求落在 1.8 / 6.8 / 11.8s。

**令牌核验**：`.cfg-badge` / `.cfg-meta` 的颜色全部由 `base.css` 的 `--m3-*` → HIG 调色板桥接（`DEVIATIONS D-HIG-07`），本页无未定义令牌、无回退色。

**验证**：`pnpm build`（`vue-tsc` + vite，12.87s）通过，部署 220（`--skip-bin`，index `index-CbgYBkQl.js` / `index-Ba32Rofa.css`），smoke wan-links 1 条、未知 API 404；设计门禁 74 条断言 0 未达标。

**已判定不修的观察项**：日志页空态面板 129.9 高，与全站空态「按内容收缩」一致，不强行撑高；设置/规则页的 20 高文字钮沿用 AUD-D01 的 deferred 口径（HIG small 合同值）；规则卡 1440 下 5 列、末行 3 张是流式网格的自然结果，不计布局问题。

### 6.7 sing-box 起步：能力矩阵实测与「去假开关」（220 实机，1440 亮/暗）

sing-box 与 mihomo 共用同一份分层模型，但运行口径不同：sing-box 只开 mixed 入站监听 `127.0.0.1:7892`，不建 TUN、不接管 DNS、不改路由；Clash 订阅直读被拒（只收节点链接或导入 JSON）。所以界面不能整套照搬，先把「能力」变成数据。

**能力探测**：在 220 用 1.14.7 起临时实例，开 `experimental.clash_api`（127.0.0.1:19090）逐接口打一遍，结论是 insight 所需的读接口全部可用：

| 接口                   | 实测结果                                                                        | 对界面的含义                      |
| ---------------------- | ------------------------------------------------------------------------------- | --------------------------------- |
| `/version`             | `meta:true, premium:true, version:"sing-box 1.14.7"`                            | 版本号可直读                      |
| `/proxies`             | 完整，含 `GLOBAL`/`Selector`/`URLTest`，带 `history`/`now`/`all`                | 代理组卡可直接复用                |
| `PUT /proxies/PROXY`   | 204                                                                             | 组内切换可用                      |
| `/proxies/PROXY/delay` | `{"delay":3276}`；失败为 200 + `{"message":"Timeout"}`                          | 失败判定不能看状态码              |
| `/connections`         | 含 chains/metadata/rule/rulePayload/上下行                                      | 连接页可复用                      |
| `/rules`               | `{"type":"default","payload":"domain_suffix=baidu.com","proxy":"route(PROXY)"}` | 规则命中可展示，但需剥 `route()`  |
| `/configs`             | `mixed-port:0`、`tun:null`、`mode:"Rule"`                                       | 端口不能信 `/configs`，读 profile |

三条差异已登记：连接「规则」列未命中是 `final`（mihomo 是 `Match`），需本地化；`mixed-port` 为 0，端口读 profile/接口；`route(PROXY)` 需剥壳。

**去假开关**：新增 `src/apps/capabilities.ts`，把「有没有 TUN / 收不收 Clash 订阅 / 有没有 insight / 配置扩展名」做成能力位。设置页据此隐藏订阅分段与 TUN 行、强制 `sub_mode="nodes"`、payload 强制 `tun_enabled:false`、下载扩展名切 `.json`，并换成 sing-box 专用说明（只监听回环，流量由 Landscape 送进来，不需要 TUN 网卡）。实测 `sing-box-settings`：订阅页签 false、TUN 标签 false、说明 true、开关 0、溢出 0；`mihomo-settings` 三项仍为 true/true/1，未回退。

**AUD-18**：设置页场景卡原本靠 M3 色阶分面，HIG 的页底与卡面同为 `#fff`，5 张未选卡等于没有面。补 `0.5px var(--hig-separator)`，选中卡改填充 + 透明描边；实测亮 `rgba(0,0,0,.1)`、暗 `rgba(255,255,255,.12)`，卡高 122 不变、横向溢出 0，两应用同值。

### 6.8 sing-box 运行态接通（220 实机，1440 亮/暗）

这一轮把 sing-box 从「配置能保存」推到「内核真能起、页面真能读」。实机启动暴露的不是样式问题，而是三个会让应用根本起不来的硬缺陷：

| 缺陷                         | 实测现象                                                                                          | 修法                                                              |
| ---------------------------- | ------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------- |
| `route.rule_set` 写成对象    | 保存时 `sing-box check` 直接报 `cannot unmarshal object into []option.RuleSet`                    | 改成数组，每项自带 `tag`                                          |
| 远程 rule-set 首下走默认出站 | 默认出站是代理，节点未通 → 下载 `connection refused` → `FATAL start service`，systemd 连重启 5 次 | 保存时后端 `curl -4` 预下载到 `rule-sets/`，配置引用 `type:local` |
| 共用 insight 写死 mihomo     | sing-box 页请求的是 `/apps/mihomo/insight`                                                        | 组件收 `kind`，请求与测速都按当前应用                             |

启动成功后，`/configs` 回 `mixed-port:0`，端口改读编译常量；`/proxies` 的策略组是嵌套的（`LAND-PROXY → LAND-AUTO → 节点`），所以节点表与「当前出口」都要递归/顺链解析。实测 `groups=3`、`nodes=1（probe，标记出口）`、`selected=probe`、`errors=[]`、`mode=Rule`、`listen=127.0.0.1:7892`。

**验证**：`sing-box listening:true / active:true`；1440 亮暗截图无横向溢出，页面只出现 sing-box 自身内容（侧栏应用名「mihomo」属导航，不计）；门禁 74 条 0 未达标。测试用的临时 profile、config、rule-sets 与 systemd unit 已删除，服务恢复 `not-found / inactive`。

### 6.9 sing-box 三项体验收口（220 实机，1440 亮/暗）

本轮只动交互与错误文案，不改尺寸、间距、圆角、字号，按 DPP-1.0 v1.9.1 §6 复核几何与溢出，不新增皮肤数值。

**组 chip 叶子化**：后端 `insight.rs` 为每个组返回 `now_leaf = resolve_egress(proxies, now)`，`selected` 直接取叶子；前端 `MihomoInsight.vue` 的 chip 显示 `now_leaf`，`title` 保留 `原组 → 叶子 · N 个节点`，老数据没有 `now_leaf` 时回落 `now`。220 实测三组 `now` 仍分别是 `LAND-AUTO` / `LAND-PROXY` / `LAND-PROXY`，`now_leaf` 全是 `probe`；页头「当前走 probe」，`LAND-MEDIA · probe` 宽 124.5、`LAND-AI · probe` 宽 98.8，`title=LAND-PROXY → probe · 1 个节点`，最右 737.7 < 内容右缘 1400。

**规则集手动刷新**：`ensure_singbox_rule_sets(..., force)` 强制重下并返回 `(tag, bytes)`，新增 `POST /api/v1/apps/{kind}/rule-sets/refresh`（仅 sing-box）；设置页规则区在「2 / 13 已启用」右侧加「更新缓存」，只在 sing-box 且已勾选规则集时出现。实测按钮 56×16，x 1330–1386 落在 1104 宽区块（296–1400）内；接口 200 返回 4 项，4 个 `.srs` mtime 全部前进，toast「已更新 4 份规则集，重启应用后生效」；`title` 写明只更新本机缓存、不改配置、内核下次启动生效。

**保存失败明细**：下载失败文案带 `tag` / `URL` / `curl stderr`，并提示检查直连或取消该规则集。真机把 `raw.githubusercontent.com` 临时指向 `127.0.0.1` 后点「保存并生效」，接口 400，toast 完整显示 `https://raw.githubusercontent.com/SagerNet/sing-geosite/rule-set/geosite-cn.srs` 与 `curl: (7) Failed to connect … port 443`。过程中抓到一个前序遗留：axios 拦截器已把 `response.data` 拆成裸字符串再 reject，`catch` 里再读 `e.response.data` 只会退化成「启用失败」，已抽 `apiErrorText()` 统一处理 `runSave` / `runEnable` / `refreshRuleSets`。

**验证**：`pnpm build`（`vue-tsc` + vite）通过（`index-C8c7aZUh.js` / `index-EFCZKQV-.css`），部署 220；`cargo test -p landscape-webserver apps::insight::tests` 2 通过，release 二进制 22m46s 编完并部署（sha256 `ec174846187192a4…`）；设计门禁 74 条 0 未达标；亮/暗两档 `scrollWidth=innerWidth=1440`，无横向溢出。测试后 sing-box、临时 profile/config/rule-sets/unit 与 hosts 改动均已还原，服务回到 `not-found / inactive`。

### 6.10 规则集刷新按当前表单 + 缓存年龄（220 实机，1440/390）

本轮沿用 DPP-1.0 v1.9.1 的 HIG 单皮肤口径，只复用现有 `block-meta` 的 12/16 与 tiny 按钮，不新增尺寸、间距、圆角、字号或颜色 token。

**刷新语义**：`POST /api/v1/apps/{kind}/rule-sets/refresh` 改为可选 JSON body，带 body 时按当前表单编译，未保存的新勾选也会被下载；无 body 才回落到落盘 profile。实测保存 `ads` 时缓存 3 份，提交未保存的 `ads+google` body 返回 4 项并落盘 `geosite-google.srs`，GET profile 仍只有 `ads`；界面把勾选从 2 项点到 3 项（Telegram）后点「更新缓存」，toast「已更新 5 份规则集，重启应用后生效」，摘要从 4 份变 5 份。

**缓存摘要**：GET profile 返回 `rule_sets_cache[]`，规则区在说明与卡片之间加一行 12/16 `--m3-on-surface-variant` 文案「缓存 4 份 · 最老 9 分钟前」，`title` 逐项列 `tag · size · age`。未勾规则集时隐藏，避免默认 `geosite-cn` / `geoip-cn` 基线被误报为缺缓存。保存/启用成功后只重新拉 profile 的缓存 meta，不 `load()` 整个表单。

**几何**：1440 亮/暗 `scrollWidth=innerWidth=1440`，缓存行 1076×16，按钮 56×16（x 1330–1386）；390 亮/暗 `scrollWidth=innerWidth=390`，缓存行 314×16，规则块 `block-line` 314×57 换行但 `scrollWidth=clientWidth=314`，按钮仍在 314 宽块内（x 296–352），无横向溢出。门禁 74/74 通过。

**错误语义**：下载失败拆成保存「配置未保存」与刷新「缓存未更新」，都保留 tag、URL 与 curl stderr；临时阻断 `raw.githubusercontent.com` 实测刷新 400 文案含「缓存未更新」与 `curl: (7)`，恢复 hosts 后 200/4 项。
