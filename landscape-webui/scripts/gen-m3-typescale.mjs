// 解析官方 Material 3 typescale 令牌（vendored 的 v0_192 SCSS），生成 TS/JSON。
// 事实源：@material/web@2.5.0 → tokens/versions/v0_192/_md-sys-typescale.scss
// 生成物：src/theme/m3-typescale.gen.ts、design/m3-typescale.gen.json
// 用法：node scripts/gen-m3-typescale.mjs
import { readFileSync, writeFileSync } from 'node:fs'
import { dirname, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const here = dirname(fileURLToPath(import.meta.url))
const root = resolve(here, '..')
const SRC = resolve(root, 'design/vendor/md-sys-typescale-v0_192.scss')
const REF = resolve(root, 'design/vendor/md-ref-typeface-v0_192.scss')

const scss = readFileSync(SRC, 'utf8')
const refScss = readFileSync(REF, 'utf8')

// 官方文件里 weight 通过 md-ref-typeface 映射，这里按同一份 ref 文件取真值，不写死。
const weightOf = (name) => {
  const m = refScss.match(new RegExp(`'${name}':\\s*if\\(\\$exclude-hardcoded-values,\\s*null,\\s*(\\d+)\\)`))
  if (!m) throw new Error(`ref typeface 里找不到 ${name}`)
  return Number(m[1])
}
const WEIGHTS = {
  'weight-regular': weightOf('weight-regular'),
  'weight-medium': weightOf('weight-medium'),
  'weight-bold': weightOf('weight-bold'),
}

const ROLES = [
  'display-large', 'display-medium', 'display-small',
  'headline-large', 'headline-medium', 'headline-small',
  'title-large', 'title-medium', 'title-small',
  'body-large', 'body-medium', 'body-small',
  'label-large', 'label-medium', 'label-small',
]

const num = (role, prop) => {
  const re = new RegExp(`'${role}-${prop}':\\s*if\\(\\$exclude-hardcoded-values,\\s*null,\\s*(-?[0-9.]+)rem\\)`)
  const m = scss.match(re)
  if (!m) throw new Error(`找不到 ${role}-${prop}`)
  return Number(m[1]) * 16
}
const weight = (role) => {
  const re = new RegExp(`'${role}-weight':[\\s\\S]*?md-ref-typeface',\\s*'([a-z-]+)'`)
  const m = scss.match(re)
  if (!m) throw new Error(`找不到 ${role}-weight`)
  return WEIGHTS[m[1]]
}

const scale = {}
for (const role of ROLES) {
  scale[role] = {
    size: num(role, 'size'),
    lineHeight: num(role, 'line-height'),
    tracking: num(role, 'tracking'),
    weight: weight(role),
  }
}

const camel = (s) => s.replace(/-([a-z])/g, (_, c) => c.toUpperCase())
const source = {
  package: '@material/web',
  packageVersion: '2.5.0',
  designSystem: 'Google Material 3',
  designSystemVersion: 'v0.192',
  file: 'tokens/versions/v0_192/_md-sys-typescale.scss',
  license: 'Apache-2.0',
  font: 'Roboto',
}

const ts = `// 由 scripts/gen-m3-typescale.mjs 解析官方 SCSS 生成，勿手改。
// 事实源：${source.package}@${source.packageVersion} → ${source.file}（${source.designSystem} ${source.designSystemVersion}，${source.license}）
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

export const M3_TYPESCALE_SOURCE = ${JSON.stringify(source, null, 2)} as const

export const M3_TYPESCALE: Record<string, M3TypeScaleRole> = ${JSON.stringify(
  Object.fromEntries(Object.entries(scale).map(([k, v]) => [camel(k), v])),
  null,
  2,
).replace(/"([a-zA-Z]+)":/g, '$1:')}
`

writeFileSync(resolve(root, 'src/theme/m3-typescale.gen.ts'), ts, 'utf8')
writeFileSync(
  resolve(root, 'design/m3-typescale.gen.json'),
  JSON.stringify({ source, roles: scale }, null, 2) + '\n',
  'utf8',
)
console.log(`roles=${ROLES.length}`)
for (const [k, v] of Object.entries(scale)) {
  console.log(`${k.padEnd(16)} ${String(v.size).padStart(5)} / ${String(v.lineHeight).padStart(5)}  w${v.weight}  t${v.tracking}`)
}
