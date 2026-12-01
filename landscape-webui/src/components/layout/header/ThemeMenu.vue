<script setup lang="ts">
import { computed } from "vue";
import { usePreferenceStore } from "@/stores/preference";
import { M3_SCHEMES, type M3SchemeId, type M3ThemeMode } from "@/theme/m3";
import { Brightness6Outlined, DarkModeOutlined, LightModeOutlined } from "@vicons/material";

const pref = usePreferenceStore();
const store = pref as any;
const themeMode = computed<M3ThemeMode>(() => store.themeMode);
const colorScheme = computed(() => store.colorScheme as M3SchemeId);

const modes: { id: M3ThemeMode; label: string }[] = [
  { id: "light", label: "浅色" },
  { id: "dark", label: "深色" },
  { id: "system", label: "跟随系统" },
];

const currentScheme = computed(() => colorScheme.value);
const triggerIcon = computed(() => {
  if (themeMode.value === "dark") return LightModeOutlined;
  if (themeMode.value === "system") return Brightness6Outlined;
  return DarkModeOutlined;
});
</script>

<template>
  <n-popover trigger="click" placement="bottom-end" :show-arrow="false" style="padding: 0">
    <template #trigger>
      <n-button
        quaternary
        circle
        class="header-action"
        title="主题设置"
        aria-label="主题设置"
      >
        <template #icon>
          <n-icon :size="20"><component :is="triggerIcon" /></n-icon>
        </template>
      </n-button>
    </template>
    <div class="m3-theme-panel">
      <h3>主题设置</h3>
      <p class="label">外观</p>
      <div class="mode-seg">
        <button
          v-for="mode in modes"
          :key="mode.id"
          :class="{ on: themeMode === mode.id }"
          @click="pref.setThemeMode(mode.id)"
        >
          {{ mode.label }}
        </button>
      </div>
      <p class="label">配色方案</p>
      <div class="scheme-grid">
        <button
          v-for="scheme in M3_SCHEMES"
          :key="scheme.id"
          class="scheme-card"
          :class="{ on: currentScheme === scheme.id }"
          @click="pref.setColorScheme(scheme.id)"
        >
          <span class="sw" :style="{ background: scheme.swatch }"></span>
          <span>{{ scheme.name }}</span>
        </button>
      </div>
    </div>
  </n-popover>
</template>

<style scoped>
.m3-theme-panel { width: 320px; padding: 16px; }
.m3-theme-panel h3 { margin: 0 0 12px; font-size: 20px; font-weight: 400; }
.m3-theme-panel .label { margin: 14px 0 8px; font-size: 12px; opacity: .7; }
.mode-seg { display: grid; grid-template-columns: repeat(3, 1fr); gap: 2px; padding: 2px; border-radius: 999px; background: var(--m3-surface-container); }
.mode-seg button { height: 32px; border: 0; border-radius: 10px; background: transparent; color: var(--m3-on-surface-variant); cursor: pointer; font-size: 13px; font-weight: 500; transition: background-color .22s cubic-bezier(.2,0,0,1), border-radius .22s cubic-bezier(.2,0,0,1), color .22s cubic-bezier(.2,0,0,1); }
.mode-seg button.on { border-radius: 999px; background: var(--m3-primary-container); color: var(--m3-on-primary-container); }
.scheme-grid { display: grid; grid-template-columns: 1fr 1fr; gap: 8px; }
/* 选中不描边：换底层的色调，勾选项与外层胶囊不抢注意力 */
.scheme-card { display: flex; align-items: center; gap: 10px; height: 52px; padding: 0 12px; border: 0; border-radius: 12px; background: var(--m3-surface-container); color: var(--m3-on-surface); cursor: pointer; text-align: left; transition: background-color .22s cubic-bezier(.2,0,0,1); }
.scheme-card:hover { background: var(--m3-surface-high); }
.scheme-card.on { background: var(--m3-secondary-container); color: var(--m3-on-secondary-container); font-weight: 500; }
.scheme-card .sw { width: 22px; height: 22px; border-radius: 50%; }
</style>
