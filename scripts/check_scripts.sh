#!/usr/bin/env bash
#
# 检查 scripts/*.sh：语法（bash -n）+ 真实缺陷（shellcheck -S warning）。
#
# 为什么要有：`set -u` 下拼错变量名（web_hotswap.sh 的 `${orph}`）会让远端脚本
# 直接 `unbound variable` 退出，而这类错在 `bash -n` 里是合法语法、跑起来才炸。
# 2026-12-10 之前 24 个脚本一个静态检查都没有，靠人肉撞见。
#
# 口径：只查仓库内 scripts/ 下的脚本，不含 .githooks（那是钩子，行为另测）。
# 退出码 0 = 全绿；1 = 有违规（脚本自己会逐条打印，不汇总成一句"失败"）。
set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${ROOT}" || exit 1

fail=0
mapfile -t files < <(find scripts -maxdepth 1 -name '*.sh' -type f | sort)
if [[ "${#files[@]}" -eq 0 ]]; then
    echo "scripts 下没有 .sh，跳过" >&2
    exit 0
fi

echo "bash -n：${#files[@]} 个脚本"
for f in "${files[@]}"; do
    if ! out="$(bash -n "${f}" 2>&1)"; then
        echo "SYNTAX  ${f}"
        printf '%s\n' "${out}"
        fail=1
    fi
done

if ! command -v shellcheck >/dev/null 2>&1; then
    echo "没有 shellcheck：只跑了 bash -n（装上才查真实缺陷）" >&2
    exit 1
fi

echo "shellcheck -S warning"
if ! shellcheck -S warning -f gcc "${files[@]}"; then
    fail=1
fi

if [[ "${fail}" -ne 0 ]]; then
    echo "结论: 脚本静态检查有违规" >&2
    exit 1
fi
echo "结论: ${#files[@]} 个脚本语法与 shellcheck 全绿"
