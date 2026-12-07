# M3 Design Kit 登记表

依据：**DPP-1.0 v1.3.0 §7.2「规范数值必须取自官方 Design Kit」**
标准正文（唯一事实源）：`D:\Users\Tyler Zhang\Documents\Trae-CN\design-system\DESIGN-PARITY-STANDARD.md`

本文件回答三个问题：这套 M3 皮肤的每个数值**从哪来**、**哪些还没出处**、**哪些是已登记的偏离**。
没有登记的数值一律不得用于设计验收。

---

## 1. 当前状态

| 项                           | 状态                                                            |
| ---------------------------- | --------------------------------------------------------------- |
| 配色角色（16 个）            | 已对齐：由官方算法生成，可复算、可 diff                         |
| 字号（type scale 15 个角色） | 已对齐官方令牌：`@material/web@2.5.0` v0_192，60 项属性逐项一致 |
| 尺寸 / 间距 / 圆角           | `pending-baseline`：尚未绑定 Material 3 Design Kit（Figma）节点 |
| Figma 设计 kit 接入          | 未接入（设计稿侧仍无 kit 来源）                                 |
| 组件实现                     | Naive UI + 主题覆盖，不是 `@material/web`（见 §4）              |

因此整套皮肤当前记为 **`pending-baseline`**：配色与字号可信，几何（尺寸/间距/圆角）未取证。不得对外声称「已对齐 M3」。

## 2. 已登记的官方资源

| 规范       | 资源                                                                                  | 版本                              | 获取地址                                                                                      | 取值单元                                                             |
| ---------- | ------------------------------------------------------------------------------------- | --------------------------------- | --------------------------------------------------------------------------------------------- | -------------------------------------------------------------------- |
| Material 3 | `@material/material-color-utilities`（Material Theme Builder 同款算法库，Apache-2.0） | `0.4.0`（2026-12-05 从 npm 拉取） | https://www.npmjs.com/package/@material/material-color-utilities                              | `MaterialDynamicColors.<role>`，`SchemeTonalSpot`，`contrastLevel=0` |
| Material 3 | `@material/web` 官方 typescale 令牌（Apache-2.0，已 vendored 入仓）                   | `2.5.0`（design system v0.192）   | https://www.npmjs.com/package/@material/web → `tokens/versions/v0_192/_md-sys-typescale.scss` | `md.sys.typescale.<role>.{size,line-height,tracking,weight}`         |
| Material 3 | Material 3 Design Kit（Figma）                                                        | 未登记                            | —                                                                                             | —                                                                    |

配色取值链路：

```
seed（五套主色）
  → Hct.fromInt(argbFromHex(seed))
  → new SchemeTonalSpot(hct, isDark, 0)
  → MaterialDynamicColors.<role>.getArgb(scheme)
  → hexFromArgb(...)
产物：src/theme/m3-palette.gen.ts + design/m3-palette.gen.json
```

| 种子             | 亮色 primary | 亮色 surface | 暗色 primary |
| ---------------- | ------------ | ------------ | ------------ |
| blue `#316483`   | `#236488`    | `#F6FAFE`    | `#93CDF6`    |
| pine `#296A55`   | `#176B53`    | `#F5FBF6`    | `#89D6B8`    |
| indigo `#535C8C` | `#505B92`    | `#FBF8FF`    | `#B9C3FF`    |
| amber `#8A5100`  | `#855317`    | `#FFF8F4`    | `#FCB974`    |
| violet `#6750A4` | `#65558F`    | `#FDF7FF`    | `#CFBDFE`    |

生成命令：`npm --prefix landscape-webui run gen:m3`（需要 `npm i --no-save @material/material-color-utilities@0.4.0`，不写入运行时依赖与 lockfile）。
复算与提交的色值不一致时，以重新生成结果为准并提交 diff，不接受手改色值。

## 3. 角色映射

| 本项目字段                                    | M3 角色                                   | 用途                          |
| --------------------------------------------- | ----------------------------------------- | ----------------------------- |
| `primary` / `onPrimary`                       | primary / onPrimary                       | 填充按钮、选中段、链接文字    |
| `primaryContainer` / `onPrimaryContainer`     | primaryContainer / onPrimaryContainer     | 低强调容器                    |
| `secondaryContainer` / `onSecondaryContainer` | secondaryContainer / onSecondaryContainer | 选中项底                      |
| `surface`                                     | surface                                   | 页面底                        |
| `surfaceLow`                                  | surfaceContainerLow                       | app 底（`bodyColor`）         |
| `surfaceLowest`                               | surfaceContainerLowest                    | 亮色卡片底                    |
| `surfaceContainer`                            | surfaceContainer                          | 弹窗、暗色卡片                |
| `surfaceHigh` / `surfaceHighest`              | surfaceContainerHigh / Highest            | 轨道、层级底                  |
| `onSurface`                                   | onSurface                                 | 正文                          |
| `onSurfaceVariant`                            | onSurfaceVariant                          | 次要文字                      |
| `outlineVariant`                              | outlineVariant                            | 描边、分隔线（叠 alpha 使用） |
| `error`                                       | error                                     | 错误文字                      |
| `success`                                     | **无对应角色**                            | 见 DEVIATION-M3-01            |

## 3.1 字号（type scale）

事实源入仓：`design/vendor/md-sys-typescale-v0_192.scss`（官方原件，勿改）+ `design/vendor/md-ref-typeface-v0_192.scss`。
生成器 `scripts/gen-m3-typescale.mjs` 直接解析这两份 SCSS（rem × 16 → px），产物 `src/theme/m3-typescale.gen.ts` / `design/m3-typescale.gen.json`。
运行时只读变量：`--m3-ts-<role>-{size,line-height,tracking,weight}`，工具类 `.m3-type-<role>`。

15 个角色取值（px，w=字重，t=字距）：

| 角色            | size / line-height | w   | t     |
| --------------- | ------------------ | --- | ----- |
| display-large   | 57 / 64            | 400 | -0.25 |
| display-medium  | 45 / 52            | 400 | 0     |
| display-small   | 36 / 44            | 400 | 0     |
| headline-large  | 32 / 40            | 400 | 0     |
| headline-medium | 28 / 36            | 400 | 0     |
| headline-small  | 24 / 32            | 400 | 0     |
| title-large     | 22 / 28            | 400 | 0     |
| title-medium    | 16 / 24            | 500 | 0.15  |
| title-small     | 14 / 20            | 500 | 0.1   |
| body-large      | 16 / 24            | 400 | 0.5   |
| body-medium     | 14 / 20            | 400 | 0.25  |
| body-small      | 12 / 16            | 400 | 0.4   |
| label-large     | 14 / 20            | 500 | 0.1   |
| label-medium    | 12 / 16            | 500 | 0.5   |
| label-small     | 11 / 16            | 500 | 0.5   |

已落到界面的位置（值均实测，见 §6）：

| 位置                              | 角色                                                    | 实测（size/line-height/tracking/weight）                         |
| --------------------------------- | ------------------------------------------------------- | ---------------------------------------------------------------- |
| 展开态侧栏标题 `Landscape`        | title-small                                             | 14 / 20 / 0.1 / 500                                              |
| 展开态侧栏副标题 `Router Console` | label-small                                             | 11 / 16 / 0.5 / 500                                              |
| 展开态导航项 / 子项               | label-large / label-medium                              | 14 / 20 / 0.1 / 500、12 / 16 / 0.5 / 500                         |
| 折叠态导航项 / 标签               | label-medium / label-small                              | 12 / 16 / 0.5 / 500、11 / 13.2 / 0.5 / 500（见 DEVIATION-M3-04） |
| 面包屑父级 / 分隔符               | body-small                                              | 12 / 16 / 0.4 / 400                                              |
| 当前页标题                        | title-medium                                            | 16 / 24 / 0.15 / 500                                             |
| 详情卡字段名 / 值 / 大值 / chip   | label-medium / body-medium / title-medium / label-large | 12 / 16、14 / 20、16 / 24、14 / 20                               |
| 空态描述                          | body-medium                                             | 14 / 20                                                          |

表格单元格仍是 12–13px，属 DEVIATION-M3-02（密度），未强套 label/body 角色。

## 4. 与官方组件库的关系

- 不使用 `@material/web`：本面板的表格、树表、虚拟滚动、表单校验依赖 Naive UI；官方 Web 组件无数据表实现，替换等于重写外壳。
- 图标用 `@vicons/material`（Material Icons → Vue 组件），不是 Material Symbols 可变字体，字重/光学尺寸不可调。
- 以上两条属于「规范未覆盖 / 实现层选择」，登记在此，不参与几何验收。

## 5. 偏离登记（§8）

| 编号            | 范围   | 偏离内容                                                                    | 原因                                                              | 批准人 | 状态   |
| --------------- | ------ | --------------------------------------------------------------------------- | ----------------------------------------------------------------- | ------ | ------ |
| DEVIATION-M3-01 | 语义色 | `success` 使用项目色 `#1F6B3A`（亮）/ `#7FD79A`（暗）                       | M3 无 success 角色，kit 未覆盖，不从相邻角色类推                  | 待批   | 实施中 |
| DEVIATION-M3-02 | 密度   | 表格行高、单元格内距、表头字号按桌面密集后台设定（12–13px），非 M3 触屏尺寸 | M3 无 compact 档；路由器面板需一屏扫过上百行                      | 待批   | 实施中 |
| DEVIATION-M3-03 | 字号   | `m3-detail-value-lg` 原为 18px，现改为 title-medium 16/24                   | 官方 type scale 无 18px 档，就近选 title-medium；不新增规范外档位 | 待批   | 已实施 |
| DEVIATION-M3-04 | 字号   | 折叠轨标签 label-small 行高用 1.2（13.2px）而非官方 16px                    | 56dp 项高内要容纳「图标 + 两行标签」，16px 行高会溢出 4px         | 待批   | 已实施 |

## 6. 门禁

```
npm --prefix landscape-webui run check:m3        # 5 配色 × 亮暗 × 17 组前景/底 = 170 组 WCAG 比值
npm --prefix landscape-webui run check:m3-type   # 15 角色 × 4 属性与官方 SCSS 比对 + CSS 工具类 + 外壳无字面字号
```

配色门禁当前结果：**170 组 / 0 组未达标**，最低 6.13:1（pine 亮色）。
字号门禁当前结果：**15 角色 / 60 项属性一致**，`m3.css` 内不再有字面 px 字号（图标字号 `.tab-add` 显式白名单）。
门禁读的是 `design/m3-palette.gen.json` 与 `design/m3-typescale.gen.json`，与运行时同一份数据；改表必然改门禁输入。

浏览器实测（220，blue 配色，1440 / 1100 / 390 三档）：`scrollWidth - innerWidth = 0`；侧栏展开宽 256、折叠宽 96，与 `--m3-rail-expanded / --m3-rail-width` 一致。

## 7. 变更记录

| 日期       | 内容                                                                                                            |
| ---------- | --------------------------------------------------------------------------------------------------------------- |
| 2026-12-05 | 建档：配色改由官方算法生成，登记资源与角色映射，尺寸部分记 `pending-baseline`                                   |
| 2026-12-05 | 补字号：vendored `@material/web@2.5.0` v0_192 typescale，15 角色全量落成令牌并接入外壳；新增 DEVIATION-M3-03/04 |
