import i18n from "@/i18n";

/**
 * 把后端返回的 error_id 转成本地文案。
 *
 * 约定：`errors` 命名空间里的键是「模块.错误码」的扁平键（如 `auth.invalid_totp`），
 * 不是嵌套对象。所以 `te(`errors.${id}`)` / `t(`errors.${id}`)` 都会被 vue-i18n
 * 按 `.` 拆成路径而落空，界面只能回落到后端的英文 message。这里按扁平键直取，
 * 与 `src/api/index.ts` 拦截器里的 errorsMap 口径保持一致。
 */
export function api_error_text(e: any, fallback: string): string {
  const id = e?.error_id as string | undefined;
  if (id) {
    const locale =
      typeof i18n.global.locale === "string"
        ? i18n.global.locale
        : i18n.global.locale.value;
    const errors =
      (i18n.global.getLocaleMessage(locale) as any)?.errors ?? {};
    if (typeof errors[id] === "string") return errors[id];
  }
  return e?.message || fallback;
}
