> **历史存档 · 2026-12-11 作废**
> 本文件记录的是 Abyss 方案（品牌青整层铺 UI），该方案已被否决。当前生效的色板见
> `design/design-contract.json` 的 `themes.hig.colors` 与 `src/theme/hig.ts` 的 `HIG_PALETTES`，
> 门槛校验仍由 `design/palette-contrast.py` 承担（它直接读源码，不读本文件）。以下正文只作决策留痕，不要照抄其中的色值。

# Ostium 界面配色（Abyss · 已作废）

- 品牌色唯一事实源：`docs/brand/colors.css`（资产包 v1.1 定稿，Abyss 单配色）
- 角色映射：本文件；实现落在 `src/theme/hig.ts` 的 `HIG_PALETTES` + `applyHigVars`
- 允许偏离登记：`design/DEVIATIONS.md` 的 **D-HIG-08**（用品牌色替代 HIG 系统蓝 `#007AFF`）
- 变更校验：`python design/palette-contrast.py`（阈值不达标即失败，不靠肉眼）

## 角色表

| 角色（palette 字段） | CSS 令牌                        | Light                             | Dark                              | 用途                                     |
| -------------------- | ------------------------------- | --------------------------------- | --------------------------------- | ---------------------------------------- |
| window               | `--hig-window`                  | `#E9F0F3`                         | `#07131F`                         | 窗口底色、`theme-color`                  |
| sidebar              | `--hig-sidebar`                 | `rgba(245,249,251,.86)`           | `rgba(16,34,49,.86)`              | 左侧 rail（半透明 + 背景模糊）           |
| content              | `--hig-content`                 | `#FFFFFF`                         | `#0B1B2B`                         | 内容区底色                               |
| card                 | `--hig-card`                    | `#FFFFFF`                         | `#0E2130`                         | 卡片 / 表格 / 输入框 / 弹层              |
| subtle               | `--hig-subtle`                  | `#F3F7F9`                         | `#132A3A`                         | 表头、标签、分段控件槽底                 |
| hover / pressed      | `--hig-hover` / `--hig-pressed` | 墨蓝 5% / 9%                      | 浅青 7% / 12%                     | 悬停、按下                               |
| selected             | `--hig-selected`                | `rgba(10,118,108,.10)`            | `rgba(34,211,197,.16)`            | 选中行底色（叠在所在表面）               |
| text                 | `--hig-text`                    | `rgba(11,27,43,.88)`              | `rgba(231,242,245,.92)`           | 正文、标题                               |
| text2                | `--hig-text2`                   | `.62`                             | `.62`                             | 次要说明、字段值                         |
| text3                | `--hig-text3`                   | `.40`                             | `.40`                             | 占位、辅助说明、禁用态                   |
| accent               | `--hig-accent`                  | `#0A766C`                         | `#22D3C5`                         | 强调色：链接、选中文字、焦点环、主按钮底 |
| onAccent             | `--m3-on-primary`               | `#FFFFFF`                         | `#07131F`                         | 强调色上的前景（主按钮字、选中块字）     |
| separator            | `--hig-separator`               | 墨蓝 10%                          | 浅青 12%                          | 0.5px 分隔线、描边                       |
| border               | `--hig-border`                  | 墨蓝 16%                          | 浅青 20%                          | 控件外框                                 |
| ok / warn / err      | `--hig-ok` 等                   | `#1A7B43` / `#A16000` / `#C02B2B` | `#3DDC84` / `#FFB340` / `#FF6961` | 语义色，不品牌化                         |

表面层级（暗色由深到浅、亮色由灰到白）：`window → sidebar → content → card → subtle`。
另外三档抬升面：`--m3-surface-container-high / -high / -highest` =
`#EDF3F6 / #F2F7F9 / #E7EEF2`（亮）、`#1A3143 / #1E3749 / #234152`（暗）。

## 对比度实测（WCAG 2.1）

| 组合                                 | Light              | Dark               |
| ------------------------------------ | ------------------ | ------------------ |
| 强调色 on content（链接 / 选中文字） | 5.50               | 9.28               |
| 强调色 on card                       | 5.50               | 8.75               |
| 强调色 on selected 底                | 4.76               | 6.70               |
| onAccent on 强调底（主按钮）         | 5.50               | 9.98               |
| text on content                      | 12.34              | 13.04              |
| text2 on content                     | 4.90               | 6.50               |
| text3 on content（仅辅助/禁用）      | 2.52               | 3.47               |
| ok / warn / err on content           | 5.31 / 5.01 / 5.80 | 9.76 / 9.76 / 6.17 |

## 规则

1. **强调色分两档，不是同一个值**：亮色要压得住白字（`#0A766C`），暗色要够亮（`#22D3C5`）
   并把前景翻成深墨蓝。主按钮字色一律取 `p.onAccent`，**禁止再写死 `#fff`**——那是上一版在暗色下白字压青底的原因。
2. 语义色（成功 / 警告 / 错误）只调明暗两档，不跟着品牌走；状态色被品牌化会让"红=危险"失效。
3. 组件里禁止写死 hex：颜色只走 `--hig-*`（新组件同时给明暗两值）。`hig.css` 里仅登录输入框的
   亮底白 / 暗底抬亮 6% 保留，因为它表达的是"可输入区域"的形状而不是配色。
4. 表面层级靠这五档区分，不靠加阴影补层级；阴影只用于浮层。
5. 选中态底色 = 强调色 10%（亮）/ 16%（暗）叠在所在表面，选中文字仍用强调色；
   两者叠加后的对比度必须 ≥ 4.5，由 `palette-contrast.py` 守住。
6. 品牌铭牌（侧栏左上角的标记底板）不参与皮肤配色，固定 `#07131F` + `#22D3C5`，
   与 App 图标同一套。

## 与 HIG 的关系

尺寸、圆角、字号、控件档位仍按 `design/design-contract.json` 的 HIG 值；本配色只替换**颜色层**。
HIG 系统蓝 `#007AFF / #0A84FF` 与 Apple 中性灰（`#ECECEC`、`#1C1C1E` 等）不再使用，
差异已按 DPP §8 登记为 **D-HIG-08**，批准人：用户（2026-12-10）。

## 原型同步

`docs/design/proposals/ostium-ia.html` 的皮肤切换器共四档：`标准` / `锐利` / `通透` / `暗色`。
前三档只差圆角、密度与毛玻璃，**颜色同源**（强调色一律 `#0A766C`）；`暗色` 与产品 dark 模式一一对应
（`#22D3C5` + `onPrimary #07131F`）。原型里的 `--primary / --mint / --amber / --coral` 与本文件角色表逐项对齐，
旧的 HIG 系统蓝 `#2F5CFF` 与 Tailwind 语义色已全部清掉；改本文件时必须同步原型与 `hig.ts`。
