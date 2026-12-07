/**
 * design/icons/icons.gen.json -> src/icons/lucide.gen.ts
 * 图标唯一来源是登记表，前端不写死 path。
 * 运行：node scripts/gen-lucide-icons.mjs
 */
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const src = JSON.parse(
  readFileSync(join(here, "..", "design", "icons", "icons.gen.json"), "utf8"),
);

const entries = Object.entries(src.icons)
  .map(
    ([role, body]) =>
      `  ${/^[A-Za-z_$][\w$]*$/.test(role) ? role : JSON.stringify(role)}: \`${body}\`,`,
  )
  .join("\n");

const out = `// 自动生成，勿手改。源：design/icons/icons.gen.json
// 图标集 ${src.set} ${src.version}（${src.license}），${src.grid} 网格，描边 ${src.stroke} @ ${src.display}px
export const ICON_SET = ${JSON.stringify({ set: src.set, version: src.version, grid: src.grid, stroke: src.stroke, size: src.display })};

export const ICONS = {
${entries}
} as const;

export type IconRole = keyof typeof ICONS;
`;

writeFileSync(join(here, "..", "src", "icons", "lucide.gen.ts"), out, "utf8");
console.log(
  `[ok] src/icons/lucide.gen.ts (${Object.keys(src.icons).length} roles)`,
);
