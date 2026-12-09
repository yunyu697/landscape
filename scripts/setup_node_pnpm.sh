#!/usr/bin/env bash
#
# 无 root 安装 node + pnpm 到 ~/opt/node（给 frontend-format-check 用）。
#
# 为什么不用 apt / corepack：Debian WSL 里 sudo 要密码；corepack 的 fetch 会
# `UND_ERR_CONNECT_TIMEOUT`，而且 corepack enable 留下的 shim 会让后续
# `npm i -g pnpm` 报 `EEXIST .../bin/pnpm`（WT-112）。
#
# 幂等：版本已对就直接退出，CI runner 上 node 已存在时等同 no-op。
#
# 环境变量：
#   NODE_VERSION   默认 22.14.0（与 package.json engines / CI runner 对齐）
#   PNPM_VERSION   默认 10.15.1（与 package.json 的 packageManager 对齐）
#   NODE_PREFIX    默认 ${HOME}/opt/node
#   NODE_MIRROR    默认 https://nodejs.org/dist
#   NPM_REGISTRY   默认 https://registry.npmmirror.com（官方源慢/超时的兜底）
set -euo pipefail

NODE_VERSION="${NODE_VERSION:-22.14.0}"
PNPM_VERSION="${PNPM_VERSION:-10.15.1}"
PREFIX="${NODE_PREFIX:-${HOME}/opt/node}"
MIRROR="${NODE_MIRROR:-https://nodejs.org/dist}"
REGISTRY="${NPM_REGISTRY:-https://registry.npmmirror.com}"

# npm / pnpm 都是 `#!/usr/bin/env node` 的脚本：不把自己装好的 bin 放进 PATH，
# 在 `env PATH=/usr/bin:/bin` 这种干净环境里连「版本校验」都会误判成没装。
export PATH="${PREFIX}/bin:${PATH}"

log() { echo "[node-setup] $*"; }

node_ok() {
    [[ -x "${PREFIX}/bin/node" ]] || return 1
    [[ "$("${PREFIX}/bin/node" --version 2>/dev/null)" == "v${NODE_VERSION}" ]]
}

pnpm_ok() {
    [[ -x "${PREFIX}/bin/pnpm" ]] || return 1
    [[ "$("${PREFIX}/bin/pnpm" --version 2>/dev/null)" == "${PNPM_VERSION}" ]]
}

install_node() {
    local arch tmp tarball
    arch="$(uname -m)"
    case "${arch}" in
        x86_64) arch="x64" ;;
        aarch64|arm64) arch="arm64" ;;
        *) log "不支持的架构 ${arch}"; return 1 ;;
    esac
    tarball="node-v${NODE_VERSION}-linux-${arch}.tar.gz"
    tmp="$(mktemp -d)"
    log "下载 node v${NODE_VERSION}（${arch}）"
    curl -fsSL --retry 3 -o "${tmp}/${tarball}" "${MIRROR}/v${NODE_VERSION}/${tarball}"
    tar -xzf "${tmp}/${tarball}" -C "${tmp}"
    rm -rf "${PREFIX}.new"
    mkdir -p "$(dirname "${PREFIX}")"
    mv "${tmp}/node-v${NODE_VERSION}-linux-${arch}" "${PREFIX}.new"
    # 旧版本整块换掉，别留下半新半旧的 bin/lib（DT-569 里的 PATH 兜底依赖 bin/node）
    rm -rf "${PREFIX}"
    mv "${PREFIX}.new" "${PREFIX}"
    rm -rf "${tmp}"
}

install_pnpm() {
    # corepack 的 shim 占了 bin/pnpm，先清掉，否则 npm 报 EEXIST（WT-112）
    rm -f "${PREFIX}/bin/pnpm" "${PREFIX}/bin/pnpx" "${PREFIX}/bin/corepack"
    log "安装 pnpm ${PNPM_VERSION}（registry=${REGISTRY}）"
    NPM_CONFIG_REGISTRY="${REGISTRY}" \
        "${PREFIX}/bin/npm" install -g "pnpm@${PNPM_VERSION}" --prefix "${PREFIX}" --no-audit --no-fund
}

if ! node_ok; then
    install_node
fi

if ! pnpm_ok; then
    install_pnpm
fi

if ! node_ok || ! pnpm_ok; then
    log "安装后校验失败：node=$("${PREFIX}/bin/node" --version 2>/dev/null || echo 缺) pnpm=$("${PREFIX}/bin/pnpm" --version 2>/dev/null || echo 缺)"
    exit 1
fi

log "就绪：node $("${PREFIX}/bin/node" --version) / pnpm $("${PREFIX}/bin/pnpm" --version)（${PREFIX}/bin）"
