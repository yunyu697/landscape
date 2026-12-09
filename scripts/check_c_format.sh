#!/usr/bin/env bash
#
# Check that the eBPF C sources match .clang-format, using the exact clang-format
# version CI pins (19.1.7). Exists because DT-532: the CI job `c-format-check`
# had been red for several pushes while local runs looked clean, simply because
# no clang-format binary was installed on the dev box.
#
# Usage:
#   scripts/check_c_format.sh              # check all bpf sources
#   scripts/check_c_format.sh <file>...    # check specific files
#
# Why the temp copy: this repo is developed on Windows, where the working tree
# is CRLF. clang-format emits LF, so running it on the raw file makes the whole
# file look "unformatted" and hides the real violation. Files are normalised
# before checking.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

# Git Bash on Windows has no python3 to unpack the pinned wheel, so hand the
# whole check over to WSL (same tree via /mnt/c). File args are dropped there:
# checking all 150 bpf files takes a couple of seconds anyway.
case "$(uname -s)" in
    MINGW*|MSYS*|CYGWIN*)
        if command -v wsl.exe >/dev/null 2>&1 || command -v wsl >/dev/null 2>&1; then
            WSL_BIN="$(command -v wsl.exe || command -v wsl)"
            WIN_ROOT="$(cygpath -w "${ROOT}" 2>/dev/null || echo "${ROOT}")"
            WSL_ROOT="$("${WSL_BIN}" wslpath -a -u "${WIN_ROOT}" | tr -d '\r')"
            exec "${WSL_BIN}" bash -lc "cd \"${WSL_ROOT}\" && bash scripts/check_c_format.sh"
        fi
        echo "✗ Windows 下没有 WSL，无法跑同版本 clang-format（DT-532）" >&2
        echo "  装好 WSL 后重试，或在 WSL 里手动执行 scripts/check_c_format.sh" >&2
        exit 2
        ;;
esac

BPF_DIR="${ROOT}/landscape-ebpf/src/bpf"
PINNED="19.1.7"
CACHE_DIR="${ROOT}/.cache/tooling"
BIN="${CACHE_DIR}/clang-format-${PINNED}/bin/clang-format"
WHEEL_URL="https://files.pythonhosted.org/packages/3c/e7/0e526915a3a4a23100cc721c24226a192fa0385d394019d06920dc83fe6c/clang_format-19.1.7-py2.py3-none-manylinux_2_17_x86_64.manylinux2014_x86_64.whl"

resolve_formatter() {
    if [[ -n "${CLANG_FORMAT:-}" ]]; then
        echo "${CLANG_FORMAT}"
        return
    fi
    if [[ -x "${BIN}" ]]; then
        echo "${BIN}"
        return
    fi
    for candidate in clang-format-19 clang-format; do
        if command -v "${candidate}" >/dev/null 2>&1; then
            echo "$(command -v "${candidate}")"
            return
        fi
    done
    install_pinned
    echo "${BIN}"
}

install_pinned() {
    if [[ "$(uname -s)" != "Linux" ]]; then
        echo "✗ 没有可用的 clang-format，且当前不是 Linux，无法自动装 ${PINNED}" >&2
        echo "  请设置 CLANG_FORMAT=<path> 指向 clang-format ${PINNED}（版本必须一致）" >&2
        return 1
    fi
    tmp="$(mktemp -d)"
    echo "… 下载 clang-format ${PINNED} 到 ${CACHE_DIR}" >&2
    curl -sSL -o "${tmp}/cf.whl" "${WHEEL_URL}"
    python3 - "${tmp}/cf.whl" "${CACHE_DIR}/clang-format-${PINNED}" <<'PY'
import sys, zipfile, os, stat
wheel, dest = sys.argv[1], sys.argv[2]
with zipfile.ZipFile(wheel) as zf:
    for name in zf.namelist():
        if name.endswith("bin/clang-format"):
            target = os.path.join(dest, "bin", "clang-format")
            os.makedirs(os.path.dirname(target), exist_ok=True)
            with open(target, "wb") as fh:
                fh.write(zf.read(name))
            os.chmod(target, os.stat(target).st_mode | stat.S_IEXEC)
            break
    else:
        raise SystemExit("wheel 里没有 bin/clang-format")
PY
    rm -rf "${tmp}"
}

CF="$(resolve_formatter)"
CF_VERSION="$("${CF}" --version)"
if [[ "${CF_VERSION}" != *"${PINNED}"* ]]; then
    echo "✗ clang-format 版本不是 ${PINNED}：${CF_VERSION}" >&2
    echo "  CI 用的就是这个版本，版本不一致会得出不同的换行/对齐结论。" >&2
    exit 2
fi

if [[ $# -gt 0 ]]; then
    FILES=("$@")
else
    mapfile -d '' FILES < <(find "${BPF_DIR}" -type f \( -name '*.c' -o -name '*.h' \) ! -name 'vmlinux.h' -print0)
fi

WORK="$(mktemp -d)"
trap 'rm -rf "${WORK}"' EXIT

fail=0
for f in "${FILES[@]}"; do
    rel="${f#"${ROOT}/"}"
    dest="${WORK}/${rel}"
    mkdir -p "$(dirname "${dest}")"
    sed 's/\r$//' "${f}" > "${dest}"
    if ! out="$("${CF}" --dry-run --Werror --style="file:${ROOT}/.clang-format" --assume-filename="${rel}" "${dest}" 2>&1)"; then
        printf '%s\n' "${out}" | sed "s|${dest}|${rel}|g"
        fail=1
    fi
done

if [[ "${fail}" -ne 0 ]]; then
    echo "✗ C 格式不通过（clang-format ${PINNED}）。修法：用同版本执行" >&2
    echo "  ${CF} -i <file>，或按 .clang-format 的 SpacesBeforeTrailingComments: 2 等规则手改。" >&2
    exit 1
fi

echo "✓ C 格式通过（clang-format ${PINNED}，${#FILES[@]} 个文件）"
