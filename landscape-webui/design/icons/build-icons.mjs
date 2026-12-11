/**
 * 图标登记表构建：读 vendored 的 lucide SVG（design/icons/lucide-<ver>/），
 * 按 ROLE 映射生成 icons.gen.json。不联网，改图标只改 ROLE 或换版本目录。
 * 运行：node design/icons/build-icons.mjs
 */
import { readFileSync, writeFileSync, readdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const VERSION = "1.87.0";
const dir = join(here, `lucide-${VERSION}`);

/** 角色 → Lucide 名。改这里就是换图标；不要在 HTML 里手画 path。 */
const ROLE = {
  dashboard: "gauge",
  flow: "route",
  devices: "laptop",
  network: "router",
  firewall: "shield",
  dns: "globe",
  geo: "earth",
  domains: "badge-check",
  gateway: "network",
  docker: "container",
  apps: "layout-grid",
  metrics: "activity",
  settings: "settings",
  about: "info",
  "chevron-left": "chevron-left",
  "chevron-right": "chevron-right",
  // 顶栏与控制层（2026-12-05 统一到 Lucide，替换 @vicons/material）
  refresh: "refresh-cw",
  pause: "pause",
  eye: "eye",
  "eye-off": "eye-off",
  sun: "sun",
  moon: "moon",
  monitor: "monitor",
  terminal: "terminal",
  logout: "log-out",
  // 错误页（2026-12-05）：统一线性图标，替换 n-result 的琥珀圆/emoji
  warning: "triangle-alert",
  error: "circle-x",
  "not-found": "search-x",
  // 侧栏分组（2026-12-11）：按 ostium-ia.html 原型 d 档的 ic 语义补齐，
  // 子项不再是圆点，全部走 16px 线性图标。
  split: "split",
  exit: "log-out",
  plug: "plug",
  ip: "waypoints",
  nat: "arrow-left-right",
  block: "ban",
  server: "server",
  acme: "key-round",
  layers: "layers",
  prefix: "git-branch",
  // 侧栏占位入口（2026-12-11）：应用接线 / 切换记录暂无页面，先占位，
  // 切换记录用 clock 表达「按时间倒序的切换流水」。
  clock: "clock",
};

function inner(name) {
  const file = join(dir, `${name}.svg`);
  const raw = readFileSync(file, "utf8");
  if (!raw.includes('viewBox="0 0 24 24"')) {
    throw new Error(`${name}: not a 24-grid lucide icon`);
  }
  return raw
    .slice(raw.indexOf(">", raw.indexOf("<svg")) + 1, raw.lastIndexOf("</svg>"))
    .trim()
    .replace(/\s*\n\s*/g, " ")
    .replace(/\s{2,}/g, " ");
}

const icons = {};
for (const [role, name] of Object.entries(ROLE)) icons[role] = inner(name);

writeFileSync(
  join(here, "icons.gen.json"),
  JSON.stringify(
    {
      set: "Lucide",
      version: VERSION,
      license: "ISC",
      source: `https://cdn.jsdelivr.net/npm/lucide-static@${VERSION}/icons/`,
      grid: 24,
      stroke: 2,
      display: 16,
      roles: ROLE,
      icons,
    },
    null,
    2,
  ),
  "utf8",
);
console.log(
  `[ok] icons.gen.json (${Object.keys(icons).length} roles, vendored svg ${readdirSync(dir).length})`,
);
