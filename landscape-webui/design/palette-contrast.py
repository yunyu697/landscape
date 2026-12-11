#!/usr/bin/env python
"""配色对比度门禁：直接读 src/theme/hig.ts 的 HIG_PALETTES，不抄常量。

用法（在 landscape-webui 目录下）：
    python design/palette-contrast.py          # 打印表格，未达标则退出码 1
    python design/palette-contrast.py --quiet   # 只报结论

阈值：正文/次要文字/强调文字/主按钮字 ≥ 4.5；选中底上的强调文字 ≥ 4.5（这一档取 palette 的
accentOnTint，定稿的 accent 压在 .10 青底上只有 4.23，故单独加深一档）；
text3 属占位与禁用态，只要求 ≥ 2.0 并单独标记。
"""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
THEME = ROOT / "src" / "theme" / "hig.ts"


def parse_palettes(text):
    out = {}
    for mode in ("light", "dark"):
        m = re.search(rf"\b{mode}: \{{(.*?)\n  \}},", text, re.S)
        if not m:
            raise SystemExit(f"未能在 {THEME} 里定位 {mode} 调色板")
        body = m.group(1)
        pairs = dict(re.findall(r'\n    (\w+): "([^"]+)",', body))
        out[mode] = pairs
    return out


def hex2rgb(h):
    h = h.lstrip("#")
    return tuple(int(h[i:i + 2], 16) for i in (0, 2, 4))


def parse_color(v):
    """返回 (rgb, alpha)；支持 #rrggbb 与 rgba(r,g,b,a)。"""
    v = v.strip()
    m = re.match(r"rgba?\(([^)]+)\)", v)
    if m:
        parts = [float(p) for p in m.group(1).split(",")]
        return tuple(round(p) for p in parts[:3]), parts[3]
    return hex2rgb(v), 1.0


def blend(fg, alpha, bg):
    return tuple(round(alpha * f + (1 - alpha) * b) for f, b in zip(fg, bg))


def lin(c):
    c = c / 255
    return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4


def lum(rgb):
    r, g, b = (lin(x) for x in rgb)
    return 0.2126 * r + 0.7152 * g + 0.0722 * b


def ratio(a, b):
    la, lb = sorted((lum(a), lum(b)), reverse=True)
    return round((la + 0.05) / (lb + 0.05), 2)


def over(v, bg_rgb):
    rgb, a = parse_color(v)
    return blend(rgb, a, bg_rgb) if a < 1 else rgb


def main():
    quiet = "--quiet" in sys.argv
    pal = parse_palettes(THEME.read_text(encoding="utf-8"))
    rows = []
    failures = []

    for mode in ("light", "dark"):
        p = pal[mode]
        content = hex2rgb(p["content"])
        card = hex2rgb(p["card"])
        accent = hex2rgb(p["accent"])
        accent_on_tint = hex2rgb(p["accentOnTint"])
        on_accent = hex2rgb(p["onAccent"])
        selected = over(p["selected"], content)

        checks = [
            ("强调色 on content", accent, content, 4.5),
            ("强调色 on card", accent, card, 4.5),
            ("强调色(选中底专用) on selected", accent_on_tint, selected, 4.5),
            ("onAccent on 强调底", on_accent, accent, 4.5),
            ("text on content", over(p["text"], content), content, 4.5),
            ("text2 on content", over(p["text2"], content), content, 4.5),
            ("text3 on content（辅助）", over(p["text3"], content), content, 2.0),
            ("ok on content", hex2rgb(p["ok"]), content, 4.5),
            ("warn on content", hex2rgb(p["warn"]), content, 4.5),
            ("err on content", hex2rgb(p["err"]), content, 4.5),
        ]
        for name, fg, bg, floor in checks:
            r = ratio(fg, bg)
            ok = r >= floor
            rows.append((mode, name, r, floor, ok))
            if not ok:
                failures.append(f"{mode} {name} = {r} < {floor}")

    if not quiet:
        print(f"来源：{THEME.relative_to(ROOT)}")
        print(f"{'模式':<6}{'组合':<26}{'实测':>7}{'阈值':>7}   结论")
        for mode, name, r, floor, ok in rows:
            print(f"{mode:<6}{name:<26}{r:>7}{floor:>7}   {'PASS' if ok else 'FAIL'}")

    if failures:
        print("未达标：")
        for f in failures:
            print("  - " + f)
        return 1
    print(f"结论：{len(rows)} 项对比度全部达标")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
