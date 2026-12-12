# Ostium 品牌资产

项目内唯一存放品牌图形与品牌色的地方。产品代码（`landscape-webui/public/`、`src/theme/hig.ts`）
从这里取值，不从聊天记录或压缩包里临时抠。

## 来源

- 资产包：`Ostium-Brand-Assets-v1.1.zip`（2026-12-10 由项目所有者提供）
- 与 v1.0 的区别：v1.1 删掉了候选方案（`logo/candidates/`）、多配色 `tokens.json` 与预览站点；
  **以本目录为准，v1.0 不再使用。**
- 定稿配色（2026-12-12 定，取代 2026-12-11 的品牌青方案）：**产品 UI 强调色改用 DashStack 品牌蓝**。
  亮色主色 `#4880FF`、hover `#5088FF`、pressed `#4C61CC`、浅底文字 `#2F5BD7`；暗色主色 `#7BA0FF`。
  登录页品牌铭牌仍是品牌资产原样的**深墨底 `#07131F` + 电光青标记 `#22D3C5`**；
  电光青不再充当产品 UI 强调色，只保留在这枚铭牌和 App 图标里。
  `colors.css` 只是品牌层登记，产品 UI 令牌的唯一色源是 `landscape-webui/src/theme/hig.ts`。

## 目录

```
docs/brand/
├── colors.css        品牌色登记（与 hig.ts 对齐，不参与构建）
├── app/              App 与浏览器图标
│   ├── icon.svg / icon-192.png / icon-512.png       普通图标（深底 + 电光青标记）
│   ├── maskable.svg / maskable-512.png              Android 自适应图标（内缩留裁切余量）
│   ├── favicon.svg / favicon-16.png / favicon-32.png
│   └── apple-touch-180.png                           iOS 主屏图标
├── logo/             商标组合
│   ├── ostium-mark.svg / -compact / -mono-{black,white}   标记单用
│   ├── ostium-wordmark.svg / -mono-white                  字标
│   ├── ostium-logo.svg / -clearspace / -mono-{black,white} 横排组合
│   └── ostium-logo-stacked.svg / -mono-{black,white}       竖排组合
└── icons/            UI 线稿图标（24 个 + 合集 ostium-icons.svg）
```

## 标记使用边界（2026-12-12 定）

品牌图形在不同界面**不是同一套形态**，改一处不能顺手套到另一处：

| 位置 | 形态 | 尺寸 | 规则 |
|---|---|---|---|
| 登录页品牌区 | 深墨 `#07131F` 圆角铭牌 + 电光青 `#22D3C5` 标记，配黑/白字标 | 50×50（移动 44×44） | 保留品牌资产原样；不改单色、不去底板，不跟随 HIG 强调色 |
| 登录后左上角侧栏 | 单色透明图形，`currentColor`，无底板、无阴影 | 28×28（容器 34×34） | 浅色主题取近黑、暗色主题取近白；**只有这里用黑白透明版** |
| 浅色底物料 / 深色底物料 | `mono-black` / `mono-white` | 按版式 | 见 `logo/` 资产；不与上述两处混用 |

主色归主色、标记归标记：**UI 强调色可以整体换蓝，但登录页的铭牌不跟着换**。新人或后续改版先读本表，再动 `LandscapeMark.vue` 或登录页样式。

标记本体是「外环 + 底部垂足」，`viewBox 0 0 48 48`，用 `fill-rule="evenodd"` 挖出内孔；
在浅底上要用 mono-black，深底上用主色或 mono-white。

## 产品侧映射

| 位置 | 用的文件 |
| --- | --- |
| `landscape-webui/public/icon-192.png`、`icon-512.png` | `app/icon-192.png`、`app/icon-512.png` |
| `landscape-webui/public/maskable-512.png` | `app/maskable-512.png` |
| `landscape-webui/public/apple-touch-180.png` | `app/apple-touch-180.png` |
| `landscape-webui/public/favicon.svg`、`favicon-16/32.png` | `app/favicon*` |
| 登录后侧栏铭牌 `LandscapeMark.vue` | `logo/ostium-mark.svg` 的路径，单色透明，颜色走容器 `currentColor` |

`icons/` 目前只是入仓备查，**没有**替换产品里的 Lucide 图标集（见 `landscape-webui/design/design-contract.json` 的 `icons` 段）。

## 许可

代码与文档按仓库根的 GPLv3 分发。品牌资产（Ostium 名称、标记、字标、图标）属于项目所有者的商标性资产，
**不在 GPLv3 授权范围内**：fork 或再分发时请替换成自己的名称与图形，不要沿用本目录的标识。

## 换代流程

1. 新资产包整包覆盖本目录，并在本文件「来源」段写下包名与日期；
2. 同步覆盖 `landscape-webui/public/` 的五个图标位（见上表）；
3. 配色若有变动，只改一处：`landscape-webui/src/theme/hig.ts` 的 `HIG_PALETTES`；
   顺带把 `docs/brand/colors.css` 的品牌层登记值同步（它不参与构建）；
4. 改完令牌后按冻结口径走：先改设计稿 `docs/design/proposals/ostium-ia.html`（唯一数值源，d 档），
   再重生成 `landscape-webui/design/design-baseline/hig.template.html` 及 5 份基线，
   最后跑 `npm run design:audit`（需 `DESIGN_AUDIT_URL`/`DESIGN_AUDIT_TOKEN`），0 项未达标才算改完。
   审计产物 `design/render-audit` 跑完要 `git checkout --` 还原。
