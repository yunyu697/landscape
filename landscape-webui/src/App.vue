<script setup lang="ts">
import { darkTheme, enUS, zhCN, dateZhCN, dateEnUS } from "naive-ui";
import { computed, onMounted, ref, watchEffect } from "vue";
import { useI18n } from "vue-i18n";
import router from "@/router";
import { usePreferredDark } from "@vueuse/core";
import { usePreferenceStore } from "@/stores/preference";
import Env from "@/components/Env.vue";
import { applyM3Vars, getM3Palette, m3ThemeOverrides } from "@/theme/m3";
import {
  applyHigVars,
  HIG_PALETTES,
  higThemeOverrides,
  type HigThemeMode,
  type SkinId,
} from "@/theme/hig";
import { useHScrollIndicator } from "@/composables/useHScrollIndicator";

const prefStore = usePreferenceStore();
const { t } = useI18n();
useHScrollIndicator();
const routeReady = ref(false);
// Pinia setup-store 在当前 TS/重复 Vue 类型环境下会被推断成 Ref，运行时已解包
const pref = prefStore as any;
const themeMode = computed<import("@/theme/m3").M3ThemeMode>(() => pref.themeMode);
const colorScheme = computed<import("@/theme/m3").M3SchemeId>(() => pref.colorScheme);
const language = computed<string | undefined>(() => pref.language);
const preferredDark = usePreferredDark();

onMounted(() => {
  prefStore.loadPreference();
  router.isReady().finally(() => {
    routeReady.value = true;
  });
});

const currentLocale = computed(() => {
  return language.value?.startsWith("en") ? enUS : zhCN;
});

const currentDateLocale = computed(() => {
  return language.value?.startsWith("en") ? dateEnUS : dateZhCN;
});

const isDark = computed(
  () =>
    themeMode.value === "dark" ||
    (themeMode.value === "system" && preferredDark.value),
);

const palette = computed(() => getM3Palette(isDark.value, colorScheme.value));

/**
 * 皮肤：hig（默认，设计基准已确认）/ m3（旧皮肤，保留用于对比）
 * 值存 preference store（localStorage["landscape.skin"]），?skin=m3 可临时覆盖
 */
const skinOverride = new URLSearchParams(location.search).get("skin") as
  | SkinId
  | null;
const skin = computed<SkinId>(() => skinOverride ?? (pref.skin as SkinId));
const isHig = computed(() => skin.value === "hig");
const higPalette = computed(
  () => HIG_PALETTES[(isDark.value ? "dark" : "light") as HigThemeMode],
);

const currentTheme = computed(() => (isDark.value ? darkTheme : null));
const themeOverrides = computed(() =>
  isHig.value
    ? higThemeOverrides(higPalette.value)
    : m3ThemeOverrides(palette.value, isDark.value),
);

watchEffect(() => {
  const root = document.documentElement;
  root.dataset.m3 = isDark.value ? "dark" : "light";
  root.dataset.m3Scheme = colorScheme.value;
  root.dataset.skin = skin.value;
  applyM3Vars(palette.value);
  if (isHig.value) applyHigVars(higPalette.value);

  let meta = document.querySelector('meta[name="theme-color"]');
  if (!meta) {
    meta = document.createElement("meta");
    meta.setAttribute("name", "theme-color");
    document.head.appendChild(meta);
  }
  meta.setAttribute("content", palette.value.surface);
});
</script>

<template>
  <n-config-provider
    :locale="currentLocale"
    :date-locale="currentDateLocale"
    :theme="currentTheme"
    :theme-overrides="themeOverrides"
    style="display: flex; flex: 1"
  >
    <n-message-provider>
      <n-notification-provider>
        <n-dialog-provider>
          <n-flex
            v-if="!routeReady"
            class="app-boot"
            vertical
            align="center"
            justify="center"
          >
            <n-spin size="large" :description="t('common.loading')" />
          </n-flex>
          <template v-else>
            <Env></Env>
            <RouterView />
          </template>
        </n-dialog-provider>
      </n-notification-provider>
    </n-message-provider>
  </n-config-provider>
</template>

<style scoped>
.app-boot {
  min-height: 100vh;
  width: 100%;
}
</style>
