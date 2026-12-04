/**
 * 由 design-baseline/hig.html 生成四份设计基准快照。
 * 运行：node design-baseline/build.mjs
 * 依赖：无（纯 Node 内置模块）
 */
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const src = readFileSync(join(here, "hig.html"), "utf8");

const views = [1440, 1100];
const themes = ["light", "dark"];

for (const theme of themes) {
  for (const width of views) {
    const name = `hig-${theme}-${width}.html`;
    let out = src
      .replace('data-theme="light"', `data-theme="${theme}"`)
      .replace(
        "<head>",
        `<head>\n<!-- 由 hig.html 生成，勿手改。基准视口 ${width}×900，配色 ${theme}。 -->`,
      )
      .replace("<html ", `<html data-baseline="${theme}-${width}" `);
    // 快照不带预览开关，避免截图混入控件
    out = out.replace('data-skin="hig"', 'data-skin="hig" data-chrome="off"');
    writeFileSync(join(here, name), out, "utf8");
    console.log(`[ok] ${name}`);
  }
}
