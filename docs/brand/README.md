# Ostium 品牌资产

项目内唯一存放品牌图形与品牌色的地方。产品代码（`landscape-webui/public/`、`src/theme/hig.ts`）
从这里取值，不从聊天记录或压缩包里临时抠。

## 来源

- 资产包：`Ostium-Brand-Assets-v1.1.zip`（2026-12-10 由项目所有者提供）
- 与 v1.0 的区别：v1.1 删掉了候选方案（`logo/candidates/`）、多配色 `tokens.json` 与预览站点，
  只保留定稿的 Abyss 单配色（`colors.css`）。**以本目录为准，v1.0 不再使用。**
- 定稿配色：Abyss——深墨蓝 `#07131F` / 电光青 `#22D3C5` / 次青 `#0E8A80`

## 目录

```
docs/brand/
├── colors.css        品牌色令牌（Abyss，唯一主配色）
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

标记本体是「外环 + 底部垂足」，`viewBox 0 0 48 48`，用 `fill-rule="evenodd"` 挖出内孔；
在浅底上要用 mono-black，深底上用主色或 mono-white。

## 产品侧映射

| 位置 | 用的文件 |
| --- | --- |
| `landscape-webui/public/icon-192.png`、`icon-512.png` | `app/icon-192.png`、`app/icon-512.png` |
| `landscape-webui/public/maskable-512.png` | `app/maskable-512.png` |
| `landscape-webui/public/apple-touch-180.png` | `app/apple-touch-180.png` |
| `landscape-webui/public/favicon.svg`、`favicon-16/32.png` | `app/favicon*` |
| 侧栏铭牌 `LandscapeMark.vue` | `logo/ostium-mark.svg` 的路径，颜色走容器 `currentColor` |

`icons/` 目前只是入仓备查，**没有**替换产品里的 Lucide 图标集（见 `landscape-webui/design/design-contract.json` 的 `icons` 段）。

## 许可

代码与文档按仓库根的 GPLv3 分发。品牌资产（Ostium 名称、标记、字标、图标）属于项目所有者的商标性资产，
**不在 GPLv3 授权范围内**：fork 或再分发时请替换成自己的名称与图形，不要沿用本目录的标识。

## 换代流程

1. 新资产包整包覆盖本目录，并在本文件「来源」段写下包名与日期；
2. 同步覆盖 `landscape-webui/public/` 的五个图标位（见上表）；
3. 配色若有变动，改 `colors.css` → 同步 `landscape-webui/src/theme/hig.ts` 的 `HIG_PALETTES` →
   跑 `python landscape-webui/design/palette-contrast.py` 确认阈值仍达标；
4. 重新生成 `docs/design/ostium-palette.html` 色卡截图（见该页注释）。
