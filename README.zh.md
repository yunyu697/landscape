<div align="center">

[![License: GPL v3](https://img.shields.io/badge/License-GPLv3-green.svg)](https://www.gnu.org/licenses/gpl-3.0)  

**Landscape 按域名路由流量——不止 IP。每个 flow 拥有独立 DNS 服务器**

**DNS 应答填充内核 eBPF map。数据包通过 XDP/TC 导向**

**无用户态数据路径。无 iptables**

> 基于 Rust / eBPF 开发。

</div>

[简体中文](./README.zh.md) | [English](./README.md) | [文档](https://landscape.whileaway.dev/)

## 截图
![Landscape Web UI](./assets/main.zh.png)

## 架构

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="./assets/arch-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="./assets/arch-light.svg">
  <img alt="Landscape 架构图" src="./assets/arch-light.svg">
</picture>

Landscape 将流量导向分为两层：

**DNS 平面（用户态）。** flow 即策略组，设备通过 IP/MAC 加入。每个 flow 拥有独立的 Hickory DNS 服务器，独立缓存、上游（UDP/DoH/DoT/DoQ）和规则。DNS 应答填充对应流的 eBPF map。

**数据平面（内核态）。** XDP 与 TC 钩子读取 eBPF map，直接在内核中导向数据包。命中 flow 的数据包按策略导向，其余流量直接通过，不产生用户态切换开销。

DNS 解析 → eBPF 流 map → TC/XDP 内核导向 → 接口路由

DNS 平面决策。内核执行。

## 核心特性
* DNS 驱动 eBPF 分流 — DNS 应答填充对应流的 kernel map
* 细粒度 NAT — 默认采用比对称型 NAT 更严格的策略，按域名/IP 放通全锥型 NAT（[详情](https://landscape.whileaway.dev/zh/features/nat.html)）
* 每流独立 DNS 隔离 — 独立缓存与上游配置，无跨流泄漏
* 命中 flow 的数据包导入 Docker 容器 — 可运行任意 TProxy 兼容程序
* 地理数据库管理 — 支持 DAT/TXT 格式
* 完整 REST API — UI 所有功能均可脚本化

## 为什么选择 Landscape

**标准 Linux，不被锁定。** Debian、Arch、openSUSE。不仅是你的“路由”，更是“你的”路由。

**升级无忧。** 单目录管理。替换二进制即升级，配置自动迁移，降级同样支持。

**NAT，按需开放。** BT/PT 按需使用全锥型 NAT，其余默认使用严格 NAT — 域名/IP 级控制，不搞一刀切。

**故障不扩散。** 每流独立 DNS 和分流策略。容器挂了？只有经过它的流量受影响。

## 使用 lkit 安装

[Landscape Kit](https://github.com/landscape-router/landscape-kit) 提供 `lkit` 控制台与 CLI，用于安装和管理 Landscape —— 首次部署、更新、版本切换、备份/恢复、修复以及网络接管。

```bash
curl --proto '=https' --tlsv1.2 -fsSL https://github.com/landscape-router/landscape-kit/releases/latest/download/install.sh | sudo sh
# 或者：
wget -qO- https://github.com/landscape-router/landscape-kit/releases/latest/download/install.sh | sudo sh
```

然后启动控制台：

```bash
sudo lkit
```

`sudo lkit` 会打开交互式控制台。自动化场景请使用明确的子命令，例如 `sudo lkit --non-interactive install --password-file /root/lkit-password`。发布二进制支持基于 glibc 的 Linux `x86_64` 与 `aarch64`；不支持 Alpine 等 musl 发行版。

如果你希望手动安装，仍可使用下面的步骤。

> **裸机手动安装：必须让 Landscape 独占网络栈。**
> 刚装好的 Debian/Ubuntu 上，NetworkManager、systemd-networkd、systemd-resolved 仍在管理同一批网卡。直接起二进制会出现：同一张网卡两套 DHCP 租约（双地址、双默认路由）、53 端口被 resolved 占用导致内置 DNS 报错。请用下面的包装脚本，而不是直接 `./landscape-webserver` —— 它会做一次**有记录、可回滚**的宿主网络接管。

### 带宿主接管的手动安装（推荐）

```bash
# 先在本地准备好二进制与解压后的静态资源
sudo ./scripts/install.sh --binary ./landscape-webserver --static-dir ./static
```

它做的事：

1. 校验内核 ≥ 6.12 与 BTF；
2. 把二进制与前端资源装到 `/root/.landscape-router`；
3. 执行 `scripts/hostnet.sh takeover`：把目标网卡在 NetworkManager 中设为 unmanaged、备份并移走 `systemd-networkd` 配置、注释 `ifupdown` 里对应 stanza、停用 `dhcpcd`、让 `systemd-resolved` 释放 53 端口、关闭 `ufw`，最后清掉残留的 IPv4 地址与默认路由，交给 Landscape 重新下发；
4. 写入 systemd 单元并启动服务。

所有改动都记录在 `/var/lib/landscape-hostnet/state`，可精确回滚：

```bash
sudo ./scripts/hostnet.sh status                 # 查看宿主侧现状与接管记录
sudo ./scripts/hostnet.sh takeover               # 仅接管，不启动服务
sudo ./scripts/hostnet.sh restore                # 回滚到接管前
sudo ./scripts/uninstall.sh [--purge]            # 停服务 + 删单元 + 回滚宿主网络
```

如果目标网卡正好承载当前 ssh 会话，takeover/restore 会自动把自己放进临时 systemd 单元里执行，清地址不会中断操作本身；期间会有一次短暂断连，等 Landscape 重新拿到 WAN 地址即可。

#### 管理入口：走 LAN 口，不要走 WAN 口

Landscape 是路由器。WAN 侧一旦启用 WAN 路由服务（`PUT /api/v1/services/wan`），eBPF 的 WAN 链会接管该网卡的收发路径，**WAN 口上的管理地址随之不可达**（ICMP、SSH、6443 全部不通，宿主自己的 IP 也一样）——这是预期行为，不是故障。

所以手动安装时请务必：

- 先确认能从 **LAN 侧** 打开 `https://192.168.5.1:6443`（或你给 LAN 配的地址）；
- 准备好 PVE/云平台 console 或物理串口，作为带外兜底；
- 不要在 WAN 侧的 SSH 会话里直接启用 WAN 路由服务——会话会立刻断开；
- 万一被锁在外面：console 里 `systemctl stop landscape`，必要时 `bash /root/lh/hostnet.sh restore` 把接管前的宿主网络恢复回来。

#### 从别的网段打开管理界面（管理机不在 LAN 段）

Landscape 的管理面开在 LAN 侧（`br-lan`，例如 `192.168.5.1:6443`），而运维机往往在 WAN 网段（例如 `10.0.0.0/24`），两者不是一个二层。三种做法，按推荐顺序：

1. **SSH 本地端口转发（零改动，最稳）**

   ```bash
   ssh -L 8443:192.168.5.1:6443 root@<WAN 侧 IP>
   ```

   然后在浏览器打开 `https://127.0.0.1:8443`（自签证书，忽略告警即可）。只要到宿主的 SSH 还通，这条路就通。

2. **直接用 WAN 侧 IP 访问**：服务监听 `0.0.0.0:6443`，所以 `https://<WAN 侧 IP>:6443` 也能开——**但只在 WAN 路由服务未启用时有效**，一旦启用 WAN 链，该地址立刻不可达（见上一节）。

3. **把管理机接进 LAN 段**：加一块 vNIC 接到同一 LAN，或让宿主承担 `WAN↔LAN` 路由。不推荐——接管后宿主网络栈由 Landscape 掌管，手工加的路由和转发规则会被覆盖。

> 自检：`sudo ./scripts/hostnet.sh guard` 会在接管后确认“目标网卡是否真的拿到 IPv4、6443 是否在监听”，不满足就自动回滚（接管时默认在 180 秒后自动跑一次，可用 `--no-guard` 关闭）。

> 实测（Debian 13 + ifupdown + dhcpcd）：接管后 WAN 地址由 Landscape 自带的 DHCP 客户端重新获取（本例 `10.0.0.193 → 10.0.0.194`），宿主原地址被清掉，不再出现双租约；WAN 链启用后只有 LAN 侧管理面保持可达。回滚后 `networking` 重新 active、地址回到 `.193`。

## 快速开始

### 前提条件

- Linux 内核 ≥ 6.12，启用 BTF/BPF，需要 `root` 权限；不支持非 Linux 内核（FreeBSD、macOS）
- Docker（可选，用于容器导流）

### 1. 创建配置目录

```bash
mkdir -p /root/.landscape-router
```

### 2. 下载发布资源

- 从 [Releases](https://github.com/ThisSeanZhang/landscape/releases)（后端二进制和前端静态资源分开发布）
  - 下载 `static.zip`
  - 下载对应架构的 `landscape-webserver` 二进制文件
- 解压到 `/root/.landscape-router/static`（可额外指定，此为默认路径）

### 3. 启动 Landscape

使用 `root` 运行：

```bash
./landscape-webserver
```

默认参数：配置目录 `/root/.landscape-router`，HTTPS 端口 `6443`，用户/密码 `root` / `root`。首次登录后请立即修改默认密码。

Landscape 可以在没有预置配置文件的情况下直接启动。如果你想通过 `landscape_init.toml` 进行初始化，请查看文档站中的配置说明。

更多参数可通过 `./landscape-webserver --help` 查看。

### 4. 打开管理界面

- `http://landscape.local:6300` 会自动跳转到 HTTPS
- `https://landscape.local:6443` 打开 Web UI
- `https://landscape.local:6443/api/docs` 打开 REST API 文档

## systemd 服务

确认服务运行正常后，可以把它配置成 `systemd` 服务：

```ini
[Unit]
Description=Landscape Router

[Service]
ExecStart=/root/landscape-webserver
Restart=always
User=root
LimitMEMLOCK=infinity

[Install]
WantedBy=multi-user.target
```

请把 `ExecStart` 改成你实际的二进制路径。

## 开发

构建指南：[BUILD.md](./BUILD.md) | [BUILD.zh.md](./BUILD.zh.md)

## License

- `landscape-ebpf`：[GNU General Public License v2.0](https://www.gnu.org/licenses/old-licenses/gpl-2.0.html)
- 其他部分：[GNU General Public License v3.0](https://www.gnu.org/licenses/gpl-3.0.html)

如果你有建议或遇到问题，请在这里提交 Issue：<https://github.com/ThisSeanZhang/landscape/issues>
