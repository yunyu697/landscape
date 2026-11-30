import type { GlobalThemeOverrides } from "naive-ui";

export type M3SchemeId = "violet" | "blue" | "green" | "amber";
export type M3ThemeMode = "light" | "dark" | "system";

export interface M3Palette {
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

export const M3_SCHEMES: { id: M3SchemeId; name: string; swatch: string }[] = [
  { id: "violet", name: "紫罗兰", swatch: "#6750A4" },
  { id: "blue", name: "海蓝", swatch: "#0B57D0" },
  { id: "green", name: "森绿", swatch: "#146C2E" },
  { id: "amber", name: "琥珀", swatch: "#8A5100" },
];

const NEUTRAL_LIGHT = {
  surface: "#FEF7FF",
  surfaceLow: "#F7F2FA",
  surfaceLowest: "#FFFFFF",
  surfaceContainer: "#F3EDF7",
  surfaceHigh: "#ECE6F0",
  surfaceHighest: "#E6E0E9",
  onSurface: "#1D1B20",
  onSurfaceVariant: "#49454F",
  outlineVariant: "#CAC4D0",
  success: "#146C2E",
  error: "#B3261E",
};
const NEUTRAL_DARK = {
  surface: "#141218",
  surfaceLow: "#1D1B20",
  surfaceLowest: "#0F0D13",
  surfaceContainer: "#211F26",
  surfaceHigh: "#2B2930",
  surfaceHighest: "#36343B",
  onSurface: "#E6E0E9",
  onSurfaceVariant: "#CAC4D0",
  outlineVariant: "#49454F",
  success: "#6DD58C",
  error: "#F2B8B5",
};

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
  blue: {
    light: {
      primary: "#0B57D0",
      onPrimary: "#FFFFFF",
      primaryContainer: "#D3E3FD",
      onPrimaryContainer: "#041E49",
      secondaryContainer: "#DDE9FF",
      onSecondaryContainer: "#0B1B33",
    },
    dark: {
      primary: "#A8C7FA",
      onPrimary: "#062E6F",
      primaryContainer: "#0842A0",
      onPrimaryContainer: "#D3E3FD",
      secondaryContainer: "#284777",
      onSecondaryContainer: "#DDE9FF",
    },
  },
  green: {
    light: {
      primary: "#146C2E",
      onPrimary: "#FFFFFF",
      primaryContainer: "#C4EED0",
      onPrimaryContainer: "#072711",
      secondaryContainer: "#D7F0DC",
      onSecondaryContainer: "#0B2013",
    },
    dark: {
      primary: "#6DD58C",
      onPrimary: "#0A3818",
      primaryContainer: "#0F5223",
      onPrimaryContainer: "#C4EED0",
      secondaryContainer: "#2A5235",
      onSecondaryContainer: "#D7F0DC",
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
};

export function getM3Palette(dark: boolean, scheme: M3SchemeId): M3Palette {
  return { ...(dark ? NEUTRAL_DARK : NEUTRAL_LIGHT), ...FAMILIES[scheme][dark ? "dark" : "light"] };
}

function alphaColor(hex: string, alpha: number) {
  const value = hex.replace("#", "");
  const full = value.length === 3
    ? value.split("").map((c) => c + c).join("")
    : value;
  const [r, g, b] = [0, 2, 4].map((i) => parseInt(full.slice(i, i + 2), 16));
  return `rgba(${r}, ${g}, ${b}, ${alpha})`;
}

function mixHex(base: string, tint: string, weight: number) {
  const parse = (hex: string) => {
    const value = hex.replace("#", "");
    const full = value.length === 3
      ? value.split("").map((c) => c + c).join("")
      : value;
    return [0, 2, 4].map((i) => parseInt(full.slice(i, i + 2), 16));
  };
  const [br, bg, bb] = parse(base);
  const [tr, tg, tb] = parse(tint);
  const channel = (b: number, t: number) =>
    Math.round(b * (1 - weight) + t * weight);
  return `rgb(${channel(br, tr)}, ${channel(bg, tg)}, ${channel(bb, tb)})`;
}

// Filled M3 cards use a tonal surface rather than paper-white. Tint the
// neutral surface with the active primary so every scheme stays in-family.
export function cardSurface(p: M3Palette, dark: boolean) {
  return mixHex(p.surfaceLow, p.primary, dark ? 0.16 : 0.12);
}

export function applyM3Vars(p: M3Palette, dark = false) {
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
    "m3-card-bg": cardSurface(p, dark),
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
      primaryColorHover: p.primary,
      primaryColorPressed: p.primaryContainer,
      primaryColorSuppl: p.primary,
      bodyColor: p.surfaceLow,
      // Filled M3 cards: a tonal, primary-tinted surface, elevation by shadow, never by outline.
      cardColor: cardSurface(p, dark),
      modalColor: p.surfaceContainer,
      popoverColor: p.surfaceContainer,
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
      color: cardSurface(p, dark),
      borderColor: "transparent",
      boxShadow: dark
        ? "0 1px 2px rgba(0,0,0,.55), 0 2px 6px rgba(0,0,0,.35)"
        : "0 1px 2px rgba(29,27,32,.08), 0 2px 6px rgba(29,27,32,.05)",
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
    Tabs: { tabBorderRadius: "0px", barColor: p.primary },
    Progress: { fillColor: p.primary, railColor: p.surfaceHighest },
    Switch: { railColorActive: p.primary, buttonColor: p.onPrimary },
    Slider: { fillColor: p.primary, handleColor: p.primary, railColor: p.surfaceHighest },
    Checkbox: { colorChecked: p.primary, borderChecked: p.primary, checkMarkColor: p.onPrimary },
    Radio: { color: p.primary, dotColor: p.onPrimary },
    Pagination: { itemColorActive: p.primary, itemColorActiveHover: p.primary }, 
  };
}
