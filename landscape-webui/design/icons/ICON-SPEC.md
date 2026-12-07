# 图标规范（HIG 皮肤）

这套图标只解决一件事：**同一套界面里不允许出现两套笔触**，以及**角色与图形必须一一对应、不许凭印象挑**。

## 来源与参数

| 项       | 值                                          | 出处                                                       |
| -------- | ------------------------------------------- | ---------------------------------------------------------- |
| 图标集   | Lucide 1.87.0（ISC）                        | `https://cdn.jsdelivr.net/npm/lucide-static@1.87.0/icons/` |
| 本地副本 | `design/icons/lucide-1.87.0/*.svg`          | 已 vendored，构建不联网                                    |
| 网格     | 24×24                                       | 所有文件 `viewBox="0 0 24 24"`，构建脚本强校验             |
| 描边     | 2.0（@24 网格）                             | 显示 16px 时约 1.33px，与 SF Symbols 在 16pt 的观感一致    |
| 显示尺寸 | 16×16，线帽 round、连接 round               | `.i` 类                                                    |
| 不透明度 | 普通项 0.75 / 悬浮 0.9 / 选中 1 + accent 色 | `.rail-item .i`                                            |

选 Lucide 而不是 SF Symbols：SF Symbols 的授权不允许把字形随 Web 产物分发；Lucide 是同一类 24 网格、圆帽描边的几何风格，可直接 vendored。

## 角色表（唯一事实来源）

改图标只改 `design/icons/build-icons.mjs` 的 `ROLE`，然后 `node design/icons/build-icons.mjs`。
HTML 里只写 `<!--ICON:role-->`，不写 `<path d="...">`。

| role        | Lucide             | 用在哪       |
| ----------- | ------------------ | ------------ |
| `dashboard` | `gauge`            | 系统概览     |
| `flow`      | `route`            | 分流策略     |
| `devices`   | `laptop`           | 设备管理     |
| `network`   | `router`           | 网络状态     |
| `firewall`  | `shield`           | 防火墙与 NAT |
| `dns`       | `globe`            | DNS          |
| `geo`       | `earth`            | Geo 数据库   |
| `domains`   | `badge-check`      | 域名与证书   |
| `gateway`   | `network`          | 服务网关     |
| `docker`    | `container`        | Docker 管理  |
| `apps`      | `layout-grid`      | 应用         |
| `metrics`   | `activity`         | 监控分析     |
| `settings`  | `settings`（齿轮） | 系统设置     |
| `about`     | `info`             | 关于         |

## 硬规则

1. **`settings` 只能是齿轮（`settings`）**。太阳、辐条星、滑杆、扳手一律算错 —— 历史上这个位置被画成太阳共 3 次。
2. **不许手写 path**。新图标先进 `ROLE`，再下载对应 SVG 进 vendored 目录，再重建；页面里出现的 `<svg>` 必须带 `.i` 类且来自注入。
3. **不许混用填充与描边**。整套只有描边；需要实心语义时用不透明度区分，不改 `fill`。
4. **同一屏内图标不得混用别的图标集**（Material / Tabler / FontAwesome 都不行）。应用里已有的 `@vicons/material` 在实现阶段要按本表换成同语义 Lucide 图标，否则侧栏会出现两种笔触 —— 这正是上一版"看着不协调"的直接原因。
5. 新增导航项必须同时补 `role` 与中文标签，否则构建会因找不到图标而失败（构建脚本 `throw`，不是静默跳过）。

## 生成命令

```bash
node design/icons/build-icons.mjs      # 图标登记表 -> design/icons/icons.gen.json
node design-baseline/build.mjs         # 注入图标 + 生成四份基准
```
