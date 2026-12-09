#!/usr/bin/env bash
#
# 本地跑一遍 .github/workflows/check.yml 的门禁（CI 的对等替代）。
#
# 为什么需要它：fork yunyu697/landscape 的 Actions 被 GitHub 按"fork 用量规模"
# 策略整仓禁用（`gh workflow run` 直接回 422 "Actions has been disabled for this
# repository"），push 不再生成 run。开发机上的门禁脚本原本散在 C:\temp，不在仓库里，
# 换机就丢；这里把六个 job 的可跑部分收敛成一条命令，没装工具的门禁显式记 SKIP，
# 绝不静默当绿。
#
# 用法（在仓库根，WSL/Linux）：
#   bash scripts/ci_local.sh                 # 全跑，缺工具的记为 UNCOVERED
#   bash scripts/ci_local.sh --only clippy   # 只跑匹配到的门禁
#   bash scripts/ci_local.sh --only check,clippy,fmt   # 逗号分隔跑多项（pre-push 用它）
#   bash scripts/ci_local.sh --strict        # 未覆盖（SKIP）或未跑（--only 少跑）都算失败
#
# 对照 check.yml 的六个 job：
#   rust-check            → deps / check / clippy / clippy-matrix
#   rust-format-check     → fmt
#   rust-unit-tests       → test-apps / test-webserver
#   config-cli-e2e        → e2e
#   c-format-check        → cformat   （自带 pinned clang-format，无需系统安装）
#   frontend-format-check → frontend  （pnpm 装在 ~/opt/node/bin 时会自动补 PATH，缺则 SKIP）
set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

# 路径带空格时先在 WSL 原生副本上重跑一遍本脚本（DT-568 同族：仓库在 Windows 的
# `/mnt/c/Users/Tyler Zhang/...` 下，libbpf-sys 的 Makefile 会把首行拆成
# `make: *** No rule to make target '%.c', needed by '/mnt/c/Users/Tyler'.`）。
# `--no-sync` 可跳过，仅当仓库本就在无空格路径时才有意义。
if [[ "${ROOT}" == *" "* && "${1:-}" != "--no-sync" ]]; then
    TREE="${CI_LOCAL_TREE:-${HOME}/landscape-build}"
    echo "仓库路径含空格，先同步源码到 ${TREE} 再跑（target/ 与 .git 不同步）"
    mkdir -p "${TREE}"
    # node_modules / dist / .cache 不参与门禁（前端格式检查本来就要 pnpm，缺则 SKIP），
    # 但它们有几十万个小文件，走 9p 同步会把一次门禁拖到十几分钟。
    ( cd "${ROOT}" && tar -cf - \
        --exclude=./target --exclude=./.git \
        --exclude=./landscape-webui/node_modules --exclude=./landscape-webui/dist \
        --exclude=./.cache . ) | ( cd "${TREE}" && tar -xf - )
    cd "${TREE}"
    exec bash "${TREE}/scripts/ci_local.sh" "${@}"
fi

cd "${ROOT}"

ONLY=""
STRICT=0
while [[ $# -gt 0 ]]; do
    case "$1" in
        --only) ONLY="${2:-}"; shift 2 ;;
        --strict) STRICT=1; shift ;;
        -h|--help) sed -n '2,21p' "$0"; exit 0 ;;
        *) echo "未知参数: $1" >&2; exit 2 ;;
    esac
done

# --only 支持逗号分隔的多项（pre-push 钩子按改动面挑门禁，一次跑完）。
# 必须整名字匹配：子串匹配会让 `--only clippy` 顺带跑 `clippy-matrix`（实测过）。
want() {
    local name="$1" item
    [[ -z "${ONLY}" ]] && return 0
    local IFS=','
    for item in ${ONLY}; do
        [[ "${name}" == "${item}" ]] && return 0
    done
    return 1
}


LOG="${CI_LOCAL_LOG:-${ROOT}/target/ci-local.log}"
mkdir -p "$(dirname "${LOG}")"
: > "${LOG}"

if [[ -f "${HOME}/.cargo/env" ]]; then
    # shellcheck disable=SC1091
    . "${HOME}/.cargo/env"
fi

FAILED=0
UNCOVERED=0
NOTRUN=""
SUMMARY=""

now() { date +%s; }

mark() { SUMMARY="${SUMMARY}$1"$'\n'; }

# run_gate <名字> <命令...>；缺工具用 skip_gate
run_gate() {
    local name="$1"; shift
    if ! want "${name}"; then NOTRUN="${NOTRUN} ${name}"; return 0; fi
    local start end rc
    start=$(now)
    {
        echo
        echo "### ${name}"
        echo "\$ $*"
    } >> "${LOG}"
    if "$@" >> "${LOG}" 2>&1; then
        end=$(now)
        printf 'PASS  %-16s %3ss\n' "${name}" $((end - start))
        mark "$(printf 'PASS|%s|%ss' "${name}" $((end - start)))"
    else
        rc=$?
        end=$(now)
        printf 'FAIL  %-16s %3ss  (rc=%s)\n' "${name}" $((end - start)) "${rc}"
        awk -v pat="### ${name}" 'index($0, pat){f=1} f' "${LOG}" | tail -n 40
        mark "$(printf 'FAIL|%s|%ss' "${name}" $((end - start)))"
        FAILED=1
    fi
}

skip_gate() {
    local name="$1" reason="$2"
    if ! want "${name}"; then NOTRUN="${NOTRUN} ${name}"; return 0; fi
    printf 'SKIP  %-16s %s\n' "${name}" "${reason}"
    mark "$(printf 'SKIP|%s|%s' "${name}" "${reason}")"
    UNCOVERED=1
}

# ---------- rust-check ----------
deps_sqlite() {
    local features out
    for features in metric-persistent metric-persistent,gateway; do
        out="$(cargo tree --locked -p landscape-webserver --no-default-features \
            --features "${features}" --edges normal --prefix none)" || return 1
        if grep -E '^(sqlx-(mysql|postgres)|sea-orm-cli) v' <<< "${out}"; then
            echo "发布依赖里出现了数据库驱动/迁移 CLI（features=${features}）" >&2
            return 1
        fi
    done
}
clippy_matrix() {
    cargo clippy --locked -p landscape-metric --no-default-features -- -D warnings && \
    cargo clippy --locked -p landscape-webserver --no-default-features -- -D warnings && \
    cargo clippy --locked -p landscape-common --features mem-track -- -D warnings && \
    cargo clippy --locked -p landscape-common --features openapi -- -D warnings && \
    cargo clippy --locked -p landscape-database -p migration --all-targets \
        --features landscape-database/postgres-driver,landscape-database/mysql-driver,migration/cli -- -D warnings
}
# ---------- rust-unit-tests ----------
test_apps() { cargo test --locked -p landscape-apps --lib; }
test_webserver() { cargo test --locked -p landscape-webserver; }
# ---------- config-cli-e2e ----------
e2e() {
    cargo build --locked -p landscape-webserver && \
    bash scripts/config_cli_test.sh target/debug/landscape-webserver
}
# ---------- frontend-format-check ----------
# CI 是两步：先 pnpm install --frozen-lockfile，再按 workspace 过滤跑 format:check。
# 这里合成一个门禁，冷树也能一次跑过；warm 时 install 只做锁文件校验，几秒。
frontend() {
    pnpm install --frozen-lockfile && \
    pnpm --filter landscape-webui run format:check
}

if command -v cargo >/dev/null 2>&1; then
    run_gate deps        deps_sqlite
    run_gate check       cargo check --locked --workspace --features metric-persistent
    run_gate clippy      cargo clippy --locked --workspace --all-targets --features metric-persistent -- -D warnings
    run_gate clippy-matrix clippy_matrix
    run_gate fmt         cargo fmt -- --check
    run_gate test-apps   test_apps
    run_gate test-webserver test_webserver
    run_gate e2e         e2e
else
    for name in deps check clippy clippy-matrix fmt test-apps test-webserver e2e; do
        skip_gate "${name}" "没有 cargo（.cargo/env 未加载）"
    done
fi

run_gate cformat bash scripts/check_c_format.sh

# node/pnpm：装在用户目录时要补 PATH——`wsl bash -c` 不走 .bashrc，否则
# 「明明装了 pnpm」仍落 SKIP（DT-569）。两处都没有时自动装（无 root、幂等，
# 见 WT-112）；不想让它下载就 CI_LOCAL_AUTO_NODE=0。
ensure_pnpm() {
    [[ -x "${HOME}/opt/node/bin/node" ]] && export PATH="${HOME}/opt/node/bin:${PATH}"
    if command -v node >/dev/null 2>&1 && command -v pnpm >/dev/null 2>&1; then
        return 0
    fi
    [[ "${CI_LOCAL_AUTO_NODE:-1}" == "1" ]] || return 1
    [[ -f scripts/setup_node_pnpm.sh ]] || return 1
    echo "没找到 node/pnpm，自动执行 scripts/setup_node_pnpm.sh（WT-112）"
    bash scripts/setup_node_pnpm.sh >>"${LOG}" 2>&1 || return 1
    [[ -x "${HOME}/opt/node/bin/node" ]] && export PATH="${HOME}/opt/node/bin:${PATH}"
    command -v pnpm >/dev/null 2>&1
}

if ensure_pnpm; then
    run_gate frontend frontend
else
    skip_gate frontend "没有 pnpm / node，自动安装也没成（详见日志；CI_LOCAL_AUTO_NODE=0 可禁用自动安装）"
fi

echo
echo "---- 汇总 ----"
echo "${SUMMARY}"
echo "日志: ${LOG}"

if [[ "${FAILED}" -ne 0 ]]; then
    echo "结论: 有门禁失败"
    exit 1
fi
if [[ "${STRICT}" -eq 1 && ( "${UNCOVERED}" -ne 0 || -n "${NOTRUN}" ) ]]; then
    echo "结论: --strict：有门禁未覆盖或未跑（SKIP:${UNCOVERED} 未跑:${NOTRUN:-无}）"
    exit 1
fi
if [[ "${UNCOVERED}" -ne 0 ]]; then
    echo "结论: 已跑门禁全绿；未覆盖项见 SKIP（不算绿）"
elif [[ -n "${NOTRUN}" ]]; then
    echo "结论: 已跑门禁全绿；未跑:${NOTRUN}（--only 选择，不等于全绿）"
else
    echo "结论: 六个 job 全部覆盖且全绿"
fi
