<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { usePreferenceStore } from "@/stores/preference";
import { useLoginBgStore } from "@/stores/login_bg";
import { LOGIN_BG_MODES, type LoginBgMode } from "@/lib/loginBgPrefs";
import { drawLoginBackdrop, stopLoginBackdrop } from "@/lib/loginBackdrop";
import { M3_SCHEMES, type M3SchemeId, type M3ThemeMode } from "@/theme/m3";
import type { SkinId } from "@/theme/hig";
import type { IconRole } from "@/icons/lucide.gen";
import AppIcon from "@/components/icons/AppIcon.vue";

const { t } = useI18n();
const pref = usePreferenceStore();
const store = pref as any;
const themeMode = computed<M3ThemeMode>(() => store.themeMode);
const colorScheme = computed(() => store.colorScheme as M3SchemeId);
const currentSkin = computed<SkinId>(() => (store.skin as SkinId) ?? "hig");
const skins: { id: SkinId; label: string }[] = [
  { id: "hig", label: "HIG" },
  { id: "m3", label: "M3" },
];

const bg = useLoginBgStore();
const bgCfg = computed(() => bg.cfg);
const bgHint = computed(() => {
  const hintKey = LOGIN_BG_MODES.find((m) => m.id === bgCfg.value.mode)?.hintKey;
  return hintKey ? t(hintKey) : "";
});

const modes: { id: M3ThemeMode; labelKey: string }[] = [
  { id: "light", labelKey: "common.theme.light" },
  { id: "dark", labelKey: "common.theme.dark" },
  { id: "system", labelKey: "common.theme.system" },
];

const currentScheme = computed(() => colorScheme.value);
/** 触发器显示的是「点下去会切到哪」：暗色给太阳，跟随系统给显示器，其余给月亮。 */
const triggerIcon = computed<IconRole>(() => {
  if (themeMode.value === "dark") return "sun";
  if (themeMode.value === "system") return "monitor";
  return "moon";
});

function setBgMode(id: LoginBgMode) {
  bg.save({ ...bgCfg.value, mode: id });
}

// 拖动时只改本地值，松手（change）才写后端，避免一拖几十次请求
function commitBg() {
  bg.save({ ...bgCfg.value });
}

// ---- 面板里的实时预览 ----------------------------------------------------
// 只在面板打开时跑；打开状态由 popover 的 v-model:show 驱动。
const showPanel = ref(false);
const preview = ref<HTMLCanvasElement | null>(null);

function paintPreview() {
  if (!showPanel.value || !preview.value) return;
  drawLoginBackdrop(preview.value, bgCfg.value);
}

watch(
  () => [showPanel.value, bgCfg.value.mode, bgCfg.value.density, bgCfg.value.speed, bgCfg.value.lines, bgCfg.value.glow],
  () => {
    if (showPanel.value) requestAnimationFrame(paintPreview);
  },
);

watch(showPanel, (on) => {
  if (!on) stopLoginBackdrop();
});

onBeforeUnmount(() => stopLoginBackdrop());
</script>

<template>
  <n-popover
    v-model:show="showPanel"
    trigger="click"
    placement="bottom-end"
    :show-arrow="false"
    style="padding: 0"
  >
    <template #trigger>
      <n-button
        quaternary
        circle
        class="header-action"
        :title="t('common.theme.title')"
        :aria-label="t('common.theme.title')"
      >
        <template #icon>
          <AppIcon :role="triggerIcon" :size="18" />
        </template>
      </n-button>
    </template>
    <div class="m3-theme-panel">
      <h3>{{ t("common.theme.title") }}</h3>
      <p class="label">{{ t("common.theme.appearance") }}</p>
      <div class="mode-seg">
        <button
          v-for="mode in modes"
          :key="mode.id"
          :class="{ on: themeMode === mode.id }"
          @click="pref.setThemeMode(mode.id)"
        >
          {{ t(mode.labelKey) }}
        </button>
      </div>
      <p class="label">{{ t("common.theme.skin") }}</p>
      <div class="mode-seg">
        <button
          v-for="s in skins"
          :key="s.id"
          :class="{ on: currentSkin === s.id }"
          @click="pref.setSkin(s.id)"
        >
          {{ s.label }}
        </button>
      </div>
      <template v-if="currentSkin === 'm3'">
        <p class="label">{{ t("common.theme.scheme") }}</p>
        <div class="scheme-grid">
          <button
            v-for="scheme in M3_SCHEMES"
            :key="scheme.id"
            class="scheme-card"
            :class="{ on: currentScheme === scheme.id }"
            @click="pref.setColorScheme(scheme.id)"
          >
            <span class="sw" :style="{ background: scheme.swatch }"></span>
            <span>{{ t(scheme.nameKey) }}</span>
          </button>
        </div>
      </template>
      <p v-else class="hint">{{ t("common.theme.scheme_hig_hint") }}</p>

      <p class="label label-row">
        <span>{{ t("common.theme.login_bg") }}</span>
        <span class="saving" v-if="bg.saving">{{ t("common.theme.saving") }}</span>
      </p>
      <div class="bg-modes">
        <button
          v-for="m in LOGIN_BG_MODES"
          :key="m.id"
          :class="{ on: bgCfg.mode === m.id }"
          @click="setBgMode(m.id)"
        >
          {{ t(m.nameKey) }}
        </button>
      </div>
      <p class="hint">{{ bgHint }}</p>
      <canvas ref="preview" class="preview" aria-hidden="true"></canvas>

      <template v-if="bgCfg.mode !== 'off'">
        <label class="slider-row">
          <span>{{ t("common.theme.density") }}</span>
          <input v-model.number="bg.cfg.density" type="range" min="0.3" max="2" step="0.1" @change="commitBg" />
          <em>{{ bgCfg.density.toFixed(1) }}×</em>
        </label>
        <label class="slider-row">
          <span>{{ t("common.theme.speed") }}</span>
          <input v-model.number="bg.cfg.speed" type="range" min="0" max="2" step="0.1" @change="commitBg" />
          <em>{{ bgCfg.speed === 0 ? t("common.theme.still") : bgCfg.speed.toFixed(1) + "×" }}</em>
        </label>
        <label class="slider-row">
          <span>{{ t("common.theme.lines") }}</span>
          <input v-model.number="bg.cfg.lines" type="range" min="0" max="1.6" step="0.1" @change="commitBg" />
          <em>{{ bgCfg.lines.toFixed(1) }}</em>
        </label>
        <label class="slider-row">
          <span>{{ t("common.theme.glow") }}</span>
          <input v-model.number="bg.cfg.glow" type="range" min="0" max="2" step="0.1" @change="commitBg" />
          <em>{{ bgCfg.glow.toFixed(1) }}</em>
        </label>
      </template>
    </div>
  </n-popover>
</template>

<style scoped>
.m3-theme-panel { width: 320px; padding: 16px; }
.m3-theme-panel h3 { margin: 0 0 12px; font-size: 20px; font-weight: 400; }
.m3-theme-panel .label { margin: 14px 0 8px; font-size: 12px; opacity: .7; }
.label-row { display: flex; align-items: center; justify-content: space-between; }
.saving { font-size: 11px; opacity: .75; }
.mode-seg { display: grid; grid-template-columns: repeat(3, 1fr); gap: 2px; padding: 2px; border-radius: 999px; background: var(--m3-surface-container); }
.mode-seg button { height: 32px; border: 0; border-radius: 10px; background: transparent; color: var(--m3-on-surface-variant); cursor: pointer; font-size: 13px; font-weight: 500; transition: background-color .22s cubic-bezier(.2,0,0,1), border-radius .22s cubic-bezier(.2,0,0,1), color .22s cubic-bezier(.2,0,0,1); }
.mode-seg button.on { border-radius: 999px; background: var(--m3-primary-container); color: var(--m3-on-primary-container); }
.scheme-grid { display: grid; grid-template-columns: 1fr 1fr; gap: 8px; }
/* 选中不描边：换底层的色调，勾选项与外层胶囊不抢注意力 */
.scheme-card { display: flex; align-items: center; gap: 10px; height: 52px; padding: 0 12px; border: 0; border-radius: 12px; background: var(--m3-surface-container); color: var(--m3-on-surface); cursor: pointer; text-align: left; transition: background-color .22s cubic-bezier(.2,0,0,1); }
.scheme-card:hover { background: var(--m3-surface-high); }
.scheme-card.on { background: var(--m3-secondary-container); color: var(--m3-on-secondary-container); font-weight: 500; }
.scheme-card .sw { width: 22px; height: 22px; border-radius: 50%; }

.bg-modes { display: flex; flex-wrap: wrap; gap: 6px; }
.bg-modes button { height: 28px; padding: 0 10px; border: 0; border-radius: 999px; background: var(--m3-surface-container); color: var(--m3-on-surface-variant); font-size: 12px; cursor: pointer; transition: background-color .2s, color .2s; }
.bg-modes button:hover { background: var(--m3-surface-high); }
.bg-modes button.on { background: var(--m3-primary-container); color: var(--m3-on-primary-container); font-weight: 500; }
.hint { margin: 8px 0 4px; font-size: 11px; line-height: 1.5; opacity: .6; }

.preview { display: block; width: 100%; height: 96px; margin: 6px 0 4px; border-radius: 12px; background: var(--m3-surface-container); }

.slider-row { display: grid; grid-template-columns: 30px 1fr 42px; align-items: center; gap: 8px; height: 30px; font-size: 12px; color: var(--m3-on-surface-variant); }
.slider-row em { font-style: normal; text-align: right; opacity: .7; font-variant-numeric: tabular-nums; }
.slider-row input[type="range"] { -webkit-appearance: none; appearance: none; width: 100%; height: 3px; border-radius: 999px; background: var(--m3-surface-high); outline: none; }
.slider-row input[type="range"]::-webkit-slider-thumb { -webkit-appearance: none; appearance: none; width: 14px; height: 14px; border-radius: 50%; background: var(--m3-primary); cursor: pointer; border: 0; }
.slider-row input[type="range"]::-moz-range-thumb { width: 14px; height: 14px; border: 0; border-radius: 50%; background: var(--m3-primary); cursor: pointer; }
</style>
