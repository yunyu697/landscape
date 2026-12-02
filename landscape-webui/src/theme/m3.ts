import type { GlobalThemeOverrides } from "naive-ui";

/**
 * 主题取值与 Sluice（pxpanel）保持同一套语义：
 * · 表面是中性灰，层高靠 surface-container 五级色阶，不靠投影、不靠描边；
 * · 主色只做「一处强调」——填充按钮、选中段、选中卡；
 * · 配色有实打实的颜色：航蓝（默认）/ 松绿 / 靛青 / 琥珀 / 紫罗兰。
 *   紫只是其中一支，不再当默认，灰度也不作为方案。
 */
export type M3SchemeId = "blue" | "pine" | "indigo" | "amber" | "violet";
export type M3ThemeMode = "light" | "dark" | "system";

export interface M3Palette {
  dark: boolean;
  primary: string;
  onPrimary: string;
  primaryContainer: string;
  onPrimaryContainer: string;
  secondaryContainer: string;
  onSecondaryContainer: string;
  surface: string;
  surfaceLow: string;
  surfaceLowest: string;
  surfaceContainer: string;
  surfaceHigh: string;
  surfaceHighest: string;
  onSurface: string;
  onSurfaceVariant: string;
  outlineVariant: string;
  success: string;
  error: string;
}

// nameKey 走 i18n，name 只在没有 i18n 上下文时（比如导出图片）兜底用
export const M3_SCHEMES: {
  id: M3SchemeId;
  name: string;
  nameKey: string;
  swatch: string;
}[] = [
  { id: "blue", name: "航道蓝", nameKey: "common.scheme.blue", swatch: "#316483" },
  { id: "pine", name: "松绿", nameKey: "common.scheme.pine", swatch: "#296A55" },
  { id: "indigo", name: "靛青", nameKey: "common.scheme.indigo", swatch: "#535C8C" },
  { id: "amber", name: "琥珀", nameKey: "common.scheme.amber", swatch: "#8A5100" },
  { id: "violet", name: "紫罗兰", nameKey: "common.scheme.violet", swatch: "#6750A4" },
];

export const DEFAULT_M3_SCHEME: M3SchemeId = "blue";

// 这两个常量现在只当「明度骨架」用：色相由 NEUTRAL_HUE 按配色替换，
// 明度原样保留，所以各级对比度与改造前等价（正文 15.6~17.3，次要 6.7 起）。
const NEUTRAL_LIGHT = {
  surface: "#F8F9FF",
  surfaceLow: "#F2F3FA",
  surfaceLowest: "#FFFFFF",
  surfaceContainer: "#ECEEF5",
  surfaceHigh: "#E6E8EF",
  surfaceHighest: "#E0E2E9",
  onSurface: "#191C20",
  onSurfaceVariant: "#44474E",
  outlineVariant: "#C4C6CF",
  success: "#1F6B3A",
  error: "#BA1A1A",
};
const NEUTRAL_DARK = {
  surface: "#101318",
  surfaceLow: "#1C2026",
  surfaceLowest: "#191C22",
  surfaceContainer: "#22262D",
  surfaceHigh: "#282D35",
  surfaceHighest: "#30353E",
  onSurface: "#E3E6EC",
  onSurfaceVariant: "#B7BCC6",
  outlineVariant: "#3B404A",
  success: "#7FD79A",
  error: "#FFB4AB",
};

/**
 * 中性面的色相族。
 * M3 的 neutral palette 本来就是「跟着源色走、chroma 极低」的一族，
 * 五套共用一个中性面是之前换色不换肤的根因。
 * 这里与主色同族但适当拉开色相，避免蓝 / 靛 / 紫在低饱和下分不清。
 */
const NEUTRAL_HUE: Record<M3SchemeId, number> = {
  blue: 210,
  pine: 156,
  indigo: 252,
  amber: 38,
  violet: 292,
};

// 染色强度。页面底几乎无色，层级色与墨色才看得出冷暖。
const TINT = {
  light: { floor: 0.14, scale: 2.0, cap: 0.22, stackCap: 0.46, inkCap: 0.3 },
  dark: { floor: 0.16, scale: 1.7, cap: 0.26, stackCap: 0.32, inkCap: 0.26 },
};
// 亮色页面底太接近纯白会把色相吃掉，压一点明度（约 1%）让冷暖能看出来。
const L_SHIFT: Record<"light" | "dark", Record<string, number>> = {
  light: { surface: -0.012, surfaceLow: -0.008 },
  dark: {},
};
const STACK_KEYS = new Set(["surfaceContainer", "surfaceHigh", "surfaceHighest"]);
const INK_KEYS = new Set(["onSurface", "onSurfaceVariant", "outlineVariant"]);

function hexToHsl(hex: string): [number, number, number] {
  const value = hex.replace("#", "");
  const full = value.length === 3 ? value.split("").map((c) => c + c).join("") : value;
  const [r, g, b] = [0, 2, 4].map((i) => parseInt(full.slice(i, i + 2), 16) / 255);
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  const l = (max + min) / 2;
  const d = max - min;
  if (d === 0) return [0, 0, l];
  const s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
  let h: number;
  if (max === r) h = ((g - b) / d + (g < b ? 6 : 0)) / 6;
  else if (max === g) h = ((b - r) / d + 2) / 6;
  else h = ((r - g) / d + 4) / 6;
  return [h * 360, s, l];
}

function hslToHex(h: number, s: number, l: number) {
  const c = (1 - Math.abs(2 * l - 1)) * s;
  const hp = (((h % 360) + 360) % 360) / 60;
  const x = c * (1 - Math.abs((hp % 2) - 1));
  const [r, g, b] =
    hp < 1 ? [c, x, 0] : hp < 2 ? [x, c, 0] : hp < 3 ? [0, c, x]
    : hp < 4 ? [0, x, c] : hp < 5 ? [x, 0, c] : [c, 0, x];
  const m = l - c / 2;
  const to = (v: number) => Math.round(Math.max(0, Math.min(255, (v + m) * 255))).toString(16).padStart(2, "0");
  return `#${to(r)}${to(g)}${to(b)}`.toUpperCase();
}

type NeutralSkeleton = {
  surface: string;
  surfaceLow: string;
  surfaceLowest: string;
  surfaceContainer: string;
  surfaceHigh: string;
  surfaceHighest: string;
  onSurface: string;
  onSurfaceVariant: string;
  outlineVariant: string;
  success: string;
  error: string;
};

/**
 * 把骨架色的色相换成该配色的中性面色相族，饱和度按层级抬升，明度沿用骨架。
 * 亮色卡片保持纯白：M3 里 light 的 surface-lowest 就是白色，染色会削弱卡片与页面的分离。
 */
function tintNeutral(base: NeutralSkeleton, hue: number, dark: boolean): NeutralSkeleton {
  const p = dark ? TINT.dark : TINT.light;
  const out = { ...base };
  for (const key of Object.keys(base) as (keyof NeutralSkeleton)[]) {
    const hex = base[key];
    if (key === "success" || key === "error" || hex.toUpperCase() === "#FFFFFF") continue;
    const [, s, l] = hexToHsl(hex);
    const cap = STACK_KEYS.has(key) ? p.stackCap : INK_KEYS.has(key) ? p.inkCap : p.cap;
    out[key] = hslToHex(
      hue,
      Math.min(Math.max(s, p.floor) * p.scale, cap),
      l + (L_SHIFT[dark ? "dark" : "light"][key] ?? 0),
    );
  }
  return out;
}

type Family = Pick<
  M3Palette,
  | "primary"
  | "onPrimary"
  | "primaryContainer"
  | "onPrimaryContainer"
  | "secondaryContainer"
  | "onSecondaryContainer"
>;

const FAMILIES: Record<M3SchemeId, { light: Family; dark: Family }> = {
  blue: {
    light: {
      primary: "#316483",
      onPrimary: "#F5F9FF",
      primaryContainer: "#A6D8FB",
      onPrimaryContainer: "#124C6A",
      secondaryContainer: "#D2E5F5",
      onSecondaryContainer: "#425461",
    },
    dark: {
      primary: "#A6CBE6",
      onPrimary: "#1E445A",
      primaryContainer: "#32566E",
      onPrimaryContainer: "#C9E7FF",
      secondaryContainer: "#2C3D4A",
      onSecondaryContainer: "#AFC2D1",
    },
  },
  pine: {
    light: {
      primary: "#296A55",
      onPrimary: "#E5FFF2",
      primaryContainer: "#AEF0D6",
      onPrimaryContainer: "#185C48",
      secondaryContainer: "#CEE9DC",
      onSecondaryContainer: "#3F574D",
    },
    dark: {
      primary: "#A0D1BD",
      onPrimary: "#184839",
      primaryContainer: "#2C5B4B",
      onPrimaryContainer: "#BCEED9",
      secondaryContainer: "#294037",
      onSecondaryContainer: "#ABC5B9",
    },
  },
  indigo: {
    light: {
      primary: "#535C8C",
      onPrimary: "#FAF8FF",
      primaryContainer: "#BDC6FD",
      onPrimaryContainer: "#363F6D",
      secondaryContainer: "#DFE1F9",
      onSecondaryContainer: "#4E5165",
    },
    dark: {
      primary: "#BEC4EE",
      onPrimary: "#373E61",
      primaryContainer: "#4A5074",
      onPrimaryContainer: "#DEE1FF",
      secondaryContainer: "#373A4D",
      onSecondaryContainer: "#BCBED5",
    },
  },
  amber: {
    light: {
      primary: "#8A5100",
      onPrimary: "#FFFFFF",
      primaryContainer: "#FFDCC0",
      onPrimaryContainer: "#2B1700",
      secondaryContainer: "#FFE2C2",
      onSecondaryContainer: "#2B1700",
    },
    dark: {
      primary: "#FFB870",
      onPrimary: "#4A2800",
      primaryContainer: "#6A3C00",
      onPrimaryContainer: "#FFDCC0",
      secondaryContainer: "#5A3A12",
      onSecondaryContainer: "#FFE2C2",
    },
  },
  violet: {
    light: {
      primary: "#6750A4",
      onPrimary: "#FFFFFF",
      primaryContainer: "#EADDFF",
      onPrimaryContainer: "#21005D",
      secondaryContainer: "#E8DEF8",
      onSecondaryContainer: "#1D192B",
    },
    dark: {
      primary: "#D0BCFF",
      onPrimary: "#381E72",
      primaryContainer: "#4F378B",
      onPrimaryContainer: "#EADDFF",
      secondaryContainer: "#4A4458",
      onSecondaryContainer: "#E8DEF8",
    },
  },
};

export function getM3Palette(dark: boolean, scheme: M3SchemeId): M3Palette {
  const family = FAMILIES[scheme] ?? FAMILIES[DEFAULT_M3_SCHEME];
  const hue = NEUTRAL_HUE[scheme] ?? NEUTRAL_HUE[DEFAULT_M3_SCHEME];
  const neutral = tintNeutral(dark ? NEUTRAL_DARK : NEUTRAL_LIGHT, hue, dark);
  return { dark, ...neutral, ...family[dark ? "dark" : "light"] };
}

function alphaColor(hex: string, alpha: number) {
  const value = hex.replace("#", "");
  const full = value.length === 3
    ? value.split("").map((c) => c + c).join("")
    : value;
  const [r, g, b] = [0, 2, 4].map((i) => parseInt(full.slice(i, i + 2), 16));
  return `rgba(${r}, ${g}, ${b}, ${alpha})`;
}

// 卡片永远比所在页面亮一档：亮色基础上取 surface-lowest（纯白），
// 暗色下 surface-lowest 比页面更暗，所以改用 surface-container。
// 不给主色染色：染色卡在五套配色下会各自偏色，也让「一处强调」失效。
export function cardSurface(p: M3Palette) {
  return p.dark ? p.surfaceContainer : p.surfaceLowest;
}

export function applyM3Vars(p: M3Palette) {
  const root = document.documentElement;
  const map: Record<string, string> = {
    "m3-primary": p.primary,
    "m3-on-primary": p.onPrimary,
    "m3-primary-container": p.primaryContainer,
    "m3-on-primary-container": p.onPrimaryContainer,
    "m3-secondary-container": p.secondaryContainer,
    "m3-on-secondary-container": p.onSecondaryContainer,
    "m3-surface": p.surface,
    "m3-surface-low": p.surfaceLow,
    "m3-surface-lowest": p.surfaceLowest,
    "m3-surface-container": p.surfaceContainer,
    "m3-surface-high": p.surfaceHigh,
    "m3-surface-highest": p.surfaceHighest,
    "m3-card-bg": cardSurface(p),
    "m3-on-surface": p.onSurface,
    "m3-on-surface-variant": p.onSurfaceVariant,
    "m3-outline-variant": p.outlineVariant,
    "m3-outline-soft": alphaColor(p.outlineVariant, 0.32),
    "m3-outline-divider": alphaColor(p.outlineVariant, 0.16),
    "m3-success": p.success,
    "m3-error": p.error,
  };
  for (const [k, v] of Object.entries(map)) root.style.setProperty(`--${k}`, v);
}

export function m3ThemeOverrides(p: M3Palette, dark: boolean): GlobalThemeOverrides {
  return {
    common: {
      primaryColor: p.primary,
      primaryColorHover: alphaColor(p.primary, 0.86),
      primaryColorPressed: p.primary,
      primaryColorSuppl: p.primary,
      bodyColor: p.surfaceLow,
      // 卡片比页面亮一档，靠色阶分层；阴影只压一点点，不做描边。
      cardColor: cardSurface(p),
      modalColor: p.surfaceContainer,
      popoverColor: p.surfaceLowest,
      tableColor: p.surfaceLowest,
      textColorBase: p.onSurface,
      textColor1: p.onSurface,
      textColor2: p.onSurfaceVariant,
      textColor3: p.onSurfaceVariant,
      borderColor: alphaColor(p.outlineVariant, 0.22),
      dividerColor: alphaColor(p.outlineVariant, 0.12),
      borderRadius: "16px",
      borderRadiusSmall: "8px",
      fontSize: "14px",
      fontSizeMedium: "14px",
      heightMedium: "40px",
      heightLarge: "48px",
      boxShadow2: dark
        ? "0 8px 12px rgba(0,0,0,.50), 0 4px 8px rgba(0,0,0,.40)"
        : "0 8px 12px rgba(0,0,0,.10), 0 4px 8px rgba(0,0,0,.12)",
    },
    Card: {
      borderRadius: "16px",
      color: cardSurface(p),
      borderColor: "transparent",
      boxShadow: dark
        ? "0 1px 2px rgba(0,0,0,.55), 0 2px 6px rgba(0,0,0,.35)"
        : "0 1px 2px rgba(25,28,32,.06), 0 2px 6px rgba(25,28,32,.04)",
    },
    Button: { borderRadiusMedium: "20px", heightMedium: "40px", fontWeight: "500" },
    Input: {
      borderRadius: "12px",
      heightMedium: "40px",
      color: p.surfaceLowest,
      colorFocus: p.surfaceLowest,
      border: `1px solid ${alphaColor(p.outlineVariant, 0.55)}`,
      borderHover: `1px solid ${alphaColor(p.primary, 0.55)}`,
      borderFocus: `1px solid ${p.primary}`,
      boxShadowFocus: `0 0 0 2px ${alphaColor(p.primary, 0.16)}`,
      placeholderColor: p.onSurfaceVariant,
    },
    InputNumber: { borderRadius: "12px", heightMedium: "40px" },
    Select: { borderRadius: "12px", optionColorActive: p.secondaryContainer, optionTextColorActive: p.onSecondaryContainer },
    DatePicker: { borderRadius: "12px" },
    Cascader: { borderRadius: "12px" },
    AutoComplete: { borderRadius: "12px" },
    DataTable: { borderRadius: "16px", thColor: "transparent", tdColor: p.surfaceLowest },
    Menu: { itemHeight: "48px", borderRadius: "12px" },
    Dropdown: { borderRadius: "12px", optionColorActive: p.secondaryContainer, optionTextColorActive: p.onSecondaryContainer },
    Popover: { borderRadius: "16px" },
    Tag: { borderRadius: "999px" },
    // 分段控件统一成胶囊：容器一层填充，选中段自身成胶囊。
    Tabs: { tabBorderRadius: "999px", barColor: p.primary },
    Progress: { fillColor: p.primary, railColor: p.surfaceHighest },
    Switch: { railColorActive: p.primary, buttonColor: p.onPrimary },
    Slider: { fillColor: p.primary, handleColor: p.primary, railColor: p.surfaceHighest },
    Checkbox: { colorChecked: p.primary, borderChecked: p.primary, checkMarkColor: p.onPrimary },
    Radio: { color: p.primary, dotColor: p.onPrimary },
    Pagination: { itemColorActive: p.primary, itemColorActiveHover: p.primary },
  };
}
