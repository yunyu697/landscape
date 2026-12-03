<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { useMessage } from "naive-ui";
import { useRoute, useRouter } from "vue-router";

import {
  get_logs,
  get_status,
  start_app,
  stop_app,
  type AppKind,
  type AppRuntimeStatus,
} from "@/api/apps";
import { useAppsCatalog } from "@/stores/apps_catalog";
import AppDrawer from "@/components/apps/AppDrawer.vue";
import MihomoInsight from "@/views/apps/MihomoInsight.vue";

const props = defineProps<{ kind: AppKind }>();

const { t } = useI18n();
const route = useRoute();
const router = useRouter();
const message = useMessage();
const catalog = useAppsCatalog();

const status = ref<AppRuntimeStatus | null>(null);
const busy = ref(false);

const summary = computed(() => catalog.apps.find((a) => a.kind === props.kind));

/** 五态：跑没跑 → 装没装（没装再看有没有残留配置）→ 启用没 */
const installed = computed(() => status.value?.installed ?? summary.value?.installed ?? false);
const phase = computed(() => {
  if (status.value?.active) return "running";
  if (!installed.value) return summary.value?.configured ? "residual" : "absent";
  if (summary.value?.enabled) return "enabled";
  return "stopped";
});
const running = computed(() => phase.value === "running");

const TABS = ["insight", "settings", "rules", "config", "log"] as const;
type TabId = (typeof TABS)[number];
const tabs = computed(() => TABS.map((id) => ({ id, label: t(`apps.sec_${id}`) })));
// 信息面只在跑起来之后才有内容，未运行时直接置灰，默认落到设置
const tabOff = (id: TabId) => id === "insight" && !running.value;

const tab = ref<TabId>((route.query.tab as TabId) || "insight");

watch(
  () => route.query.tab,
  (v) => {
    if (typeof v === "string" && (TABS as readonly string[]).includes(v)) tab.value = v as TabId;
  },
);

function pick(id: TabId) {
  if (tabOff(id)) return;
  tab.value = id;
  router.replace({ query: { ...route.query, tab: id } });
}

// 掉线之后停在信息面会很空，自动退到设置
watch(running, (on) => {
  if (!on && tab.value === "insight") pick("settings");
});

async function refresh() {
  try {
    status.value = await get_status(props.kind);
  } catch {
    status.value = null;
  }
  await catalog.LOAD(true);
}

async function toggle() {
  busy.value = true;
  try {
    if (running.value) {
      await stop_app(props.kind);
      message.success(t("apps.stop_ok"));
    } else {
      const r: any = await start_app(props.kind);
      if (r?.login && r.login.ok === false) message.warning(String(r.login.detail ?? ""));
      else message.success(t("apps.start_ok"));
      // 停用时置灰的引用只有等这一刻才放回去：启动失败时后端会留下 pending。
      const restored = r?.impact_restore?.restored ?? 0;
      if (restored > 0) message.info(t("apps.impact_restored", { n: restored }));
      const waiting = r?.impact_pending ?? 0;
      if (waiting > 0) message.warning(t("apps.impact_pending", { n: waiting }));
    }
  } catch (e: any) {
    const msg = e?.response?.data ?? e?.message ?? String(e);
    message.error(typeof msg === "string" ? msg : JSON.stringify(msg));
  } finally {
    busy.value = false;
    await refresh();
  }
}

// ---------------------------------------------------------------- 日志
const logText = ref("");
const follow = ref(true);
let logTimer: ReturnType<typeof setInterval> | undefined;

async function loadLogs() {
  if (!follow.value) return;
  try {
    logText.value = await get_logs(props.kind, 200);
  } catch {
    // 日志拿不到不该打扰用户，面板里留空即可
  }
}

watch(
  () => tab.value === "log",
  (on) => {
    if (on) {
      loadLogs();
      logTimer = setInterval(loadLogs, 3000);
    } else if (logTimer) {
      clearInterval(logTimer);
      logTimer = undefined;
    }
  },
);

onBeforeUnmount(() => {
  if (logTimer) clearInterval(logTimer);
});

refresh();
</script>

<template>
  <div class="app-page">
    <header class="app-head">
      <div class="app-head__id">
        <h2>{{ t(`routes.app-${kind === "sing-box" ? "singbox" : kind}`) }}</h2>
        <span class="app-head__chip" :class="`is-${phase}`">{{ t(`apps.state_${phase}`) }}</span>
        <span v-if="status?.version" class="app-head__meta" :title="status.version">
          {{ (status.version.match(/\bv?\d+\.\d+\.\d+\b/) ?? [status.version])[0] }}
        </span>
        <span v-if="status?.listen" class="app-head__meta">{{ t("apps.drawer.listening", { addr: status.listen }) }}</span>
      </div>
      <div class="app-head__act">
        <n-button
          size="small"
          class="app-act"
          :type="running ? 'default' : 'primary'"
          :disabled="phase === 'absent' || phase === 'residual'"
          :loading="busy"
          @click="toggle"
        >
          {{ running ? t("apps.stop") : t("apps.start") }}
        </n-button>
      </div>
    </header>

    <!-- 分区：M3 一级页签，下面挂的全部是这个应用自己的事 -->
    <nav class="tabs" role="tablist" :aria-label="t('apps.sec_settings')">
      <button
        v-for="item in tabs"
        :key="item.id"
        role="tab"
        class="tabs__item"
        :class="{ 'is-on': tab === item.id }"
        :aria-selected="tab === item.id"
        :disabled="tabOff(item.id)"
        :tabindex="tab === item.id ? 0 : -1"
        @click="pick(item.id)"
      >
        {{ item.label }}
      </button>
    </nav>

    <div class="panels">
      <section v-if="tab === 'insight'" class="panel" role="tabpanel">
        <MihomoInsight v-if="kind === 'mihomo' && running" />
        <p v-else-if="kind !== 'mihomo'" class="panel-empty">{{ t("apps.sec_insight_na") }}</p>
        <p v-else class="panel-empty">{{ t("apps.sec_insight_off") }}</p>
      </section>

      <section v-else-if="tab === 'settings'" class="panel" role="tabpanel">
        <AppDrawer inline only="settings" :show="true" :kind="kind" @saved="refresh" />
      </section>

      <section v-else-if="tab === 'rules'" class="panel" role="tabpanel">
        <AppDrawer inline only="rules" :show="true" :kind="kind" @saved="refresh" />
      </section>

      <section v-else-if="tab === 'config'" class="panel" role="tabpanel">
        <AppDrawer inline only="config" :show="true" :kind="kind" @saved="refresh" />
      </section>

      <section v-else class="panel" role="tabpanel">
        <div class="log-tools">
          <n-checkbox v-model:checked="follow">{{ t("apps.log_follow") }}</n-checkbox>
          <n-button size="tiny" quaternary @click="logText = ''">{{ t("apps.log_clear") }}</n-button>
        </div>
        <pre v-if="logText.trim()" class="log-box">{{ logText }}</pre>
        <p v-else class="panel-empty">{{ t("apps.log_empty") }}</p>
      </section>
    </div>
  </div>
</template>

<style scoped>
.app-page {
  flex: 1;
  display: flex;
  flex-direction: column;
  gap: 16px;
  padding: 24px;
  min-width: 0;
  min-height: 0;
  overflow-y: auto;
}
.app-head {
  flex: 0 0 auto;
  display: flex;
  align-items: flex-end;
  justify-content: space-between;
  gap: 16px;
  flex-wrap: wrap;
}
.app-head__id {
  display: flex;
  align-items: baseline;
  gap: 10px;
  flex-wrap: wrap;
}
.app-head__id h2 {
  margin: 0;
  font-size: 24px;
  font-weight: 600;
}
.app-head__chip {
  padding: 5px 12px;
  border-radius: 999px;
  font-size: 12px;
  font-weight: 500;
  line-height: 1.2;
  background: var(--m3-surface-high);
  color: var(--m3-on-surface-variant);
}
.app-head__chip.is-running {
  background: color-mix(in srgb, var(--m3-success, #2f9e44) 16%, var(--m3-surface-lowest));
  color: color-mix(in srgb, var(--m3-success, #2f9e44) 72%, #000);
}
.app-head__chip.is-enabled {
  background: color-mix(in srgb, #b26a00 16%, var(--m3-surface-lowest));
  color: #7a4a00;
}
/* 只剩一份配置：与列表页同一个记号，加一圈细边 */
.app-head__chip.is-residual {
  box-shadow: inset 0 0 0 1px var(--m3-outline-variant);
}
.app-head__meta {
  color: var(--m3-on-surface-variant);
  font-size: 12px;
}
.app-act {
  border-radius: 12px;
}
/* M3 primary tabs：下划线指示条，不用胶囊——胶囊留给抽屉里的分段控件 */
.tabs {
  display: flex;
  gap: 4px;
  flex: 0 0 auto;
  border-bottom: 1px solid var(--m3-outline-variant);
  overflow-x: auto;
  scrollbar-width: none;
}
.tabs::-webkit-scrollbar {
  display: none;
}
.tabs__item {
  position: relative;
  flex: 0 0 auto;
  height: 48px;
  padding: 0 16px;
  border: 0;
  background: transparent;
  color: var(--m3-on-surface-variant);
  font-size: 14px;
  font-weight: 500;
  cursor: pointer;
  border-radius: 3px 3px 0 0;
}
.tabs__item:hover:not(:disabled) {
  background: color-mix(in srgb, var(--m3-on-surface) 6%, transparent);
}
.tabs__item.is-on {
  color: var(--m3-primary);
  font-weight: 600;
}
.tabs__item.is-on::after {
  content: "";
  position: absolute;
  left: 0;
  right: 0;
  bottom: -1px;
  height: 3px;
  border-radius: 3px 3px 0 0;
  background: var(--m3-primary);
}
.tabs__item:disabled {
  opacity: 0.38;
  cursor: not-allowed;
}
.panels {
  flex: 1 0 auto;
  min-width: 0;
}
.panel {
  min-width: 0;
}
.panel-empty {
  margin: 0;
  padding: 40px 0;
  text-align: center;
  color: var(--m3-on-surface-variant);
}
.log-tools {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  margin-bottom: 10px;
}
.log-box {
  margin: 0;
  padding: 12px 14px;
  max-height: 60vh;
  overflow: auto;
  border-radius: 12px;
  background: var(--m3-surface-container);
  font-size: 12px;
  line-height: 1.6;
  white-space: pre-wrap;
  word-break: break-all;
}
@media (max-width: 700px) {
  .app-page {
    padding: 16px;
  }
  .tabs {
    margin-inline: -16px;
    padding-inline: 16px;
  }
}
</style>
