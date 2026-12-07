# Landscape — HIG 皮肤设计合同（人读版）

[设计基准确认卡]

| 项       | 值                                                                                                              |
| -------- | --------------------------------------------------------------------------------------------------------------- |
| 项目     | Landscape（Rust + Vue3 路由器面板，仓库 7B18，分支 `feat/m3-redesign`）                                         |
| 设计规范 | Apple HIG（macOS 27 UI Kit）；Fluent 2 本期冻结在结构层，不出数值合同                                           |
| 标准版本 | DPP-1.0 **1.6.5**（`kits.py check`，2026-12-05，落后 0 提交）                                                   |
| 设计文件 | `design-baseline/` 四份（`hig.template.html` + `build.mjs` 生成：light/dark × 1440/1100），用户 2026-12-05 认可 |
| 设计视口 | 1440×900、1100×900                                                                                              |
| 应用视口 | 1440×1000、1100×900                                                                                             |
| 状态     | 语言 zh-CN；主题 light / dark；数据 = 真实内核数据只读快照；rail 展开 / 折叠                                    |
| 门禁命令 | `npm run design:verify` → `e2e/design-audit.mjs`（期望值取自设计稿实测，容差 ±2px）                             |
| 当前状态 | **active**（2026-12-05 220 实机 36/36 通过、0 项未达标，报告 `design/render-audit/audit.md`）                   |

---

## 1. 尺寸令牌（全部取自官方 kit 组件状态）

kit 名称：Apple Design Resources — macOS 27 UI Kit
kit 版本：macOS 27（Sketch 2026.3.1）
获取地址：https://www.sketch.com/s/57153a31-3379-4737-8ac6-dbfd6525f052
取值组件：见下表 `来源` 列，逐条对应 `design/hig-kit-values.json` 的 `kitPath`

### 控件高度

| 令牌                   | 值 (px) | 来源组件                                 |
| ---------------------- | ------- | ---------------------------------------- |
| control.height.mini    | 16      | button.push.mini / field.text.mini       |
| control.height.small   | 20      | button.push.small / field.text.small     |
| control.height.regular | 24      | button.push.regular / field.text.regular |
| control.height.large   | 28      | field.text.large                         |
| control.height.xlarge  | 36      | field.text.xlarge                        |

### 圆角

| 令牌                   | 值 (px)  | 来源组件                            |
| ---------------------- | -------- | ----------------------------------- |
| radius.control.mini    | 4        | Text Fields/Light/1 Mn Focus Ring   |
| radius.control.small   | 5        | Text Fields/Light/2 Sm Focus Ring   |
| radius.control.regular | 6        | Text Fields/Light/3 Rg Focus Ring   |
| radius.control.large   | 7        | Text Fields/Light/4 Lg Focus Ring   |
| radius.control.xlarge  | 9        | Text Fields/Light/5 XL Focus Ring   |
| radius.pill            | 完全圆角 | Search Fields/Light/3 Rg Focus Ring |

圆角阶梯 `4 / 5 / 6 / 7 / 9` 由各类控件的 Mask 与 Focus Ring 形状实测而得，每档各 4 处一致；原始路径在 `hig-kit-values.json` 的 `radiusLadderByHeight`。

### 字号与行高

| 令牌                 | 字号 / 行高 | 依据                          |
| -------------------- | ----------- | ----------------------------- |
| text.control.mini    | 10 / 13     | kit 内 152 处                 |
| text.control.small   | 11 / 14     | kit 内 80 处                  |
| text.control.regular | 13 / 16     | kit 内 942 处（控件标签主档） |
| text.body            | 15 / 20     | kit 内 48 处                  |
| text.title           | 17 / 22     | kit 内 10 处                  |
| text.largeTitle      | 24 / 36     | kit 内 68 处                  |

字体：SF Pro（Medium 2457、Semibold 419、Bold 396），回退 `-apple-system, BlinkMacSystemFont, system-ui`。

### 其它控件

| 项             | 值              | 来源                                         |
| -------------- | --------------- | -------------------------------------------- |
| 侧栏展开宽     | 256             | Sidebars/Light/Examples/Active/Medium        |
| 开关           | 54×24，完全圆角 | Toggles - Switches/Light/Content Area/3 Rg   |
| 复选框（常规） | 16×16           | Toggles - Checkboxes/Light/Content Area/3 Rg |

---

## 1.5 图标

| 项          | 值                                                     | 来源                                      |
| ----------- | ------------------------------------------------------ | ----------------------------------------- |
| 图标集      | Lucide 1.87.0（ISC）                                   | `design/icons/lucide-1.87.0/`（vendored） |
| 网格 / 描边 | 24×24 / 2.0                                            | 24 网格统一，16px 显示时约 1.33px         |
| 显示尺寸    | 16×16，圆帽圆角连接                                    | `.i` 类                                   |
| 不透明度    | 静默 0.75 / 悬浮 0.9 / 选中 1 + accent                 | `.rail-item .i`                           |
| 登记表      | 14 个角色 → Lucide 名                                  | `design/icons/icons.gen.json`             |
| 规则        | `settings` 固定齿轮；禁止手写 path；禁止混用其它图标集 | `design/icons/ICON-SPEC.md`               |

图标来源换成 Lucide 的原因：SF Symbols 不能随 Web 产物分发，而 Lucide 是同一类 24 网格、圆帽描边的几何风格，可 vendored、可校验。**实现阶段必须把侧栏现用的 `@vicons/material` 按角色表换掉**，否则同一侧栏会出现两种笔触。

---

## 2. 结构规则

- 外壳：左侧 rail + 右侧内容区。rail 展开 256、折叠为图标轨；两态是同一元素的宽度变化，不换 DOM。
- 密度：档位由**控件用途**决定（常规交互 regular，表格内 small），不做全局密度切换——这点与 M3 的 density 概念不同，不能混用。
- 行卡：视觉圆角画在 `::before`，真实行保持整宽。
- 热区：可点击行不低于 32px；表格行高小于 32 时用透明扩展补足，不改行高。
- 共用层只放结构（布局、对齐、类名语义、行为），不放行高/内距/字号/圆角（DPP §7.1 原则二）。

## 3. 颜色

**pending-baseline**。kit 给的是主题色块与 Material 层，本项目配色尚未定稿；按既有偏好不默认上紫，需在定稿设计稿里确定主色后再回填。深浅两套各自独立取值，禁止用一套值套两种主题。

## 4. 验收口径

- 逐元素比对几何、底色、圆角；几何容差 2px，圆角按合同值精确比较（容 0.5px 取整）。
- light / dark 各自一份基准；两个断点各自一份基准。
- 对照顺序：应用实测 → 合同值 → kit 来源节点，三段都要能对上。
- 状态：`pending-baseline`；拿到定稿设计 HTML 并跑完 P2 才可转 `pending-adopt`，0 未达标才可转 `active`。

## 5. 允许偏离

见 `design/DEVIATIONS.md`：D-HIG-01（按钮圆角）、D-HIG-02（分段控件圆角）、D-HIG-03（复选框 mini/small），三条均因 **kit 未覆盖**，批准人待定。
