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

/** 界面皮肤：只剩 hig（Apple HIG）。M3 皮肤已于 2026-12-05 下线。 */
export type SkinId = "hig";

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
  /** 主按钮/强调块上的前景色；浅色强调色（如深色模式的电光青）上必须给深色字 */
  onAccent: string;
  separator: string;
  border: string;
  ok: string;
  warn: string;
  err: string;
}

export const HIG_PALETTES: Record<HigThemeMode, HigPalette> = {
  light: {
    dark: false,
    // Ostium Abyss / light：冷灰蓝外壳 + 深一档的墨绿青强调（#0A766C 对白字 5.5:1、对选中底 4.76:1）。
    window: "#e9f0f3",
    sidebar: "rgba(245, 249, 251, 0.86)",
    content: "#ffffff",
    card: "#ffffff",
    subtle: "#f3f7f9",
    hover: "rgba(11, 27, 43, 0.05)",
    pressed: "rgba(11, 27, 43, 0.09)",
    selected: "rgba(10, 118, 108, 0.10)",
    text: "rgba(11, 27, 43, 0.88)",
    text2: "rgba(11, 27, 43, 0.62)",
    text3: "rgba(11, 27, 43, 0.40)",
    accent: "#0a766c",
    onAccent: "#ffffff",
    separator: "rgba(11, 27, 43, 0.10)",
    border: "rgba(11, 27, 43, 0.16)",
    ok: "#1a7b43",
    warn: "#a16000",
    err: "#c02b2b",
  },
  dark: {
    dark: true,
    // Ostium Abyss / dark：深墨蓝外壳 + 电光青强调（#22D3C5 上配 #07131F 字，9.98:1）。
    window: "#07131f",
    sidebar: "rgba(16, 34, 49, 0.86)",
    content: "#0b1b2b",
    card: "#0e2130",
    subtle: "#132a3a",
    hover: "rgba(231, 242, 245, 0.07)",
    pressed: "rgba(231, 242, 245, 0.12)",
    selected: "rgba(34, 211, 197, 0.16)",
    text: "rgba(231, 242, 245, 0.92)",
    text2: "rgba(231, 242, 245, 0.62)",
    text3: "rgba(231, 242, 245, 0.40)",
    accent: "#22d3c5",
    onAccent: "#07131f",
    separator: "rgba(231, 242, 245, 0.12)",
    border: "rgba(231, 242, 245, 0.20)",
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

    // ---- 过渡桥接（DEVIATIONS D-HIG-07）----
    // 视图层仍有约 60 个文件消费 --m3-* 名字，值全部由 HIG 调色板提供；
    // 这些名字逐个改写为 --hig-* 后整段删除。
    "--m3-surface": p.content,
    "--m3-surface-lowest": p.card,
    "--m3-surface-low": p.subtle,
    "--m3-surface-container": p.subtle,
    "--m3-surface-container-high": dark ? "#1a3143" : "#edf3f6",
    "--m3-surface-high": dark ? "#1e3749" : "#f2f7f9",
    "--m3-surface-highest": dark ? "#234152" : "#e7eef2",
    "--m3-card-bg": p.card,
    "--m3-card-radius": "7px",
    "--m3-radius-control": "6px",
    "--m3-header-inset": "16px",
    "--m3-on-surface": p.text,
    "--m3-on-surface-variant": p.text2,
    "--m3-outline-variant": p.separator,
    "--m3-outline-divider": p.separator,
    "--m3-outline-soft": p.separator,
    "--m3-primary": p.accent,
    "--m3-on-primary": p.onAccent,
    "--m3-primary-container": p.selected,
    "--m3-on-primary-container": p.accent,
    "--m3-secondary-container": p.subtle,
    "--m3-on-secondary-container": p.text,
    "--m3-error": p.err,
    "--m3-success": p.ok,
    "--m3-font-mono": '"SF Mono", ui-monospace, "Fira Code", monospace',
  };

  // 尺寸过渡桥接：base.css 里遗留的 --m3-ts-* 用法，值取 HIG 字阶（同 contract）
  const ts: Record<string, [number, number, number]> = {
    "display-large": [24, 30, 600],
    "display-medium": [24, 30, 600],
    "display-small": [24, 30, 600],
    "headline-large": [17, 22, 600],
    "headline-medium": [17, 22, 600],
    "headline-small": [15, 20, 600],
    "title-large": [15, 20, 600],
    "title-medium": [15, 20, 600],
    "title-small": [13, 16, 600],
    "body-large": [13, 16, 400],
    "body-medium": [13, 16, 400],
    "body-small": [11, 13, 400],
    "label-large": [13, 16, 500],
    "label-medium": [11, 13, 500],
    "label-small": [10, 13, 500],
  };
  for (const [role, [size, lh, weight]] of Object.entries(ts)) {
    map[`--m3-ts-${role}-size`] = `${size}px`;
    map[`--m3-ts-${role}-line-height`] = `${lh}px`;
    map[`--m3-ts-${role}-weight`] = `${weight}`;
    map[`--m3-ts-${role}-tracking`] = "0";
  }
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
      // 主按钮：底色走强调色，字色走 onAccent（深色模式下电光青上是深墨蓝，不是白字）
      colorPrimary: p.accent,
      colorHoverPrimary: p.accent,
      colorPressedPrimary: p.accent,
      colorFocusPrimary: p.accent,
      textColorPrimary: p.onAccent,
      textColorHoverPrimary: p.onAccent,
      textColorPressedPrimary: p.onAccent,
      textColorFocusPrimary: p.onAccent,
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
