/**
 * M3 配色对比度门禁：读 `design/m3-palette.gen.json`（生成器产物），逐配色 × 明暗 × 配对算 WCAG 比值。
 * 用途：色值来自官方算法之后，仍要证明「落在实际底上」可读（DPP-1.0 §6 验收 + 项目令牌一致性）。
 * 退出码：任一配对低于阈值即 1。
 *
 * 用法：node scripts/check-m3-contrast.mjs [--verbose]
 */
import { readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const file = resolve(here, "../design/m3-palette.gen.json");
const { schemes } = JSON.parse(readFileSync(file, "utf8"));
const verbose = process.argv.includes("--verbose");

function luminance(hex) {
  const v = hex.replace("#", "");
  const [r, g, b] = [0, 2, 4].map((i) => parseInt(v.slice(i, i + 2), 16) / 255);
  const lin = (c) => (c <= 0.03928 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4));
  return 0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b);
}

function contrast(a, b) {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
}

/** 前景 / 背景 / 阈值。底必须是它实际落的那一层，不按名字猜。 */
const PAIRS = [
  ["onSurface", "surface", 7, "正文在页面底"],
  ["onSurface", "surfaceLow", 7, "正文在 app 底"],
  ["onSurface", "surfaceLowest", 7, "正文在卡片"],
  ["onSurface", "surfaceContainer", 7, "正文在弹窗/容器"],
  ["onSurfaceVariant", "surface", 4.5, "次要文字在页面"],
  ["onSurfaceVariant", "surfaceLow", 4.5, "次要文字在 app 底"],
  ["onSurfaceVariant", "surfaceLowest", 4.5, "次要文字在卡片"],
  ["onSurfaceVariant", "surfaceContainer", 4.5, "次要文字在容器"],
  ["primary", "surface", 4.5, "主色作文字/图标在页面"],
  ["primary", "surfaceLowest", 4.5, "主色作文字/图标在卡片"],
  ["onPrimary", "primary", 4.5, "填充按钮文字"],
  ["onPrimaryContainer", "primaryContainer", 4.5, "色调容器文字"],
  ["onSecondaryContainer", "secondaryContainer", 4.5, "选中项文字"],
  ["error", "surface", 4.5, "错误文字在页面"],
  ["error", "surfaceLowest", 4.5, "错误文字在卡片"],
  ["success", "surface", 4.5, "成功文字在页面（项目语义色）"],
  ["success", "surfaceLowest", 4.5, "成功文字在卡片（项目语义色）"],
];

let total = 0;
let failed = 0;
const rows = [];
for (const [id, s] of Object.entries(schemes)) {
  for (const mode of ["light", "dark"]) {
    const p = s[mode];
    for (const [fg, bg, min, label] of PAIRS) {
      if (!p[fg] || !p[bg]) continue;
      const ratio = contrast(p[fg], p[bg]);
      total += 1;
      const ok = ratio >= min;
      if (!ok) failed += 1;
      rows.push({ id, mode, fg, bg, ratio, min, ok, label, fgHex: p[fg], bgHex: p[bg] });
    }
  }
}

if (verbose) {
  for (const r of rows) {
    console.log(
      `${r.id.padEnd(7)} ${r.mode.padEnd(5)} ${r.fg}/${r.bg}`.padEnd(48) +
        `${r.ratio.toFixed(2)}:1 (>=${r.min}) ${r.ok ? "ok" : "FAIL"}  ${r.label}`,
    );
  }
}

const byGroup = {};
for (const r of rows) {
  const key = `${r.id}/${r.mode}`;
  byGroup[key] = byGroup[key] || { n: 0, bad: 0, min: 99 };
  byGroup[key].n += 1;
  byGroup[key].min = Math.min(byGroup[key].min, r.ratio);
  if (!r.ok) byGroup[key].bad += 1;
}
console.log("\n配色        模式   配对  最低比值  未达标");
for (const [key, g] of Object.entries(byGroup)) {
  const [id, mode] = key.split("/");
  console.log(`${id.padEnd(10)}${mode.padEnd(7)}${String(g.n).padEnd(5)}${g.min.toFixed(2).padEnd(10)}${g.bad}`);
}
console.log(`\n合计 ${total} 组，未达标 ${failed} 组`);
process.exit(failed === 0 ? 0 : 1);
