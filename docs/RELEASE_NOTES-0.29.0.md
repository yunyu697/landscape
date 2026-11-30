# v0.29.0 发布日志

这次我把两件事放在同一个版本里收口：界面统一到 Material 3，以及 Debian 交付从“手工脚本”推进到可安装、可提示、可迁移。

## 界面

- 全站卡片统一 16px 圆角、无深色描边，浅色和深色主题使用偏主题色的卡片底色。
- 静态映射、DNS、ACME、设备、IPv6 PD、GeoIP/GeoSite、Docker、证书弹窗、分流追踪、拓扑关系卡统一到共享详情结构，`n-descriptions` 清零。
- 设备卡固定三行摘要，空值显示 `—`；390 窄屏两张卡高度一致。
- Docker 顶部服务状态卡压成横向状态条。
- 导航新增“应用”入口，内置 mihomo、sing-box、Tailscale，默认关闭、未安装。这个版本先做入口和目录，安装/启停接口还没接。

## Debian 交付

- `.deb` 用 `dpkg-shlibdeps` 从实际二进制生成依赖，不再手写库版本。
- `preinst` 检查内核 >= 6.12 和 BTF，不满足拒绝安装。
- apt hook 检测 Debian 大版本升级，写 `/run/landscape/upgrade-warning`，不拦安全更新。
- 安装后不会自动接管网络；已有 hostnet 状态才重启服务。全新机器先 `landscape-hostnet takeover`。
- `landscape-migrate export/import/verify` 支持在线 SQLite 快照，导入前自动备份，强制携带 `landscape_init.lock`。

## 升级建议

同 Debian 大版本内的安全更新正常做。跨大版本优先新机安装、导入、重新接管网络；原地升级只在有 console/IPMI 时做。

完整步骤见：

- `docs/UPGRADE.zh.md`
- `docs/UPGRADE.en.md`

## 已知限制

- 应用运行时尚未接入。
- 静态 musl `.deb` 构建脚本已就绪，但当前构建环境缺少 zig / cargo-zigbuild，本版未产出静态包。
- Debian 14 未实测，Debian 13.x 是支持基线。
- Web UI 内还没有升级提示，当前提示入口是 apt hook 和 `landscape-upgrade-check`。
