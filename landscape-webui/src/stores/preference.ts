import { defineStore } from "pinia";
import { ref, watch } from "vue";
import type { LandscapeUiConfig } from "@landscape-router/types/api/schemas";
import {
  get_ui_config,
  get_ui_config_edit,
  update_ui_config,
} from "@/api/sys/config";
import i18n from "@/i18n";
import type { M3SchemeId, M3ThemeMode } from "@/theme/m3";
import { DEFAULT_M3_SCHEME } from "@/theme/m3";
import type { SkinId } from "@/theme/hig";

const M3_PREF_KEY = "landscape.m3.theme";
const SKIN_KEY = "landscape.skin";

function readSkin(): SkinId {
  try {
    return localStorage.getItem(SKIN_KEY) === "m3" ? "m3" : "hig";
  } catch {
    return "hig";
  }
}
// 旧存档里的 green / graphite 归到现有的颜色上；紫保留为可选的一支，不再做默认
const LEGACY_SCHEME: Record<string, M3SchemeId> = {
  blue: "blue",
  pine: "pine",
  green: "pine",
  indigo: "indigo",
  amber: "amber",
  violet: "violet",
  graphite: "blue",
};

function readM3Pref(): { mode: M3ThemeMode; scheme: M3SchemeId } {
  try {
    const raw = JSON.parse(localStorage.getItem(M3_PREF_KEY) || "{}");
    const mode: M3ThemeMode = ["light", "dark", "system"].includes(raw.mode) ? raw.mode : "light";
    const scheme = LEGACY_SCHEME[String(raw.scheme)] ?? DEFAULT_M3_SCHEME;
    return { mode, scheme };
  } catch {
    return { mode: "light", scheme: DEFAULT_M3_SCHEME };
  }
}

function normalizeLanguage(lang?: string, fallback: string = "zh"): string {
  if (!lang) return fallback;
  if (lang === "zh-CN" || lang.startsWith("zh")) return "zh";
  if (lang === "en-US" || lang.startsWith("en")) return "en";
  return fallback;
}

export const usePreferenceStore = defineStore("preference", () => {
  const language = ref<string | undefined>(undefined);
  const timezone = ref<string | undefined>(undefined);
  const theme = ref<string | undefined>(undefined);
  const expectedHash = ref<string>("");
  const m3Pref = readM3Pref();
  const themeMode = ref<M3ThemeMode>(m3Pref.mode);
  const colorScheme = ref<M3SchemeId>(m3Pref.scheme);
  const skin = ref<SkinId>(readSkin());

  async function loadPreference() {
    try {
      const config = await get_ui_config();
      // 使用 i18n 当前语言作为默认值，正规化后不覆盖浏览器设置
      const currentLocale = normalizeLanguage(
        i18n.global.locale.value as string,
      );
      language.value = normalizeLanguage(config.language, currentLocale);
      timezone.value = config.timezone || "Asia/Shanghai";
      theme.value = config.theme || "dark";

      applyPreference();
    } catch (error) {
      console.error("Failed to load generic UI config", error);
    }
  }

  async function loadPreferenceForEdit() {
    const { ui, hash } = await get_ui_config_edit();
    // 使用 i18n 当前语言作为默认值，正规化后不覆盖浏览器设置
    const currentLocale = normalizeLanguage(i18n.global.locale.value as string);
    language.value = normalizeLanguage(ui.language, currentLocale);
    timezone.value = ui.timezone || "Asia/Shanghai";
    theme.value = ui.theme || "dark";
    expectedHash.value = hash;
  }

  function applyPreference() {
    if (language.value) {
      i18n.global.locale.value = language.value as any;
    }
  }

  async function savePreference() {
    const new_ui: LandscapeUiConfig = {
      language: language.value === "zh" ? undefined : language.value,
      timezone: timezone.value === "Asia/Shanghai" ? undefined : timezone.value,
      theme: theme.value === "dark" ? undefined : theme.value,
    };
    await update_ui_config({
      new_ui,
      expected_hash: expectedHash.value,
    });

    // Refresh hash
    const { hash } = await get_ui_config_edit();
    expectedHash.value = hash;
  }

  // Watchers for immediate effect if needed
  watch(language, (newLang) => {
    if (newLang) {
      i18n.global.locale.value = newLang as any;
    }
  });

  function setThemeMode(mode: M3ThemeMode) {
    themeMode.value = mode;
    saveM3Pref();
  }
  function setColorScheme(scheme: M3SchemeId) {
    colorScheme.value = scheme;
    saveM3Pref();
  }
  function setSkin(next: SkinId) {
    skin.value = next;
    try {
      localStorage.setItem(SKIN_KEY, next);
    } catch {
      /* storage may be unavailable */
    }
  }
  function saveM3Pref() {
    try {
      localStorage.setItem(M3_PREF_KEY, JSON.stringify({ mode: themeMode.value, scheme: colorScheme.value }));
    } catch {
      /* storage may be unavailable */
    }
  }
  watch([themeMode, colorScheme], saveM3Pref);

  return {
    language,
    timezone,
    theme,
    themeMode,
    colorScheme,
    skin,
    setThemeMode,
    setColorScheme,
    setSkin,
    expectedHash,
    loadPreference,
    loadPreferenceForEdit,
    savePreference,
  };
});
