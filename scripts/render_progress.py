#!/usr/bin/env python3
"""把 docs/design/PROGRESS.md 渲染成一份自包含的 PROGRESS.html。

为什么不用现成的 markdown 库：构建机（WSL）里没有 pip / node，装依赖需要联网，
而这份文档长期是「单一进度页」，生成器必须是零依赖、谁都能跑。所以只支持本仓库
实际用到的子集：标题、引用块、表格、有序/无序列表、行内代码、粗体、链接、代码块。

用法（在仓库根目录）：
    python3 scripts/render_progress.py            # 写 docs/design/PROGRESS.html
    python3 scripts/render_progress.py --check    # 只在 HTML 落后于 md 时报错，供门禁用
"""

from __future__ import annotations

import argparse
import hashlib
import html
import re
import sys
from datetime import datetime
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SRC = ROOT / "docs" / "design" / "PROGRESS.md"
OUT = ROOT / "docs" / "design" / "PROGRESS.html"

# 生成物头部写一行来源指纹，方便一眼看出 HTML 是不是从当前 md 渲染的。
FINGERPRINT_RE = re.compile(r"<!-- progress-md-sha256:([0-9a-f]{64}) -->")

CSS = """
:root {
  --bg: #ffffff;
  --fg: #1d232b;
  --muted: #6b7481;
  --line: #e3e7ec;
  --soft: #f6f8fa;
  --accent: #2c6e5f;
}
* { box-sizing: border-box; }
body {
  margin: 0;
  background: var(--bg);
  color: var(--fg);
  font: 16px/1.75 "Segoe UI", "Microsoft YaHei", "PingFang SC", system-ui, sans-serif;
}
.page { max-width: 1080px; margin: 0 auto; padding: 40px 28px 96px; }
.bar {
  position: sticky; top: 0; z-index: 10;
  display: flex; align-items: center; gap: 16px;
  padding: 12px 28px; margin: 0 -28px 28px;
  background: rgba(255,255,255,.92);
  backdrop-filter: blur(8px);
  border-bottom: 1px solid var(--line);
  font-size: 13px; color: var(--muted);
}
.bar strong { color: var(--fg); font-size: 15px; font-weight: 600; }
.bar .spacer { flex: 1; }
h1 { font-size: 28px; line-height: 1.3; margin: 8px 0 20px; font-weight: 650; }
h2 {
  font-size: 20px; margin: 44px 0 14px; padding-bottom: 8px;
  border-bottom: 1px solid var(--line); font-weight: 620;
}
h3 { font-size: 17px; margin: 28px 0 10px; font-weight: 600; }
p { margin: 12px 0; }
blockquote {
  margin: 18px 0; padding: 14px 18px;
  background: var(--soft); border-left: 3px solid var(--accent);
  border-radius: 0 6px 6px 0;
}
blockquote p { margin: 6px 0; color: #3d4653; }
ul, ol { margin: 12px 0; padding-left: 26px; }
li { margin: 6px 0; }
a { color: var(--accent); text-decoration: none; border-bottom: 1px solid rgba(44,110,95,.35); }
a:hover { border-bottom-color: var(--accent); }
code {
  font: 13.5px/1.5 "Cascadia Mono", "JetBrains Mono", Consolas, monospace;
  background: #f1f4f7; color: #274055; padding: 1.5px 5px; border-radius: 4px;
}
pre { background: var(--soft); padding: 14px 16px; border-radius: 8px; overflow-x: auto; }
pre code { background: none; padding: 0; }
.table-wrap { margin: 18px 0 24px; overflow-x: auto; border: 1px solid var(--line); border-radius: 8px; }
table { border-collapse: collapse; width: 100%; font-size: 14.5px; line-height: 1.65; }
th, td { padding: 10px 14px; border-bottom: 1px solid var(--line); text-align: left; vertical-align: top; }
th { background: var(--soft); font-weight: 600; white-space: nowrap; }
td { word-break: break-word; }
tr:last-child td { border-bottom: none; }
table.pd td:first-child, table.pd th:first-child { white-space: nowrap; }
.toc { margin: 20px 0 8px; padding: 14px 18px; background: var(--soft); border-radius: 8px; font-size: 14px; }
.toc b { display: block; margin-bottom: 6px; color: var(--muted); font-weight: 500; }
.toc a { display: inline-block; margin-right: 16px; }
@media (max-width: 640px) {
  .page { padding: 24px 16px 64px; }
  th, td { padding: 8px 10px; font-size: 13.5px; }
  h1 { font-size: 23px; }
}
"""


def anchor(text: str) -> str:
    plain = re.sub(r"`", "", text)
    plain = re.sub(r"[*_]", "", plain)
    slug = re.sub(r"[^\w\u4e00-\u9fff-]+", "-", plain.strip().lower())
    return slug.strip("-") or "section"


def fmt_inline(text: str) -> str:
    """行内格式：代码 > 粗体 > 链接，顺序固定，避免互相吞掉标记。"""
    parts = re.split(r"(`[^`]+`)", text)
    out = []
    for part in parts:
        if part.startswith("`") and part.endswith("`") and len(part) > 2:
            out.append("<code>" + html.escape(part[1:-1]) + "</code>")
            continue
        escaped = html.escape(part)
        # 链接：只处理 [text](url) 这种，url 里不允许出现空格或括号
        escaped = re.sub(
            r"\[([^\]]+)\]\(([^) ]+)\)",
            lambda m: f'<a href="{html.escape(m.group(2), quote=True)}">{m.group(1)}</a>',
            escaped,
        )
        escaped = re.sub(r"\*\*([^*]+)\*\*", r"<strong>\1</strong>", escaped)
        out.append(escaped)
    return "".join(out)


def split_row(line: str) -> list[str]:
    body = line.strip().strip("|")
    return [c.strip() for c in body.split("|")]


def is_separator(line: str) -> bool:
    cells = split_row(line)
    return bool(cells) and all(re.fullmatch(r":?-{2,}:?", c) for c in cells)


def render(md: str, src_sha: str) -> str:
    lines = md.split("\n")
    html_out: list[str] = []
    toc: list[tuple[str, str]] = []
    i = 0
    while i < len(lines):
        line = lines[i]
        stripped = line.strip()

        if not stripped:
            i += 1
            continue

        if stripped.startswith("```"):
            i += 1
            code: list[str] = []
            while i < len(lines) and not lines[i].strip().startswith("```"):
                code.append(lines[i])
                i += 1
            i += 1
            html_out.append("<pre><code>" + html.escape("\n".join(code)) + "</code></pre>")
            continue

        m = re.match(r"(#+)\s+(.*)", stripped)
        if m:
            level = len(m.group(1))
            text = m.group(2)
            aid = anchor(text)
            if level == 1:
                html_out.append(f'<h1 id="{aid}">{fmt_inline(text)}</h1>')
            elif level == 2:
                toc.append((aid, re.sub(r"[*`]", "", text)))
                html_out.append(f'<h2 id="{aid}">{fmt_inline(text)}</h2>')
            else:
                html_out.append(f"<h{level}>{fmt_inline(text)}</h{level}>")
            i += 1
            continue

        if stripped.startswith(">"):
            quote: list[str] = []
            while i < len(lines) and lines[i].strip().startswith(">"):
                quote.append(lines[i].strip()[1:].strip())
                i += 1
            body = "".join(
                ("<p>" + fmt_inline(q) + "</p>") if q else "" for q in quote
            )
            html_out.append("<blockquote>" + body + "</blockquote>")
            continue

        # 表格：本行是 | a | b |，下一行是分隔行
        if stripped.startswith("|") and i + 1 < len(lines) and is_separator(lines[i + 1]):
            header = split_row(stripped)
            i += 2
            rows: list[list[str]] = []
            while i < len(lines) and lines[i].strip().startswith("|"):
                rows.append(split_row(lines[i]))
                i += 1
            cls = ' class="pd"' if header and header[0] in ("阶段", "#") else ""
            thead = "".join(f"<th>{fmt_inline(c)}</th>" for c in header)
            tbody = "".join(
                "<tr>" + "".join(f"<td>{fmt_inline(c)}</td>" for c in r) + "</tr>"
                for r in rows
            )
            html_out.append(
                f'<div class="table-wrap"><table{cls}><thead><tr>{thead}</tr></thead>'
                f"<tbody>{tbody}</tbody></table></div>"
            )
            continue

        if re.match(r"(?:-|\*)\s+", stripped):
            items: list[str] = []
            while i < len(lines) and re.match(r"(?:-|\*)\s+", lines[i].strip()):
                items.append(re.sub(r"(?:-|\*)\s+", "", lines[i].strip(), count=1))
                i += 1
            html_out.append("<ul>" + "".join(f"<li>{fmt_inline(t)}</li>" for t in items) + "</ul>")
            continue

        if re.match(r"\d+\.\s+", stripped):
            items = []
            while i < len(lines) and re.match(r"\d+\.\s+", lines[i].strip()):
                items.append(re.sub(r"\d+\.\s+", "", lines[i].strip(), count=1))
                i += 1
            html_out.append("<ol>" + "".join(f"<li>{fmt_inline(t)}</li>" for t in items) + "</ol>")
            continue

        # 普通段落：吃到空行或下一个块级标记为止
        para: list[str] = []
        while i < len(lines):
            s = lines[i].strip()
            if not s or s.startswith(("|", ">", "#", "```")) or re.match(r"(?:-|\*|\d+\.)\s+", s):
                break
            para.append(s)
            i += 1
        if para:
            html_out.append("<p>" + fmt_inline(" ".join(para)) + "</p>")

    nav = "".join(f'<a href="#{a}">{html.escape(t)}</a>' for a, t in toc)
    generated = datetime.now().strftime("%Y-%m-%d %H:%M")
    return f"""<!doctype html>
<html lang="zh-CN">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Landscape 总进度</title>
<!-- progress-md-sha256:{src_sha} -->
<style>{CSS}</style>
</head>
<body>
<div class="bar">
  <strong>Landscape 总进度</strong>
  <span>渲染自 docs/design/PROGRESS.md</span>
  <span class="spacer"></span>
  <span>生成于 {generated} · 源 md 指纹 {src_sha[:10]}</span>
</div>
<div class="page">
<div class="toc"><b>目录</b>{nav}</div>
{chr(10).join(html_out)}
</div>
</body>
</html>
"""


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--check", action="store_true", help="只在 HTML 落后于 md 时返回非零")
    args = ap.parse_args()

    if not SRC.exists():
        print(f"找不到 {SRC}", file=sys.stderr)
        return 2

    md = SRC.read_text(encoding="utf-8")
    src_sha = hashlib.sha256(md.encode("utf-8")).hexdigest()
    page = render(md, src_sha)

    if args.check:
        if not OUT.exists():
            print("PROGRESS.html 不存在，请先跑 scripts/render_progress.py", file=sys.stderr)
            return 1
        old = OUT.read_text(encoding="utf-8")
        m = FINGERPRINT_RE.search(old)
        if not m or m.group(1) != src_sha:
            print("PROGRESS.html 落后于 PROGRESS.md，请重跑 scripts/render_progress.py", file=sys.stderr)
            return 1
        print("PROGRESS.html 与 md 同步")
        return 0

    OUT.write_text(page, encoding="utf-8", newline="\n")
    print(f"写入 {OUT.relative_to(ROOT)}（源 {len(md)} 字符，sha256 {src_sha[:10]}）")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
