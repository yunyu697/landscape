/**
 * 设计基准构建：hig.template.html + design/icons/icons.gen.json -> hig.html + 四份快照
 * 运行：node design-baseline/build.mjs
 *
 * 生成后必须再格式化一遍，否则 `prettier --check` 报脏（HEAD 存的是格式化后的版本，
 * 本脚本输出没走 prettier）：
 *   npx --yes pnpm@10.15.1 dlx prettier@3.9.6 --write design-baseline
 */
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const webui = join(here, "..");
const template = readFileSync(join(here, "hig.template.html"), "utf8");
const { version, icons } = JSON.parse(
  readFileSync(join(webui, "design", "icons", "icons.gen.json"), "utf8"),
);

function inject(html) {
  return html.replace(/<!--ICON:([\w-]+)(?::([\w-]+))?-->/g, (_, name, cls) => {
    const body = icons[name];
    if (!body) throw new Error(`icon not found: ${name}`);
    return `<svg class="i${cls ? ` ${cls}` : ""}" viewBox="0 0 24 24" aria-hidden="true">${body}</svg>`;
  });
}

const page = inject(template).replace(
  "</head>",
  `<!-- icons: Lucide ${version} (ISC), 24 grid, 1.75 stroke -->\n</head>`,
);
writeFileSync(join(here, "hig.html"), page, "utf8");
console.log("[ok] hig.html");

for (const theme of ["light", "dark"]) {
  for (const width of [1440, 1100]) {
    const name = `hig-${theme}-${width}.html`;
    const out = page
      .replace('data-theme="light"', `data-theme="${theme}"`)
      .replace(
        'data-skin="hig"',
        `data-skin="hig" data-chrome="off" data-baseline="${theme}-${width}"`,
      )
      .replace(
        "<head>",
        `<head>\n<!-- 由 hig.template.html 生成，勿手改。视口 ${width}×900，配色 ${theme}。 -->`,
      );
    writeFileSync(join(here, name), out, "utf8");
    console.log(`[ok] ${name}`);
  }
}
