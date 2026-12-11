import type { GlobalThemeOverrides } from "naive-ui";

/**
 * HIG 皮肤（Apple HIG / macOS 27 UI Kit）
 *
 * 数值出处：docs/design/proposals/ostium-ia.html 的 d 档（用户 2026-12-11 定稿）；
 * 形体：控件高 20/28/32/36/44（常规档 32，对齐样稿 .btn / .ib / .fld .ipt）、卡片圆角 14、
 * 控件圆角 10、字号 10/11/13/15/17/24、rail 248、顶栏 56、页面内距 20、行高 32。
 *
 * 与 M3 的根本差别：surface 是中性灰白、靠 1px 描边与极浅投影分层，不靠色阶；
 * 强调色只出现在选中态与主按钮上，且不做动态取色。
 */
export type HigThemeMode = "light" | "dark";

/** 界面皮肤：只剩 hig（Apple HIG）。M3 皮肤已于 2026-12-05 下线。 */
export type SkinId = "hig";

export interface HigPalette {
  dark: boolean;
  /** 外壳（顶栏 + rail）面：浅色下是纯白，让页面四边是白的，不是一片灰 */
  window: string;
  sidebar: string;
  /** 内容场（卡片背后的画布）：比卡片低三档，卡片才浮得起来 */
  canvas: string;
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
  /** 强调色悬停 / 按下：同一色相只改亮度（相近色），不要跟 accent 同值，否则按钮没有反馈 */
  accentHover: string;
  accentPressed: string;
  /**
   * 强调色文字落在「选中/浅强调底」（--hig-selected）上时的专用值。
   * 定稿的 accent 直接压在 .10 的青底上只有 4.23:1，达不到正文 4.5 的下限；
   * 这一档只把亮度压深一点（同色相、不动主按钮与主色本身），对比度回到 4.76:1。
   */
  accentOnTint: string;
  /** 图表第二序列：主色青的互补暖橙，只承担「另一组数据」，不承担成功/警告语义 */
  series2: string;
  /** 主按钮/强调块上的前景色；浅色强调色（如深色模式的电光青）上必须给深色字 */
  onAccent: string;
  separator: string;
  border: string;
  ok: string;
  warn: string;
  err: string;
}

/*
 * 色相分工（2026-12-11，方案 A）：
 *   - 主色 青 H≈174（#0A766C / #22D3C5）。它的「相近色」只用在主色自己的状态上：
 *     hover 提亮 8%、pressed 压暗 12%，同一色相不换色 → 按钮有反馈但不出现第二种颜色。
 *   - 「互补色」暖红 H≈356 与青正对，只用在不允许与主色混淆的地方：危险 / 删除 / 熔断。
 *   - 提醒用琥珀 H≈36（分裂互补），与青冷暖相对，面积留在 5% 以内。
 *   - 成功绿 H≈145 与青相邻，靠明度与饱和度区分；两色不在同一控件里并排使用。
 *   - 图表两序列：主色青 + 暖橙 H≈26（补色族）。两者色相差 ~150° 且明度差 ≥12 L*，
 *     同屏并排时任一条线都不靠「猜色相」读出来 —— 只靠色相区分（同明度）会读得很累。
 *   - 中性阶是「无彩色」：不掺青，避免整屏被主色相染色后显脏；但相邻面值必须差 ≥3 档明度，
 *     差半档会把整片读成一块灰。
 */
export const HIG_PALETTES: Record<HigThemeMode, HigPalette> = {
  light: {
    dark: false,
    // 方案 A / light：外壳（顶栏+rail）纯白，内容场提到近白 #f5f6f8，卡片纯白 + 1px 线 + 3px 近投影。
    // 场不能压深：白壳—深场—白卡一层一层跳，每张卡的边都是一次明暗反转，整屏看着烦。
    window: "#ffffff",
    sidebar: "#ffffff",
    canvas: "#f5f6f8",
    content: "#ffffff",
    card: "#ffffff",
    subtle: "#f4f5f7",
    hover: "#eaedf2",
    pressed: "#e2e5ec",
    selected: "rgba(12, 128, 114, 0.10)",
    text: "#14171a",
    text2: "#4a4f57",
    text3: "#6e747c",
    accent: "#0c8072",
    accentHover: "#0d9081",
    accentPressed: "#096559",
    accentOnTint: "#0a766c",
    onAccent: "#ffffff",
    series2: "#d07a2c",
    separator: "#e1e4e9",
    border: "#d6dae1",
    ok: "#147a44",
    warn: "#a16000",
    err: "#c02b2b",
  },
  dark: {
    dark: true,
    // 方案 A / dark：外壳比内容场亮一档（顶栏/rail 是 #141619，场是 #0d0f11），卡片再亮两档；
    // 电光青只做强调（#22D3C5 上配 #07131F 字，9.98:1）。
    window: "#141619",
    sidebar: "#141619",
    canvas: "#0d0f11",
    content: "#1a1d21",
    card: "#24272c",
    subtle: "#2a2e34",
    hover: "#30353c",
    pressed: "#383e45",
    selected: "rgba(34, 211, 197, 0.14)",
    text: "#f4f5f7",
    text2: "#b4b9c0",
    text3: "#8e949c",
    accent: "#22d3c5",
    accentHover: "#3fdfd2",
    accentPressed: "#17b2a7",
    accentOnTint: "#22d3c5",
    onAccent: "#07131f",
    series2: "#e8944a",
    separator: "#34393f",
    border: "#454b52",
    ok: "#34d07a",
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
    "--hig-canvas": p.canvas,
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
    "--hig-accent-hover": p.accentHover,
    "--hig-accent-pressed": p.accentPressed,
    "--hig-accent-on-tint": p.accentOnTint,
    "--hig-series-2": p.series2,
    "--hig-separator": p.separator,
    "--hig-border": p.border,
    "--hig-ok": p.ok,
    "--hig-warn": p.warn,
    "--hig-err": p.err,
    // 卡片只借 2px 内的近投影（5%），不上 20px 以上的大模糊，否则四周会散一圈灰雾
    "--hig-shadow-card": dark
      ? "0 1px 2px rgba(0, 0, 0, .45)"
      : "0 1px 3px rgba(15, 20, 30, .07)",

    // ---- 过渡桥接（DEVIATIONS D-HIG-07）----
    // 视图层仍有约 60 个文件消费 --m3-* 名字，值全部由 HIG 调色板提供；
    // 这些名字逐个改写为 --hig-* 后整段删除。
    "--m3-surface": p.content,
    "--m3-surface-lowest": p.card,
    "--m3-surface-low": p.subtle,
    "--m3-surface-container": p.subtle,
    "--m3-surface-container-high": dark ? "#2e3238" : "#eef0f4",
    "--m3-surface-high": dark ? "#282c31" : "#f2f4f7",
    "--m3-surface-highest": dark ? "#343940" : "#e9ecf1",
    "--m3-card-bg": p.card,
    "--m3-card-radius": "14px",
    "--m3-radius-control": "10px",
    "--m3-header-inset": "20px",
    "--m3-on-surface": p.text,
    "--m3-on-surface-variant": p.text2,
    "--m3-outline-variant": p.separator,
    "--m3-outline-divider": p.separator,
    "--m3-outline-soft": p.separator,
    "--m3-primary": p.accent,
    "--m3-on-primary": p.onAccent,
    "--m3-primary-container": p.selected,
    "--m3-on-primary-container": p.accentOnTint,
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
      heightSmall: "28px",
      heightMedium: "32px",
      heightLarge: "36px",
      heightHuge: "44px",
      borderRadius: "10px",
      borderRadiusSmall: "8px",
      primaryColor: p.accent,
      primaryColorHover: p.accentHover,
      primaryColorPressed: p.accentPressed,
      primaryColorSuppl: p.accentHover,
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
      heightTiny: "20px",
      heightSmall: "28px",
      heightMedium: "32px",
      heightLarge: "36px",
      borderRadiusTiny: "8px",
      borderRadiusSmall: "10px",
      borderRadiusMedium: "10px",
      borderRadiusLarge: "10px",
      fontWeight: "500",
      paddingMedium: "0 14px",
      paddingSmall: "0 10px",
      border: `0.5px solid ${p.border}`,
      // 主按钮：底色走强调色，字色走 onAccent（深色模式下电光青上是深墨蓝，不是白字）
      // hover / pressed 用同一色相的提亮与压暗（相近色），不再与静止态同值
      colorPrimary: p.accent,
      colorHoverPrimary: p.accentHover,
      colorPressedPrimary: p.accentPressed,
      colorFocusPrimary: p.accentHover,
      textColorPrimary: p.onAccent,
      textColorHoverPrimary: p.onAccent,
      textColorPressedPrimary: p.onAccent,
      textColorFocusPrimary: p.onAccent,
    },
    Input: {
      heightTiny: "20px",
      heightSmall: "28px",
      heightMedium: "32px",
      heightLarge: "36px",
      borderRadius: "10px",
    },
    Card: {
      borderRadius: "14px",
      paddingMedium: "20px",
      color: p.card,
      borderColor: p.separator,
    },
    DataTable: {
      thHeight: "30px",
      tdHeight: "32px",
      thFontSize: "11px",
      tdFontSize: "13px",
      borderRadius: "14px",
      thColor: p.subtle,
      tdColor: p.card,
      tdColorHover: p.hover,
      borderColor: p.separator,
    },
    Tabs: { tabFontSizeMedium: "13px", tabGapMedium: "16px" },
    Switch: { railHeight: "24px", railWidth: "54px" },
    Checkbox: { sizeMedium: "16px", borderRadius: "4px" },
    Menu: { itemHeight: "32px", borderRadius: "10px" },
  };
}
