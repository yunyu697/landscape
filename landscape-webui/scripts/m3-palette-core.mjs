/**
 * M3 配色生成器 —— 数值来自 Google 官方算法，不手写色值。
 *
 * 来源：@material/material-color-utilities 0.4.0
 *   https://github.com/material-foundation/material-color-utilities
 *   https://www.npmjs.com/package/@material/material-color-utilities
 * 角色模型：MaterialDynamicColors（Material Theme Builder 用的同一套角色 / 同一色调映射）
 * 配色变体：SchemeTonalSpot（M3 默认 “Content” 变体），contrastLevel = 0（标准对比度）
 *
 * 为什么预生成而不在运行时算：
 *   配色种子固定为五套，生成结果需要可评审、可 diff、可进设计合同；运行时不引入算法依赖。
 *
 * 复现：
 *   npm i --no-save @material/material-color-utilities@0.4.0
 *   node scripts/gen-m3-palette.mjs
 * 产物：
 *   src/theme/m3-palette.gen.ts   应用读取的调色板
 *   design/m3-palette.gen.json    设计合同 / 对比度门禁读取的同一份数据
 *
 * M3 没有 success 角色（规范未覆盖），success 沿用项目语义色并登记在
 * design/kit-registry.md 的偏离表里，不从相邻角色类推。
 */
import { writeFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import {
  Hct,
  MaterialDynamicColors,
  SchemeTonalSpot,
  argbFromHex,
  hexFromArgb,
} from "@material/material-color-utilities";

const here = dirname(fileURLToPath(import.meta.url));
const webui = resolve(here, "..");

/** 五套配色的种子色：取各自当前主色，保证换算法不改色相族。 */
const SEEDS = [
  { id: "blue", name: "航道蓝", seed: "#316483" },
  { id: "pine", name: "松绿", seed: "#296A55" },
  { id: "indigo", name: "靛青", seed: "#535C8C" },
  { id: "amber", name: "琥珀", seed: "#8A5100" },
  { id: "violet", name: "紫罗兰", seed: "#6750A4" },
];

/** M3 无 success 角色，沿用项目语义色（偏离表 DEVIATION-M3-01）。 */
const SUCCESS = {
  light: "#1F6B3A",
  dark: "#7FD79A",
};

const ROLES = {
  primary: MaterialDynamicColors.primary,
  onPrimary: MaterialDynamicColors.onPrimary,
  primaryContainer: MaterialDynamicColors.primaryContainer,
  onPrimaryContainer: MaterialDynamicColors.onPrimaryContainer,
  secondaryContainer: MaterialDynamicColors.secondaryContainer,
  onSecondaryContainer: MaterialDynamicColors.onSecondaryContainer,
  surface: MaterialDynamicColors.surface,
  surfaceLow: MaterialDynamicColors.surfaceContainerLow,
  surfaceLowest: MaterialDynamicColors.surfaceContainerLowest,
  surfaceContainer: MaterialDynamicColors.surfaceContainer,
  surfaceHigh: MaterialDynamicColors.surfaceContainerHigh,
  surfaceHighest: MaterialDynamicColors.surfaceContainerHighest,
  onSurface: MaterialDynamicColors.onSurface,
  onSurfaceVariant: MaterialDynamicColors.onSurfaceVariant,
  outlineVariant: MaterialDynamicColors.outlineVariant,
  error: MaterialDynamicColors.error,
};

function paletteFor(seedHex, dark) {
  const scheme = new SchemeTonalSpot(Hct.fromInt(argbFromHex(seedHex)), dark, 0);
  const out = {};
  for (const [key, role] of Object.entries(ROLES)) {
    out[key] = hexFromArgb(role.getArgb(scheme)).toUpperCase();
  }
  out.success = SUCCESS[dark ? "dark" : "light"];
  return out;
}

const data = {};
for (const s of SEEDS) {
  data[s.id] = {
    name: s.name,
    seed: s.seed,
    light: paletteFor(s.seed, false),
    dark: paletteFor(s.seed, true),
  };
}

const tsBody = `// 由 scripts/gen-m3-palette.mjs 生成，请勿手改。
// 算法：@material/material-color-utilities 0.4.0 · MaterialDynamicColors · SchemeTonalSpot · contrastLevel 0
// 种子即各配色主色；success 为项目语义色（M3 规范未覆盖，见 design/kit-registry.md 偏离 DEVIATION-M3-01）。
import type { M3Palette } from "./m3";

export interface M3SchemePalette {
  name: string;
  seed: string;
  light: M3Palette;
  dark: M3Palette;
}

export const M3_PALETTES = ${JSON.stringify(
  Object.fromEntries(
    Object.entries(data).map(([id, v]) => [
      id,
      {
        name: v.name,
        seed: v.seed,
        light: { dark: false, ...v.light },
        dark: { dark: true, ...v.dark },
      },
    ]),
  ),
  null,
  2,
)} satisfies Record<string, M3SchemePalette>;
`;

writeFileSync(resolve(webui, "src/theme/m3-palette.gen.ts"), tsBody, "utf8");
writeFileSync(
  resolve(webui, "design/m3-palette.gen.json"),
  JSON.stringify(
    {
      generator: "@material/material-color-utilities@0.4.0",
      roles: "MaterialDynamicColors",
      variant: "SchemeTonalSpot",
      contrastLevel: 0,
      schemes: data,
    },
    null,
    2,
  ) + "\n",
  "utf8",
);

for (const [id, v] of Object.entries(data)) {
  console.log(id.padEnd(7), "light primary", v.light.primary, "· surface", v.light.surface, "| dark primary", v.dark.primary);
}
console.log("written: src/theme/m3-palette.gen.ts, design/m3-palette.gen.json");
