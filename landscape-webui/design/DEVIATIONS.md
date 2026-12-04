# Landscape 允许偏离清单

格式：条目号 / 对象 / 原因 / 拟用值 / 批准人 / 日期。未获批准的条目不得进入实现；批准后才可写进皮肤块。

---

## D-HIG-01 按钮圆角（push / popup / pulldown）

- 对象：`button.push.{regular,small,mini}`、`button.popup.*`、`button.pulldown.*`
- 原因：**kit 未覆盖**。这三类按钮的 symbolMaster 内只有 `Label` 文本层，背景色落在 master 自身的 fill 上；Sketch 的 master 无法表达圆角，文件里不存该值。
- 拟用值：regular `6`、small `5`、mini `4`
- 依据：与同高度控件（Text Fields 的 Focus Ring）圆角一致——24→6、20→5、16→4。这是同高度一致性，**不是**该组件自身的 kit 值。
- 批准人：用户（2026-12-05 会话内口头批准，同轮次批准开始 HIG 定稿设计稿）
- 日期：2026-12-05

## D-HIG-02 分段控件圆角

- 对象：`segmented.{mini,small,regular,large,xlarge}`
- 原因：**kit 未覆盖**。分段控件由 `Segment` 母版（只有文本）、`Separator`（1×20，r=1）与 `Margins` 拼成，外框圆角未编码。
- 拟用值：mini `4`、small `5`、regular `6`、large `7`、xlarge `9`
- 依据：同高度圆角阶梯（16/20/24/28/36 → 4/5/6/7/9），与文本框、步进器同档一致。
- 批准人：用户（2026-12-05 会话内口头批准，同轮次批准开始 HIG 定稿设计稿）
- 日期：2026-12-05

## D-HIG-03 复选框 mini / small 圆角

- 对象：`toggle.checkbox.mini`（12×12）、`toggle.checkbox.small`（14×14）
- 原因：**kit 未覆盖**。这两个尺寸在整份 kit 里没有任何带圆角的形状图层，阶梯表里也没有 12/14 档证据。
- 拟用值：无（不填）
- 处置建议：这两个档位本项目不用；若要用，先补 kit 证据再填。
- 批准人：用户（2026-12-05，确认不拟值、不实施；与 D-HIG-01/02 同批）
- 日期：2026-12-05
