import type { GlobalThemeOverrides } from "naive-ui";

/**
 * HIG 皮肤（Apple HIG / macOS 27 UI Kit）
 *
 * 数值出处：design/design-contract.json（控件高 16/20/24/28/36、圆角 4/5/6/7/9、
 * 字号 10/11/13/15/17/24、rail 256，均取自 kit 组件状态值）；
 * 设计基准：design-baseline/hig-{light,dark}-{1440,1100}.html（用户 2026-12-05 确认）。
 *
 * 与 M3 的根本差别：surface 是中性灰白、靠 1px 描边与极浅投影分层，不靠色阶；
 * 强调色只出现在选中态与主按钮上，且不做动态取色。
 */
export type HigThemeMode = "light" | "dark";

/** 界面皮肤：hig（Apple HIG，当前主线）/ m3（旧 Material 3，保留对比） */
export type SkinId = "hig" | "m3";

export interface HigPalette {
  dark: boolean;
  window: string;
  sidebar: string;
  content: string;
  card: string;
  subtle: string;
  hover: string;
  pressed: string;
  selected: string;
  text: string;
  text2: string;
  text3: string;
  accent: string;
  separator: string;
  border: string;
  ok: string;
  warn: string;
  err: string;
}

export const HIG_PALETTES: Record<HigThemeMode, HigPalette> = {
  light: {
    dark: false,
    window: "#ececec",
    sidebar: "rgba(246, 246, 246, 0.86)",
    content: "#ffffff",
    card: "#ffffff",
    subtle: "#f5f5f7",
    hover: "rgba(0, 0, 0, 0.04)",
    pressed: "rgba(0, 0, 0, 0.08)",
    selected: "rgba(0, 122, 255, 0.12)",
    text: "rgba(0, 0, 0, 0.85)",
    text2: "rgba(0, 0, 0, 0.55)",
    text3: "rgba(0, 0, 0, 0.38)",
    accent: "#007aff",
    separator: "rgba(0, 0, 0, 0.10)",
    border: "rgba(0, 0, 0, 0.16)",
    ok: "#1f8b4c",
    warn: "#b06a00",
    err: "#c02b2b",
  },
  dark: {
    dark: true,
    window: "#1c1c1e",
    sidebar: "rgba(38, 38, 41, 0.86)",
    content: "#1e1e20",
    card: "#262629",
    subtle: "#2c2c2f",
    hover: "rgba(255, 255, 255, 0.06)",
    pressed: "rgba(255, 255, 255, 0.10)",
    selected: "rgba(10, 132, 255, 0.24)",
    text: "rgba(255, 255, 255, 0.90)",
    text2: "rgba(255, 255, 255, 0.58)",
    text3: "rgba(255, 255, 255, 0.38)",
    accent: "#0a84ff",
    separator: "rgba(255, 255, 255, 0.12)",
    border: "rgba(255, 255, 255, 0.18)",
    ok: "#3ddc84",
    warn: "#ffb340",
    err: "#ff6961",
  },
};

/** 写 CSS 变量，供 styles/hig.css 使用；数值与设计基准一一对应 */
export function applyHigVars(p: HigPalette) {
  const s = document.documentElement.style;
  const dark = p.content !== "#ffffff";
  const map: Record<string, string> = {
    "--hig-window": p.window,
    "--hig-sidebar": p.sidebar,
    "--hig-content": p.content,
    "--hig-card": p.card,
    "--hig-subtle": p.subtle,
    "--hig-hover": p.hover,
    "--hig-pressed": p.pressed,
    "--hig-selected": p.selected,
    "--hig-text": p.text,
    "--hig-text2": p.text2,
    "--hig-text3": p.text3,
    "--hig-accent": p.accent,
    "--hig-separator": p.separator,
    "--hig-border": p.border,
    "--hig-ok": p.ok,
    "--hig-warn": p.warn,
    "--hig-err": p.err,
    // 卡片/表格投影：与 design-baseline/hig.template.html 的 --shadow-card 同一串
    "--hig-shadow-card": dark
      ? "0 0 0 .5px rgba(255, 255, 255, .08)"
      : "0 0 0 .5px rgba(0, 0, 0, .08), 0 1px 2px rgba(0, 0, 0, .06)",
  };
  for (const [k, v] of Object.entries(map)) s.setProperty(k, v);
}

/**
 * Naive UI 组件的 HIG 化：高度、圆角、字号全部按合同值，
 * 颜色只做中性层 + 一处强调，避免 M3 的色阶残留。
 */
export function higThemeOverrides(p: HigPalette): GlobalThemeOverrides {
  return {
    common: {
      fontFamily:
        '"SF Pro Text", "SF Pro Display", -apple-system, BlinkMacSystemFont, "Segoe UI", system-ui, sans-serif',
      fontSize: "13px",
      fontSizeMini: "10px",
      fontSizeTiny: "11px",
      fontSizeSmall: "12px",
      fontSizeMedium: "13px",
      fontSizeLarge: "15px",
      fontSizeHuge: "17px",
      lineHeight: "1.35",
      heightMini: "16px",
      heightTiny: "20px",
      heightSmall: "24px",
      heightMedium: "28px",
      heightLarge: "36px",
      heightHuge: "44px",
      borderRadius: "6px",
      borderRadiusSmall: "5px",
      primaryColor: p.accent,
      primaryColorHover: p.accent,
      primaryColorPressed: p.accent,
      primaryColorSuppl: p.accent,
      infoColor: p.accent,
      successColor: p.ok,
      warningColor: p.warn,
      errorColor: p.err,
      textColorBase: p.text,
      textColor1: p.text,
      textColor2: p.text,
      textColor3: p.text2,
      textColorDisabled: p.text3,
      bodyColor: p.content,
      cardColor: p.card,
      modalColor: p.card,
      popoverColor: p.card,
      tableColor: p.card,
      inputColor: p.card,
      actionColor: p.subtle,
      hoverColor: p.hover,
      pressedColor: p.pressed,
      borderColor: p.separator,
      dividerColor: p.separator,
      tableHeaderColor: p.subtle,
      tagColor: p.subtle,
      scrollbarColor: p.separator,
    },
    Button: {
      heightTiny: "16px",
      heightSmall: "20px",
      heightMedium: "24px",
      heightLarge: "28px",
      borderRadiusTiny: "4px",
      borderRadiusSmall: "5px",
      borderRadiusMedium: "6px",
      borderRadiusLarge: "7px",
      fontWeight: "500",
      paddingMedium: "0 10px",
      paddingSmall: "0 8px",
      border: `0.5px solid ${p.border}`,
    },
    Input: {
      heightTiny: "16px",
      heightSmall: "20px",
      heightMedium: "24px",
      heightLarge: "28px",
      borderRadius: "6px",
    },
    Card: {
      borderRadius: "7px",
      paddingMedium: "12px",
      color: p.card,
      borderColor: p.separator,
    },
    DataTable: {
      thHeight: "30px",
      tdHeight: "32px",
      thFontSize: "11px",
      tdFontSize: "13px",
      borderRadius: "7px",
      thColor: p.subtle,
      tdColor: p.card,
      tdColorHover: p.hover,
      borderColor: p.separator,
    },
    Tabs: { tabFontSizeMedium: "13px", tabGapMedium: "16px" },
    Switch: { railHeight: "24px", railWidth: "54px" },
    Checkbox: { sizeMedium: "16px", borderRadius: "4px" },
    Menu: { itemHeight: "32px", borderRadius: "6px" },
  };
}
