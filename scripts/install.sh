#!/usr/bin/env bash
#
# landscape-install —— 手动安装 Landscape，并让 Landscape 完全接管宿主网络。
#
# 用法:
#   sudo ./scripts/install.sh --binary /root/landscape-webserver --static-dir /root/landscape-static
#   sudo ./scripts/install.sh --binary ... --ifaces "ens18 ens19"
#
# 做的事:
#   1. 校验前提（内核 >= 6.12、BTF、root）
#   2. 落盘二进制与前端静态资源到 /root/.landscape-router
#   3. 宿主网络接管（scripts/hostnet.sh takeover）：摘掉 NM/networkd/ifupdown/dhcpcd/resolved/ufw
#   4. 写入 systemd 单元并启动
#
# 卸载请用 ./scripts/uninstall.sh（会先停服务再回滚宿主网络）。
#
set -euo pipefail

HOME_DIR="/root/.landscape-router"
UNIT="/etc/systemd/system/landscape.service"
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"

BINARY=""
STATIC_DIR=""
IFACES=""
PURGE=0

log()  { printf '[install] %s\n' "$*"; }
die()  { printf '[install][error] %s\n' "$*" >&2; exit 1; }

while [ $# -gt 0 ]; do
    case "$1" in
        --binary)     BINARY="${2:-}"; shift 2 ;;
        --binary=*)   BINARY="${1#*=}"; shift ;;
        --static-dir) STATIC_DIR="${2:-}"; shift 2 ;;
        --static-dir=*) STATIC_DIR="${1#*=}"; shift ;;
        --ifaces)     IFACES="${2:-}"; shift 2 ;;
        --ifaces=*)   IFACES="${1#*=}"; shift ;;
        --purge)      PURGE=1; shift ;;
        -h|--help)    sed -n '2,25p' "$0"; exit 0 ;;
        *) die "未知参数: $1" ;;
    esac
done

[ "$(id -u)" -eq 0 ] || die "请用 root 运行"

# 1. 前提检查
kernel="$(uname -r | cut -d- -f1)"
log "内核: $kernel"
awk -v k="$kernel" 'BEGIN{split(k,a,"."); if (a[1] < 6 || (a[1] == 6 && a[2] < 12)) exit 1}' ||
    die "需要 Linux 内核 >= 6.12（Landscape eBPF 依赖），当前 $kernel"
[ -e /sys/kernel/btf/vmlinux ] || die "未检测到 BTF（/sys/kernel/btf/vmlinux），请用带 BTF 的内核"

# 2. 落盘
mkdir -p "$HOME_DIR"
if [ -n "$BINARY" ]; then
    [ -f "$BINARY" ] || die "找不到二进制: $BINARY"
    install -m 0755 "$BINARY" "$HOME_DIR/landscape-webserver"
    log "二进制已安装: $HOME_DIR/landscape-webserver"
elif [ ! -x "$HOME_DIR/landscape-webserver" ]; then
    die "未提供 --binary，且 $HOME_DIR/landscape-webserver 不存在"
fi

if [ -n "$STATIC_DIR" ]; then
    [ -d "$STATIC_DIR" ] || die "找不到静态资源目录: $STATIC_DIR"
    rm -rf "$HOME_DIR/static"
    mkdir -p "$HOME_DIR/static"
    cp -a "$STATIC_DIR"/. "$HOME_DIR/static"/
    log "前端资源已安装: $HOME_DIR/static"
elif [ ! -f "$HOME_DIR/static/index.html" ]; then
    die "未提供 --static-dir，且 $HOME_DIR/static/index.html 不存在"
fi

# 3. 宿主网络接管（若已接管则跳过）
if [ -f /var/lib/landscape-hostnet/state ]; then
    log "检测到已有接管状态，跳过 takeover"
else
    log "开始接管宿主网络…"
    # shellcheck disable=SC2086
    IFACES="$IFACES" bash "$SCRIPT_DIR/hostnet.sh" takeover ${IFACES:+--ifaces "$IFACES"}
fi

# 4. systemd 单元（接管结果持久化在 /etc 与 /var/lib 中，重启后依然生效，无需额外守护单元）
cat >"$UNIT" <<EOF
[Unit]
Description=Landscape Router
After=network.target

[Service]
Type=simple
User=root
WorkingDirectory=$HOME_DIR
ExecStart=$HOME_DIR/landscape-webserver
Restart=always
RestartSec=3
LimitNOFILE=1048576
LimitMEMLOCK=infinity

[Install]
WantedBy=multi-user.target
EOF

systemctl daemon-reload
systemctl enable --now landscape.service

sleep 3
log "服务状态: $(systemctl is-active landscape)"
log "管理入口: 请从 LAN 侧访问 https://<LAN 侧 IP>:6443 （默认 root/root，首次登录请改密码）"
log "注意: 启用 WAN 路由服务后，WAN 口上的管理地址将不可达（eBPF WAN 链接管），这是预期行为；"
log "      不要在 WAN 侧 SSH 里操作，务必保留 console / LAN 侧访问。"
log "如需卸载并回滚宿主网络: sudo $SCRIPT_DIR/uninstall.sh"
