import { defineStore } from "pinia";
import { ref } from "vue";
import { get_login_bg, save_login_bg } from "@/api/prefs";
import {
  cacheLoginBg,
  normalizeLoginBg,
  readCachedLoginBg,
  type LoginBgConfig,
} from "@/lib/loginBgPrefs";

/**
 * 登录背景的摆法。存在后端 `ui_prefs.json` 里（公开只读接口给登录页用），
 * localStorage 只做首屏缓存：登录页在拿到后端值之前就能按上次的配置画，
 * 不会先闪一下默认样式再跳成自定义的。
 */
export const useLoginBgStore = defineStore("loginBg", () => {
  const cfg = ref<LoginBgConfig>(readCachedLoginBg());
  const saving = ref(false);
  let loaded = false;

  async function load(force = false): Promise<LoginBgConfig> {
    if (loaded && !force) return cfg.value;
    try {
      const res = await get_login_bg();
      const raw = (res as unknown as { login_bg?: unknown } | null)?.login_bg;
      // 只有真拿到一份对象才覆盖本地缓存。老二进制上 /api/login-bg 会落到
      // SPA fallback 返回 index.html（200），解出来是字符串，这里必须挡住，
      // 否则一进登录页就把用户选的样式刷回默认。
      if (raw && typeof raw === "object") {
        cfg.value = normalizeLoginBg(raw);
        cacheLoginBg(cfg.value);
      }
    } catch {
      /* 取不到就用缓存/默认值，登录页不能因为偏好接口挂了而白屏 */
    }
    loaded = true;
    return cfg.value;
  }

  /** 先落本地缓存立即重绘，再异步写后端；写失败不回滚，界面保持在用户看到的样子 */
  async function save(next: LoginBgConfig) {
    cfg.value = normalizeLoginBg(next);
    cacheLoginBg(cfg.value);
    saving.value = true;
    try {
      await save_login_bg(cfg.value);
    } catch {
      // 后端还没带这条路由时（旧二进制）会 404，本地缓存照常生效，不打断界面
    } finally {
      saving.value = false;
    }
  }

  return { cfg, saving, load, save };
});
