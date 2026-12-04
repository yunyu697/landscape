// 由 scripts/gen-m3-typescale.mjs 解析官方 SCSS 生成，勿手改。
// 事实源：@material/web@2.5.0 → tokens/versions/v0_192/_md-sys-typescale.scss（Google Material 3 v0.192，Apache-2.0）
export interface M3TypeScaleRole {
  /** 字号，px */
  size: number
  /** 行高，px */
  lineHeight: number
  /** 字距，px（官方 rem 换算而来，可为负） */
  tracking: number
  /** 字重，100–900 */
  weight: number
}

export const M3_TYPESCALE_SOURCE = {
  "package": "@material/web",
  "packageVersion": "2.5.0",
  "designSystem": "Google Material 3",
  "designSystemVersion": "v0.192",
  "file": "tokens/versions/v0_192/_md-sys-typescale.scss",
  "license": "Apache-2.0",
  "font": "Roboto"
} as const

export const M3_TYPESCALE: Record<string, M3TypeScaleRole> = {
  displayLarge: {
    size: 57,
    lineHeight: 64,
    tracking: -0.25,
    weight: 400
  },
  displayMedium: {
    size: 45,
    lineHeight: 52,
    tracking: 0,
    weight: 400
  },
  displaySmall: {
    size: 36,
    lineHeight: 44,
    tracking: 0,
    weight: 400
  },
  headlineLarge: {
    size: 32,
    lineHeight: 40,
    tracking: 0,
    weight: 400
  },
  headlineMedium: {
    size: 28,
    lineHeight: 36,
    tracking: 0,
    weight: 400
  },
  headlineSmall: {
    size: 24,
    lineHeight: 32,
    tracking: 0,
    weight: 400
  },
  titleLarge: {
    size: 22,
    lineHeight: 28,
    tracking: 0,
    weight: 400
  },
  titleMedium: {
    size: 16,
    lineHeight: 24,
    tracking: 0.15,
    weight: 500
  },
  titleSmall: {
    size: 14,
    lineHeight: 20,
    tracking: 0.1,
    weight: 500
  },
  bodyLarge: {
    size: 16,
    lineHeight: 24,
    tracking: 0.5,
    weight: 400
  },
  bodyMedium: {
    size: 14,
    lineHeight: 20,
    tracking: 0.25,
    weight: 400
  },
  bodySmall: {
    size: 12,
    lineHeight: 16,
    tracking: 0.4,
    weight: 400
  },
  labelLarge: {
    size: 14,
    lineHeight: 20,
    tracking: 0.1,
    weight: 500
  },
  labelMedium: {
    size: 12,
    lineHeight: 16,
    tracking: 0.5,
    weight: 500
  },
  labelSmall: {
    size: 11,
    lineHeight: 16,
    tracking: 0.5,
    weight: 500
  }
}
