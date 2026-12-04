// M3 type scale 门禁：
// 1) 重新解析 vendored 官方 SCSS，与 design/m3-typescale.gen.json 比对，检出漂移；
// 2) 校验 15 个角色数值自洽（行高 ≥ 字号、字重合法、字距有限）；
// 3) 校验 m3.css 里每个角色都有工具类，且四个属性全部走变量；
// 4) 校验 m3.css 的 rail/tabs 外壳不再出现字面 px 字号（塔标图标字号除外，显式白名单）。
// 用法：node scripts/check-m3-type.mjs [--verbose]
import { readFileSync } from 'node:fs'
import { dirname, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const here = dirname(fileURLToPath(import.meta.url))
const root = resolve(here, '..')
const verbose = process.argv.includes('--verbose')
let fail = 0
const bad = (msg) => {
  fail++
  console.log(`FAIL ${msg}`)
}

const scss = readFileSync(resolve(root, 'design/vendor/md-sys-typescale-v0_192.scss'), 'utf8')
const ref = readFileSync(resolve(root, 'design/vendor/md-ref-typeface-v0_192.scss'), 'utf8')
const gen = JSON.parse(readFileSync(resolve(root, 'design/m3-typescale.gen.json'), 'utf8'))
const css = readFileSync(resolve(root, 'src/styles/m3.css'), 'utf8')
const ts = readFileSync(resolve(root, 'src/theme/m3.ts'), 'utf8')

const ROLES = [
  'display-large', 'display-medium', 'display-small',
  'headline-large', 'headline-medium', 'headline-small',
  'title-large', 'title-medium', 'title-small',
  'body-large', 'body-medium', 'body-small',
  'label-large', 'label-medium', 'label-small',
]
const weightOf = (name) => {
  const m = ref.match(new RegExp(`'${name}':\\s*if\\(\\$exclude-hardcoded-values,\\s*null,\\s*(\\d+)\\)`))
  return m ? Number(m[1]) : NaN
}
const W = { 'weight-regular': weightOf('weight-regular'), 'weight-medium': weightOf('weight-medium'), 'weight-bold': weightOf('weight-bold') }
const num = (role, prop) => {
  const m = scss.match(new RegExp(`'${role}-${prop}':\\s*if\\(\\$exclude-hardcoded-values,\\s*null,\\s*(-?[0-9.]+)rem\\)`))
  if (!m) throw new Error(`官方 SCSS 里找不到 ${role}-${prop}`)
  return Number(m[1]) * 16
}
const weight = (role) => {
  const m = scss.match(new RegExp(`'${role}-weight':[\\s\\S]*?md-ref-typeface',\\s*'([a-z-]+)'`))
  if (!m) throw new Error(`官方 SCSS 里找不到 ${role}-weight`)
  return W[m[1]]
}

// 1) 漂移
for (const role of ROLES) {
  const want = { size: num(role, 'size'), lineHeight: num(role, 'line-height'), tracking: num(role, 'tracking'), weight: weight(role) }
  const got = gen.roles[role]
  if (!got) { bad(`生成的 JSON 缺少角色 ${role}`); continue }
  for (const k of ['size', 'lineHeight', 'tracking', 'weight']) {
    if (got[k] !== want[k]) bad(`${role}.${k} 与官方 SCSS 不一致：生成 ${got[k]} / 官方 ${want[k]}`)
  }
  // 2) 自洽
  if (!(got.lineHeight >= got.size)) bad(`${role} 行高 ${got.lineHeight} < 字号 ${got.size}`)
  if (![400, 500, 700].includes(got.weight)) bad(`${role} 字重 ${got.weight} 非官方值`)
  if (!Number.isFinite(got.tracking)) bad(`${role} 字距非有限数`)
  if (verbose) console.log(`ok  ${role.padEnd(16)} ${got.size}/${got.lineHeight} w${got.weight} t${got.tracking}`)
}

// 3) CSS 工具类
for (const role of ROLES) {
  const cls = `.m3-type-${role}`
  const idx = css.indexOf(cls + ' {')
  if (idx < 0) { bad(`m3.css 缺少 ${cls}`); continue }
  const body = css.slice(idx, css.indexOf('}', idx))
  for (const prop of ['size', 'line-height', 'tracking', 'weight']) {
    if (!body.includes(`--m3-ts-${role}-${prop}`)) bad(`${cls} 的 ${prop} 未走 --m3-ts-${role}-${prop}`)
  }
}

// 4) 外壳不再写字面 px 字号
const ALLOW = ['.m3-tabs .tab-add']
const blockRe = /([^{}]+)\{([^{}]*)\}/g
let m
let converted = 0
while ((m = blockRe.exec(css))) {
  const sel = m[1].trim().split('\n').pop().trim()
  const body = m[2]
  const hit = body.match(/font-size:\s*([0-9.]+)px/)
  if (!hit) continue
  if (ALLOW.some((a) => sel.includes(a))) { converted++; continue }
  bad(`${sel} 仍写字面字号 ${hit[1]}px`)
}
if (!ts.includes('--m3-ts-')) bad('m3.ts 没有写出 --m3-ts-* 变量')

console.log(fail === 0 ? `OK  15 个角色 / ${ROLES.length * 4} 项属性一致，外壳字号全部走令牌` : `FAIL ${fail} 项`)
process.exit(fail === 0 ? 0 : 1)
