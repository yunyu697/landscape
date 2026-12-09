#!/usr/bin/env bash
# 220 部署入口：门禁章 → 上传 → 重启 → 复核（远端 sha256 + /api/version），一页日志可回溯。
#
# 为什么要有这条入口：以前"上机"是一串临时 ssh/scp 命令，改完代码忘了跑门禁也能推上去，
# 事后还得靠 `ls -l` 和人工 sha256 判断到底上了没上。现在部署只认 `ci_local.sh --strict`
# 全量全绿写下的章（target/ci-local-stamp），章里带提交号，所以"门禁过的"和"上机的"是同一份。
#
# 用法（在 WSL 里跑）：
#   bash scripts/deploy_220.sh --bin ~/landscape-build/target/release/landscape-webserver
#   bash scripts/deploy_220.sh --bin <bin> --web ~/landscape-build/landscape-webui/dist
#   可选：--host 10.0.0.220（默认）、--password 123456（默认，走 SSHPASS 环境变量）
#         --git <短 sha>（默认取当前 HEAD）、--skip-ci（跳过门禁章，日志留痕）、--dry-run
set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
HOST="10.0.0.220"
PASS="123456"
BIN=""
WEB=""
GIT_SHA=""
SKIP_CI=0
DRY_RUN=0
CHECK_ONLY=0
HOME_DIR="/root/.landscape-router"
STAMP="${ROOT}/target/ci-local-stamp"
DEPLOY_LOG="${ROOT}/target/deploy-history.log"

while [[ $# -gt 0 ]]; do
    case "$1" in
        --bin) BIN="${2:-}"; shift 2 ;;
        --web) WEB="${2:-}"; shift 2 ;;
        --host) HOST="${2:-}"; shift 2 ;;
        --password) PASS="${2:-}"; shift 2 ;;
        --git) GIT_SHA="${2:-}"; shift 2 ;;
        --skip-ci) SKIP_CI=1; shift ;;
        --dry-run) DRY_RUN=1; shift ;;
        --check-only) CHECK_ONLY=1; shift ;;
        -h|--help) sed -n '2,16p' "$0"; exit 0 ;;
        *) echo "未知参数: $1" >&2; exit 2 ;;
    esac
done

[[ -n "${GIT_SHA}" ]] || GIT_SHA="$(git -C "${ROOT}" rev-parse --short=9 HEAD 2>/dev/null || echo unknown)"

# ---------- 关卡：门禁章 ----------
if [[ "${SKIP_CI}" -eq 1 ]]; then
    echo "[ci] --skip-ci：跳过门禁章（未校验 ${STAMP}）"
    CI_LINE="ci=skipped"
elif [[ ! -f "${STAMP}" ]]; then
    echo "[ci] 拒绝部署：没有门禁章 ${STAMP}" >&2
    echo "     先跑 bash scripts/ci_local.sh --strict（11 项全绿才盖章）；确实要跳过请加 --skip-ci" >&2
    exit 1
else
    STAMP_RESULT="$(sed -n 's/^result=//p' "${STAMP}")"
    STAMP_SHA="$(sed -n 's/^sha=//p' "${STAMP}")"
    STAMP_GATES="$(sed -n 's/^gates=//p' "${STAMP}")"
    STAMP_TIME="$(sed -n 's/^time=//p' "${STAMP}")"
    if [[ "${STAMP_RESULT}" != "pass" ]]; then
        echo "[ci] 拒绝部署：章上结果不是 pass（${STAMP_RESULT:-空}）" >&2; exit 1
    fi
    if [[ "${STAMP_GATES}" != "11" ]]; then
        echo "[ci] 拒绝部署：章上只跑了 ${STAMP_GATES:-?} 项门禁，不是全量 11 项" >&2; exit 1
    fi
    if [[ "${STAMP_SHA}" != "${GIT_SHA}"* ]]; then
        echo "[ci] 拒绝部署：章对应提交 ${STAMP_SHA:0:9}、期望 ${GIT_SHA}——门禁过的不是这份代码" >&2
        echo "     先重跑 bash scripts/ci_local.sh --strict，或改成正确的 --git" >&2
        exit 1
    fi
    echo "[ci] 门禁章 OK：sha=${STAMP_SHA:0:9} gates=${STAMP_GATES} time=${STAMP_TIME}"
    CI_LINE="ci=pass sha=${STAMP_SHA:0:9} gates=${STAMP_GATES} time=${STAMP_TIME}"
fi

[[ -n "${BIN}" || "${DRY_RUN}" -eq 1 || "${CHECK_ONLY}" -eq 1 ]] || { echo "必须给 --bin（或用 --dry-run 只看计划 / --check-only 只体检）" >&2; exit 2; }
if [[ -n "${BIN}" && ! -f "${BIN}" ]]; then echo "二进制不存在：${BIN}" >&2; exit 2; fi
if [[ -n "${WEB}" && ! -d "${WEB}" ]]; then echo "前端目录不存在：${WEB}" >&2; exit 2; fi

BIN_SHA="$(sha256sum "${BIN}" 2>/dev/null | cut -d' ' -f1)"
BIN_BYTES="$(stat -c %s "${BIN}" 2>/dev/null || echo '?')"
REMOTE_BIN="${HOME_DIR}/landscape-webserver"
TS="$(date +%Y%m%d-%H%M%S)"
BACKUP="${HOME_DIR}/bak-deploy-${GIT_SHA}-${TS}"
SSH_OPTS="-o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=8"

remote() { sshpass -e ssh ${SSH_OPTS} "root@${HOST}" "$@" </dev/null; }

# 只读体检：不写远端任何文件，只读 ssh 通道 + 现役二进制 sha + /api/version。
# 用途：部署前确认"这条 sshpass 通道现在真的能用"，避免闸门过了、传输才炸。
if [[ "${CHECK_ONLY}" -eq 1 ]]; then
    export SSHPASS="${PASS}"
    LIVE_SHA="$(remote "sha256sum ${REMOTE_BIN} | cut -d' ' -f1" | tr -d '\r')"
    echo "[check] 现役二进制 sha256=${LIVE_SHA:-<读不到>}"
    ACTIVE="$(remote "systemctl is-active landscape" | tr -d '\r')"
    echo "[check] 服务状态=${ACTIVE:-<读不到>}"
    VJ="$(remote "curl -sk https://127.0.0.1:6443/api/version" | tr -d '\r')"
    echo "[check] /api/version = ${VJ:-<读不到>}"
    [[ -n "${LIVE_SHA}" && "${ACTIVE}" == "active" ]] || { echo "[check] 通道或服务异常" >&2; exit 1; }
    echo "[check] 通道可用"
    exit 0
fi

if [[ "${DRY_RUN}" -eq 1 ]]; then
    echo "[plan] 本地二进制 ${BIN:-<无>} sha256=${BIN_SHA:-?} bytes=${BIN_BYTES}"
    echo "[plan] （dry-run，不执行以下命令）"
    [[ -n "${BIN}" ]] && echo "  1) sshpass scp ${BIN} → root@${HOST}:${REMOTE_BIN}.new"
    echo "  2) ssh ${HOST}: cp -a ${REMOTE_BIN} ${BACKUP} 2>/dev/null; mv ${REMOTE_BIN}.new ${REMOTE_BIN}"
    echo "  3) ssh ${HOST}: systemctl restart landscape && sleep 3"
    echo "  4) ssh ${HOST}: sha256sum ${REMOTE_BIN}（期望 ${BIN_SHA:-?}）"
    echo "  5) ssh ${HOST}: curl -sk https://127.0.0.1:6443/api/version（期望 git 含 ${GIT_SHA}）"
    [[ -n "${WEB}" ]] && echo "  6) sshpass scp -r ${WEB} → root@${HOST}:${HOME_DIR}/static"
    exit 0
fi

export SSHPASS="${PASS}"
echo "[deploy] 上传二进制 ${BIN_BYTES} B → ${HOST}:${REMOTE_BIN}"
sshpass -e scp ${SSH_OPTS} "${BIN}" "root@${HOST}:${REMOTE_BIN}.new" || { echo "[deploy] scp 失败" >&2; exit 1; }

echo "[deploy] 备份旧二进制到 ${BACKUP} 并替换"
remote "set -e; cp -a ${REMOTE_BIN} ${BACKUP} 2>/dev/null || true; mv ${REMOTE_BIN}.new ${REMOTE_BIN}; chmod +x ${REMOTE_BIN}" \
    || { echo "[deploy] 替换失败（旧文件已备份：${BACKUP}）" >&2; exit 1; }

echo "[deploy] 重启服务"
remote "systemctl restart landscape && sleep 3 && systemctl is-active landscape" \
    || { echo "[deploy] 服务没起来，回滚：cp -a ${BACKUP} ${REMOTE_BIN} && systemctl restart landscape" >&2
         remote "cp -a ${BACKUP} ${REMOTE_BIN} && systemctl restart landscape" >&2; exit 1; }

RUNNING_SHA="$(remote "sha256sum ${REMOTE_BIN} | cut -d' ' -f1" | tr -d '\r')"
echo "[verify] 远端 sha256=${RUNNING_SHA:0:16}… 本地=${BIN_SHA:0:16}…"
if [[ "${RUNNING_SHA}" != "${BIN_SHA}" ]]; then
    echo "[verify] sha256 不一致，回滚" >&2
    remote "cp -a ${BACKUP} ${REMOTE_BIN} && systemctl restart landscape" >&2
    exit 1
fi

VERSION_JSON="$(remote "curl -sk https://127.0.0.1:6443/api/version" | tr -d '\r')"
REMOTE_GIT="$(printf '%s' "${VERSION_JSON}" | sed -n 's/.*"git":"\([^"]*\)".*/\1/p')"
echo "[verify] /api/version git=${REMOTE_GIT:-?} version=$(printf '%s' "${VERSION_JSON}" | sed -n 's/.*"version":"\([^"]*\)".*/\1/p')"
if [[ -z "${REMOTE_GIT}" ]]; then
    echo "[verify] 读不到 /api/version 的 git 字段，只靠 sha256 认定身份" >&2
elif [[ "${REMOTE_GIT}" == "unknown" ]]; then
    echo "[verify] 二进制自报 git=unknown（构建时未注入 LANDSCAPE_GIT_SHA），本次只靠 sha256 认定身份" >&2
elif [[ "${REMOTE_GIT}" != "${GIT_SHA}"* ]]; then
    echo "[verify] 二进制自报 git=${REMOTE_GIT} 与期望 ${GIT_SHA} 不一致" >&2
    exit 1
fi

WEB_SHA="-"
if [[ -n "${WEB}" ]]; then
    echo "[deploy] 上传前端 ${WEB}"
    TMP_TGZ="$(mktemp -t webXXXX.tgz)"
    ( cd "${WEB}" && tar -czf "${TMP_TGZ}" . ) || exit 1
    sshpass -e scp ${SSH_OPTS} "${TMP_TGZ}" "root@${HOST}:/tmp/landscape-web.tgz" || exit 1
    remote "set -e; rm -rf ${HOME_DIR}/static.prev; cp -a ${HOME_DIR}/static ${HOME_DIR}/static.prev 2>/dev/null || true; \
            rm -rf ${HOME_DIR}/static && mkdir -p ${HOME_DIR}/static && \
            tar -xzf /tmp/landscape-web.tgz -C ${HOME_DIR}/static && rm -f /tmp/landscape-web.tgz" || exit 1
    WEB_SHA="$(sha256sum "${WEB}/index.html" | cut -d' ' -f1)"
    REPORTED_WEB="$(printf '%s' "$(remote "curl -sk https://127.0.0.1:6443/api/version" | tr -d '\r')" | sed -n 's/.*"web_index_sha256":"\([^"]*\)".*/\1/p')"
    echo "[verify] web index=${WEB_SHA:0:16}… 远端=${REPORTED_WEB:0:16}…"
    if [[ "${REPORTED_WEB}" != "${WEB_SHA}" ]]; then
        echo "[verify] 前端校验失败，回滚 static" >&2
        remote "rm -rf ${HOME_DIR}/static && mv ${HOME_DIR}/static.prev ${HOME_DIR}/static" >&2
        exit 1
    fi
    remote "rm -rf ${HOME_DIR}/static.prev" >/dev/null 2>&1
    rm -f "${TMP_TGZ}"
fi

mkdir -p "$(dirname "${DEPLOY_LOG}")"
printf 'time=%s host=%s git=%s bin_bytes=%s bin_sha256=%s web_index_sha256=%s backup=%s %s\n' \
    "$(date -u +%Y-%m-%dT%H:%M:%SZ)" "${HOST}" "${GIT_SHA}" "${BIN_BYTES}" "${BIN_SHA}" "${WEB_SHA}" "${BACKUP}" "${CI_LINE}" \
    >> "${DEPLOY_LOG}"

echo "[done] 部署完成：远端 sha256 与 /api/version 都核对过；回滚点 ${BACKUP}"
echo "[done] 部署记录：${DEPLOY_LOG}"
