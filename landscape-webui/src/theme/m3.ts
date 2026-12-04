import type { GlobalThemeOverrides } from "naive-ui";
import { M3_PALETTES } from "./m3-palette.gen";
import { M3_TYPESCALE } from "./m3-typescale.gen";

/**
 * 主题取值来自官方算法，不手写色值：
 * · 调色板由 `scripts/gen-m3-palette.mjs` 用 @material/material-color-utilities 0.4.0 生成，
 *   角色模型 MaterialDynamicColors、变体 SchemeTonalSpot、对比度 0；
 * · 生成物 `m3-palette.gen.ts` / `design/m3-palette.gen.json` 入库，kit 出处与偏离见
 *   `design/kit-registry.md`（DPP-1.0 §7.2）。
 *
 * 语义不变：
 * · 表面是带种子色相的中性面，层高靠 surface-container 五级色阶，不靠投影、不靠描边；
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
  { id: "blue", name: "航道蓝", nameKey: "common.scheme.blue", swatch: M3_PALETTES.blue.light.primary },
  { id: "pine", name: "松绿", nameKey: "common.scheme.pine", swatch: M3_PALETTES.pine.light.primary },
  { id: "indigo", name: "靛青", nameKey: "common.scheme.indigo", swatch: M3_PALETTES.indigo.light.primary },
  { id: "amber", name: "琥珀", nameKey: "common.scheme.amber", swatch: M3_PALETTES.amber.light.primary },
  { id: "violet", name: "紫罗兰", nameKey: "common.scheme.violet", swatch: M3_PALETTES.violet.light.primary },
];

export const DEFAULT_M3_SCHEME: M3SchemeId = "blue";

export function getM3Palette(dark: boolean, scheme: M3SchemeId): M3Palette {
  const entry = M3_PALETTES[scheme] ?? M3_PALETTES[DEFAULT_M3_SCHEME];
  return dark ? entry.dark : entry.light;
}

/** 种子色：设置页用它说明「这套配色由哪个源色生成」。 */
export function m3Seed(scheme: M3SchemeId): string {
  return (M3_PALETTES[scheme] ?? M3_PALETTES[DEFAULT_M3_SCHEME]).seed;
}

function alphaColor(hex: string, alpha: number) {
  const value = hex.replace("#", "");
  const full = value.length === 3
    ? value.split("").map((c) => c + c).join("")
    : value;
  const [r, g, b] = [0, 2, 4].map((i) => parseInt(full.slice(i, i + 2), 16));
  return `rgba(${r}, ${g}, ${b}, ${alpha})`;
}

// 卡片永远比所在页面亮一档：亮色取 surface-container-lowest（纯白），
// 暗色下 lowest 比页面更暗，所以改用 surface-container。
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

  // 字号这一族与配色无关，按官方 typescale 全量落成变量，键名转 kebab：
  // bodyLarge → --m3-ts-body-large-{size,line-height,tracking,weight}
  for (const [role, v] of Object.entries(M3_TYPESCALE)) {
    const key = role.replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`);
    root.style.setProperty(`--m3-ts-${key}-size`, `${v.size}px`);
    root.style.setProperty(`--m3-ts-${key}-line-height`, `${v.lineHeight}px`);
    root.style.setProperty(`--m3-ts-${key}-tracking`, `${v.tracking}px`);
    root.style.setProperty(`--m3-ts-${key}-weight`, `${v.weight}`);
  }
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
    // 按钮 40 高 / 全圆角与 M3 标准按钮一致，出处见 design/kit-registry.md。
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
