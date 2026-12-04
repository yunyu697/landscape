/**
 * 运行 M3 配色生成器。
 *
 * 官方库 @material/material-color-utilities 是给打包器产出的 ESM（内部相对导入不带扩展名），
 * 直接用 node 跑会 ERR_MODULE_NOT_FOUND；这里借 Vite 的 SSR 加载器 + noExternal 处理它，
 * 避免为了生成一份静态色表去改动运行时依赖或 lockfile。
 *
 * 用法：node scripts/gen-m3-palette.mjs   （或 npm run gen:m3）
 */
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { createServer } from "vite";

const here = dirname(fileURLToPath(import.meta.url));
const webui = resolve(here, "..");

const server = await createServer({
  configFile: false,
  root: webui,
  logLevel: "warn",
  server: { middlewareMode: true },
  ssr: { noExternal: [/@material\/material-color-utilities/] },
});

try {
  await server.ssrLoadModule("/scripts/m3-palette-core.mjs");
} finally {
  await server.close();
}
