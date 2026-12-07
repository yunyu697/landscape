// 登录页背景：主题色派生的极简几何背景（canvas 2D，零依赖）
//
// 视觉依据 luci-theme-proton2025 的登录页（docs/login.png）。
// 它好看不是因为画了什么，而是因为处处克制：
//   · 元素极少：1440×900 只有 83 个点，半径 1.15~2.2 px，1920 下也就一百出头
//   · 连线极淡：只在 135 px 内相连，alpha 随距离线性衰减到 0，峰值 0.42
//   · 底子是一层三段对角渐变 + 一个 1.4 屏宽的中心辉光，整体明度差不到 6%
//   · 全画面只有一个色相，不出现第二个强调色
//   · 速度 0.16~0.48 px/帧，慢到近看才发现它在动
// 所以下面每个数值都是"往下压"的：少、淡、慢、单一色相。
// 配色全部从 --m3-* 现读，五套配色 × 亮暗都跟随，不需要预生成位图。
//
// 五种样式共用同一套压着的参数，可调项只有数量 / 速度 / 线条 / 辉光四档。

import { LOGIN_BG_DEFAULT, type LoginBgConfig } from "./loginBgPrefs";

export interface M3Lite {
  primary: string;
  primaryContainer: string;
  surface: string;
  surfaceLow: string;
  surfaceLowest: string;
  surfaceHigh: string;
  surfaceHighest: string;
}

const CSS_VARS: Record<keyof M3Lite, string> = {
  primary: "--m3-primary",
  primaryContainer: "--m3-primary-container",
  surface: "--m3-surface",
  surfaceLow: "--m3-surface-low",
  surfaceLowest: "--m3-surface-lowest",
  surfaceHigh: "--m3-surface-high",
  surfaceHighest: "--m3-surface-highest",
};

/** 从 root 上现读主题色。读不到（变量还没挂上）返回 null，调用方保留 CSS 底色即可。 */
export function readM3(win: Window = window): M3Lite | null {
  const cs = win.getComputedStyle(win.document.documentElement);
  const out = {} as M3Lite;
  for (const key of Object.keys(CSS_VARS) as (keyof M3Lite)[]) {
    const v = cs.getPropertyValue(CSS_VARS[key]).trim();
    if (!v) return null;
    out[key] = v;
  }
  return out;
}

// ---- 颜色 ---------------------------------------------------------------
type RGB = [number, number, number];

const clamp = (v: number, a: number, b: number) => Math.max(a, Math.min(b, v));

const parse = (hex: string): RGB => {
  const v = hex.replace("#", "").trim();
  if (v.length === 3) {
    return [0, 1, 2].map((i) => parseInt(v[i] + v[i], 16)) as RGB;
  }
  return [0, 2, 4].map((i) => parseInt(v.slice(i, i + 2), 16)) as RGB;
};
const mix = (a: RGB, b: RGB, t: number): RGB => [
  a[0] + (b[0] - a[0]) * t,
  a[1] + (b[1] - a[1]) * t,
  a[2] + (b[2] - a[2]) * t,
];
const lighten = (c: RGB, k: number): RGB => [
  c[0] + (255 - c[0]) * k,
  c[1] + (255 - c[1]) * k,
  c[2] + (255 - c[2]) * k,
];
const css = (rgb: RGB, a = 1) =>
  `rgba(${Math.round(clamp(rgb[0], 0, 255))},${Math.round(clamp(rgb[1], 0, 255))},${Math.round(clamp(rgb[2], 0, 255))},${clamp(a, 0, 1).toFixed(3)})`;

/** 保色相抬饱和，把 M3 primary 从"灰蓝"提到"有颜色的蓝"。明度收在中段。 */
function vivid(rgb: RGB, sMin: number, lAt: number): RGB {
  const r = rgb[0] / 255;
  const g = rgb[1] / 255;
  const b = rgb[2] / 255;
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  const l0 = (max + min) / 2;
  let h = 0;
  let s = 0;
  if (max !== min) {
    const d = max - min;
    s = l0 > 0.5 ? d / (2 - max - min) : d / (max + min);
    if (max === r) h = (g - b) / d + (g < b ? 6 : 0);
    else if (max === g) h = (b - r) / d + 2;
    else h = (r - g) / d + 4;
    h *= 60;
  }
  const S = Math.max(s, sMin);
  const L = clamp(lAt + (l0 - 0.5) * 0.18, 0.28, 0.7);
  const c = (1 - Math.abs(2 * L - 1)) * S;
  const hp = (((h % 360) + 360) % 360) / 60;
  const x = c * (1 - Math.abs((hp % 2) - 1));
  let rr = 0;
  let gg = 0;
  let bb = 0;
  if (hp < 1) [rr, gg, bb] = [c, x, 0];
  else if (hp < 2) [rr, gg, bb] = [x, c, 0];
  else if (hp < 3) [rr, gg, bb] = [0, c, x];
  else if (hp < 4) [rr, gg, bb] = [0, x, c];
  else if (hp < 5) [rr, gg, bb] = [x, 0, c];
  else [rr, gg, bb] = [c, 0, x];
  const m0 = L - c / 2;
  return [(rr + m0) * 255, (gg + m0) * 255, (bb + m0) * 255];
}

function mulberry32(a: number) {
  return function () {
    a |= 0;
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

// ---- 调色板 -------------------------------------------------------------
interface Pal {
  bg: [RGB, RGB, RGB];
  glow: RGB;
  link: RGB;
  dot: RGB;
  dotBright: RGB;
  /** 亮色底上同样的 alpha 看不出东西，整体抬一档 */
  mul: number;
}

function makePal(pal: M3Lite, dark: boolean): Pal {
  const p = parse(pal.primary);
  const sfc = parse(pal.surface);
  const sfcHigh = parse(pal.surfaceHigh);
  const accent = vivid(p, 0.6, dark ? 0.6 : 0.44);

  if (dark) {
    return {
      bg: [
        mix([8, 12, 20], accent, 0.13),
        mix([15, 29, 45], accent, 0.3),
        mix([4, 7, 13], accent, 0.08),
      ],
      glow: accent,
      link: accent,
      dot: lighten(accent, 0.26),
      dotBright: lighten(accent, 0.6),
      mul: 1,
    };
  }
  return {
    bg: [
      mix(sfc, [255, 255, 255], 0.32),
      mix(sfcHigh, accent, 0.05),
      mix(sfcHigh, accent, 0.12),
    ],
    glow: accent,
    link: accent,
    dot: lighten(mix(accent, [255, 255, 255], 0.1), 0.12),
    dotBright: lighten(accent, 0.45),
    mul: 1.2,
  };
}

// ---- 参数（proton2025 实测值打底，只按面积重算数量） --------------------
/** 点数 = 面积 / COUNT_MUL × density，上下限钳住；1440×900 → 65，1920×1080 → 104 */
const COUNT_MUL = 20000;
const N_MIN = 12;
const N_MAX = 260;
const DOT_R_MIN = 1.15;
const DOT_R_MAX = 2.2;
const SPEED_MIN = 0.16;
const SPEED_MAX = 0.48;
const LINK_DIST = 122;
const LINK_ALPHA = 0.42;
/** 点与点之间的最小间距，防聚集 */
const MIN_GAP = 104;
const DOT_ALPHA = 0.85;
const BRIGHT_RATIO = 0.12;
const GLOW_RADIUS_K = 0.72;
const GLOW_A = [0.2, 0.07, 0] as const;
const SEED = 20261202;

interface Pt {
  x: number;
  y: number;
  vx: number;
  vy: number;
  r: number;
  bright: boolean;
}

interface Blob {
  x: number;
  y: number;
  vx: number;
  vy: number;
  r: number;
  a: number;
}

// ---- 运行态（单例，重新绘制前先停掉上一帧循环） --------------------------
let rafId = 0;
let teardown: (() => void) | null = null;

export function stopLoginBackdrop() {
  if (rafId) cancelAnimationFrame(rafId);
  rafId = 0;
  if (teardown) {
    teardown();
    teardown = null;
  }
}

export function drawLoginBackdrop(
  canvas: HTMLCanvasElement,
  cfg: LoginBgConfig = LOGIN_BG_DEFAULT,
): boolean {
  const pal = readM3();
  if (!pal) return false;

  const dark = document.documentElement.dataset.theme === "dark";
  const P = makePal(pal, dark);
  const ctx = canvas.getContext("2d");
  if (!ctx) return false;

  stopLoginBackdrop();

  const mode = cfg.mode;
  const density = clamp(cfg.density, 0.3, 2);
  const speedK = clamp(cfg.speed, 0, 2);
  const linesK = clamp(cfg.lines, 0, 1.6);
  const glowK = clamp(cfg.glow, 0, 2);

  const rnd = mulberry32(SEED);
  let w = 0;
  let h = 0;
  let pts: Pt[] = [];
  let blobs: Blob[] = [];

  function layout() {
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    w = canvas.clientWidth || window.innerWidth;
    h = canvas.clientHeight || window.innerHeight;
    if (w < 2 || h < 2) return false;
    canvas.width = Math.round(w * dpr);
    canvas.height = Math.round(h * dpr);
    ctx!.setTransform(dpr, 0, 0, dpr, 0, 0);

    if (mode === "network" || mode === "constellation") {
      const tight = mode === "constellation";
      const base = (w * h) / (tight ? COUNT_MUL * 0.62 : COUNT_MUL);
      const n = clamp(Math.round(base * density), N_MIN, N_MAX);
      // 间距必须小于连线半径，否则点永远连不上，画面就只剩散点。
      // 星座样式点更多、连线更短，间距也要跟着收紧。
      const gap = tight ? 62 : MIN_GAP;
      const spd = (tight ? 0.5 : 1) * speedK;
      pts = [];
      // 拒绝采样：新点必须离已有点 gap 以上，否则重摇。
      // 纯随机会偶尔挤出一小簇，一簇就是一坨交叉线，整片就"脏"了。
      for (let i = 0; i < n; i++) {
        let x = 0;
        let y = 0;
        for (let k = 0; k < 40; k++) {
          x = rnd() * w;
          y = rnd() * h;
          let ok = true;
          for (const q of pts) {
            if (Math.abs(q.x - x) < gap && Math.abs(q.y - y) < gap) {
              if (Math.hypot(q.x - x, q.y - y) < gap) {
                ok = false;
                break;
              }
            }
          }
          if (ok) break;
        }
        const a = rnd() * Math.PI * 2;
        const s = (SPEED_MIN + rnd() * (SPEED_MAX - SPEED_MIN)) * spd;
        const rk = tight ? 0.72 : 1;
        pts.push({
          x,
          y,
          vx: Math.cos(a) * s,
          vy: Math.sin(a) * s,
          r: (DOT_R_MIN + rnd() * (DOT_R_MAX - DOT_R_MIN)) * rk,
          bright: rnd() < BRIGHT_RATIO,
        });
      }
    } else if (mode === "aurora") {
      const n = clamp(Math.round(3 * density), 1, 6);
      blobs = [];
      for (let i = 0; i < n; i++) {
        const a = rnd() * Math.PI * 2;
        blobs.push({
          x: rnd() * w,
          y: rnd() * h,
          vx: Math.cos(a) * 0.12 * speedK,
          vy: Math.sin(a) * 0.12 * speedK,
          r: Math.max(w, h) * (0.18 + rnd() * 0.1),
          a: 0.3 + rnd() * 0.08,
        });
      }
    }
    return true;
  }

  function background() {
    const g = ctx!.createLinearGradient(0, 0, w, h);
    g.addColorStop(0, css(P.bg[0]));
    g.addColorStop(0.45, css(P.bg[1]));
    g.addColorStop(1, css(P.bg[2]));
    ctx!.fillStyle = g;
    ctx!.fillRect(0, 0, w, h);

    // 中心辉光：全画面唯一稳定的"亮"，但峰值也在 20% 以下
    const cx = w * 0.5;
    const cy = h * 0.42;
    const glow = ctx!.createRadialGradient(
      cx,
      cy,
      0,
      cx,
      cy,
      Math.max(w, h) * GLOW_RADIUS_K,
    );
    glow.addColorStop(0, css(P.glow, GLOW_A[0] * P.mul * glowK));
    glow.addColorStop(0.45, css(P.glow, GLOW_A[1] * P.mul * glowK));
    glow.addColorStop(1, css(P.glow, GLOW_A[2]));
    ctx!.fillStyle = glow;
    ctx!.fillRect(0, 0, w, h);
  }

  function drawNetwork() {
    const tight = mode === "constellation";
    // 线条强度为 0 时不连线；否则略微拉长连接半径，让"更多线"是可见的
    const G = tight
      ? LINK_DIST * 0.82 * (0.75 + linesK * 0.25)
      : LINK_DIST * (0.75 + linesK * 0.25);
    const lineA = (tight ? 0.5 : LINK_ALPHA) * linesK * P.mul;
    // 排斥阈值必须跟着本样式的布局间距走：用 network 的间距去推星座的点，
    // 会把本来该连上的点推到连线半径之外，整片就只剩散点。
    const REPEL = (tight ? 62 : MIN_GAP) * 0.92;

    if (speedK > 0) {
      for (const p of pts) {
        p.x += p.vx;
        p.y += p.vy;
        if (p.x < -30) p.x = w + 30;
        else if (p.x > w + 30) p.x = -30;
        if (p.y < -30) p.y = h + 30;
        else if (p.y > h + 30) p.y = -30;
      }
    }

    background();

    // 连线：先画线，点压在上面，避免点被线切碎
    if (lineA > 0.001) {
      ctx!.lineWidth = 1;
      for (let i = 0; i < pts.length; i++) {
        for (let j = i + 1; j < pts.length; j++) {
          const dx = pts[j].x - pts[i].x;
          const dy = pts[j].y - pts[i].y;
          if (Math.abs(dx) >= G || Math.abs(dy) >= G) continue;
          const d = Math.hypot(dx, dy);
          if (d >= G) continue;

          // 各自游走久了会挤成团，一簇就是一坨交叉线；近距互相推开，保持均匀
          if (speedK > 0 && d > 0.01 && d < REPEL) {
            const f = ((REPEL - d) / REPEL) * 0.75;
            const ux = (dx / d) * f;
            const uy = (dy / d) * f;
            pts[i].x -= ux;
            pts[i].y -= uy;
            pts[j].x += ux;
            pts[j].y += uy;
          }

          ctx!.beginPath();
          ctx!.moveTo(pts[i].x, pts[i].y);
          ctx!.lineTo(pts[j].x, pts[j].y);
          ctx!.strokeStyle = css(P.link, (1 - d / G) * lineA);
          ctx!.stroke();
        }
      }
    }

    for (const p of pts) {
      const c = p.bright ? P.dotBright : P.dot;
      const a = (p.bright ? 0.98 : DOT_ALPHA) * (tight ? 0.82 : 1) * P.mul;
      if (p.bright) {
        ctx!.beginPath();
        ctx!.arc(p.x, p.y, p.r + 6, 0, Math.PI * 2);
        ctx!.fillStyle = css(P.glow, 0.05 * P.mul * glowK);
        ctx!.fill();
      }
      ctx!.beginPath();
      ctx!.arc(p.x, p.y, p.r, 0, Math.PI * 2);
      ctx!.fillStyle = css(c, a);
      ctx!.fill();
    }
  }

  function drawAurora() {
    if (speedK > 0) {
      for (const b of blobs) {
        b.x += b.vx;
        b.y += b.vy;
        if (b.x < -b.r) b.x = w + b.r;
        else if (b.x > w + b.r) b.x = -b.r;
        if (b.y < -b.r) b.y = h + b.r;
        else if (b.y > h + b.r) b.y = -b.r;
      }
    }
    background();
    // 柔光叠加，让几片光互相提亮，但单片的 alpha 本身压得很低
    ctx!.globalCompositeOperation = "lighter";
    for (const b of blobs) {
      const g = ctx!.createRadialGradient(b.x, b.y, 0, b.x, b.y, b.r);
      g.addColorStop(0, css(P.glow, b.a * P.mul * glowK));
      g.addColorStop(0.55, css(P.glow, b.a * 0.4 * P.mul * glowK));
      g.addColorStop(1, css(P.glow, 0));
      ctx!.fillStyle = g;
      ctx!.fillRect(0, 0, w, h);
    }
    ctx!.globalCompositeOperation = "source-over";
  }

  function drawGrid() {
    background();
    const sp = Math.max(48, 96 / Math.sqrt(density));
    const drift = speedK > 0 ? (performance.now() * 0.008 * speedK) % sp : 0;
    const a = 0.42 * P.mul * Math.min(1.2, linesK + 0.2);
    ctx!.fillStyle = css(P.link, a);
    for (let y = -sp + drift; y < h + sp; y += sp) {
      for (let x = -sp + drift; x < w + sp; x += sp) {
        ctx!.beginPath();
        ctx!.arc(x, y, 1.1, 0, Math.PI * 2);
        ctx!.fill();
      }
    }
  }

  if (!layout()) return true;

  const reduce =
    typeof window.matchMedia === "function" &&
    window.matchMedia("(prefers-reduced-motion: reduce)").matches;

  const frame = () => {
    if (mode === "network" || mode === "constellation") drawNetwork();
    else if (mode === "aurora") drawAurora();
    else if (mode === "grid") drawGrid();
    else background();
  };

  frame();

  if (speedK > 0 && !reduce && mode !== "off") {
    const tick = () => {
      frame();
      rafId = requestAnimationFrame(tick);
    };
    rafId = requestAnimationFrame(tick);
  }

  const onResize = () => {
    if (!layout()) return;
    if (!rafId) frame();
  };
  window.addEventListener("resize", onResize);
  teardown = () => window.removeEventListener("resize", onResize);

  return true;
}
