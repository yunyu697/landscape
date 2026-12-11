<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import type { LandscapeSystemInfo } from "@landscape-router/types/api/schemas";
import {
  get_service_state,
  get_sysinfo,
  type LandscapeUnitState,
} from "@/api/sys";
import {
  get_insight,
  list_apps,
  type AppInsight,
  type AppSummary,
} from "@/api/apps";
import { useSysInfo } from "@/stores/systeminfo";

const { t } = useI18n({ useScope: "global" });
const sysinfo = useSysInfo();

/* 概览顶部四张 stat 卡：只放真机已有的字段，缺数据就显示 —，不编造。 */
const info = ref<LandscapeSystemInfo>({
  host_name: undefined,
  system_name: undefined,
  kernel_version: undefined,
  os_version: undefined,
  landscape_version: "",
  cpu_arch: "",
  start_at: 0,
});
const mihomo = ref<AppInsight>();
const service = ref<LandscapeUnitState>();
const apps = ref<AppSummary[]>([]);
const now = ref(Date.now());
let tick: ReturnType<typeof setInterval> | undefined;
let pollTimer: ReturnType<typeof setInterval> | undefined;

async function load() {
  try {
    info.value = await get_sysinfo();
  } catch {
    // 后端没起来时保持空态：概览不该因为一张卡报错整屏空白
  }
  try {
    mihomo.value = await get_insight("mihomo");
  } catch {
    mihomo.value = undefined;
  }
  try {
    service.value = await get_service_state();
  } catch {
    service.value = undefined;
  }
  try {
    apps.value = await list_apps();
  } catch {
    apps.value = [];
  }
}

onMounted(() => {
  load();
  tick = setInterval(() => (now.value = Date.now()), 1000);
  pollTimer = setInterval(load, 20000);
});
onBeforeUnmount(() => {
  if (tick) clearInterval(tick);
  if (pollTimer) clearInterval(pollTimer);
});

const uptime = computed(() => {
  if (!info.value.start_at) return null;
  const s = Math.max(
    0,
    Math.floor((now.value - info.value.start_at * 1000) / 1000),
  );
  const d = Math.floor(s / 86400);
  const h = Math.floor((s % 86400) / 3600);
  const m = Math.floor((s % 3600) / 60);
  if (d > 0) return { v: `${d}`, u: t("sysinfo.day_hour", { h }) };
  if (h > 0) return { v: `${h}`, u: t("sysinfo.hour_min", { m }) };
  return { v: `${m}`, u: t("sysinfo.minute") };
});

const startedAt = computed(() => {
  if (!info.value.start_at) return "--";
  const d = new Date(info.value.start_at * 1000);
  const p = (n: number) => String(n).padStart(2, "0");
  return `${p(d.getMonth() + 1)}-${p(d.getDate())} ${p(d.getHours())}:${p(d.getMinutes())}`;
});

const degraded = computed(() => sysinfo.sampleFailed);

/* systemctl 的原始输出是英文短标签，这里只做词表映射，不猜状态。 */
const serviceState = computed(() => {
  const active = service.value?.active;
  if (!active || active === "unknown") return t("sysinfo.state_unknown");
  if (active === "active") return t("sysinfo.state_running");
  if (active === "inactive" || active === "failed")
    return t("sysinfo.state_stopped");
  return active.toUpperCase();
});

const serviceHealthy = computed(() => service.value?.active === "active");

/* 应用就绪：启用且在跑，两个口径都给，避免「已启用但没起来」被算成就绪。 */
const appReady = computed(() => ({
  ready: apps.value.filter((a) => a.enabled && a.running).length,
  enabled: apps.value.filter((a) => a.enabled).length,
}));

const serviceNote = computed(() => {
  if (degraded.value) return t("sysinfo.state_note_warn");
  if (!service.value) return "--";
  return t("sysinfo.state_note_service", {
    unit: service.value.unit.replace(/\.service$/, ""),
    ready: appReady.value.ready,
    total: appReady.value.enabled,
  });
});

const exitName = computed(() => (mihomo.value?.active ? "mihomo" : null));
const exitNote = computed(() => {
  if (!mihomo.value) return "--";
  if (!mihomo.value.active)
    return mihomo.value.reason || t("sysinfo.exit_none");
  return mihomo.value.selected || t("sysinfo.none_selected");
});

const uiVersion = __APP_VERSION__;
</script>

<template>
  <div class="pg-stats">
    <div class="pg-stat">
      <div class="tp">
        <span
          class="ico"
          :style="
            degraded || !serviceHealthy
              ? 'background:color-mix(in srgb, var(--hig-warn) 12%, transparent);color:var(--hig-warn)'
              : 'background:color-mix(in srgb, var(--hig-ok) 12%, transparent);color:var(--hig-ok)'
          "
        >
          <svg viewBox="0 0 24 24">
            <path d="M12 3 4 6v6c0 4.4 3.4 7.9 8 9 4.6-1.1 8-4.6 8-9V6z" />
          </svg>
        </span>
        <span class="k">{{ t("sysinfo.run_state") }}</span>
      </div>
      <div class="v">
        {{ degraded ? t("sysinfo.state_warn") : serviceState }}
      </div>
      <div class="f">
        {{ serviceNote }}
      </div>
    </div>

    <div class="pg-stat">
      <div class="tp">
        <span
          class="ico"
          style="
            background: color-mix(in srgb, var(--hig-accent) 12%, transparent);
            color: var(--hig-accent);
          "
        >
          <svg viewBox="0 0 24 24">
            <circle cx="12" cy="12" r="9" />
            <path d="M12 7v5l3 2" />
          </svg>
        </span>
        <span class="k">{{ t("sysinfo.uptime") }}</span>
      </div>
      <div class="v">
        <template v-if="uptime">
          {{ uptime.v }}<span class="u">{{ uptime.u }}</span>
        </template>
        <span v-else class="u">--</span>
      </div>
      <div class="f">{{ t("sysinfo.started_at") }} {{ startedAt }}</div>
    </div>

    <div class="pg-stat">
      <div class="tp">
        <span
          class="ico"
          style="
            background: color-mix(in srgb, var(--hig-accent) 12%, transparent);
            color: var(--hig-accent);
          "
        >
          <svg viewBox="0 0 24 24">
            <path d="m12 3 9 5-9 5-9-5z" />
            <path d="m3 12 9 5 9-5" />
            <path d="m3 16 9 5 9-5" />
          </svg>
        </span>
        <span class="k">{{ t("sysinfo.version") }}</span>
      </div>
      <div class="v">{{ info.landscape_version || "--" }}</div>
      <div class="f">
        {{ t("sysinfo.frontend") }} <span class="mono">{{ uiVersion }}</span>
      </div>
    </div>

    <div class="pg-stat">
      <div class="tp">
        <span
          class="ico"
          :style="
            exitName
              ? 'background:color-mix(in srgb, var(--hig-ok) 12%, transparent);color:var(--hig-ok)'
              : 'background:var(--hig-subtle);color:var(--hig-text2)'
          "
        >
          <svg viewBox="0 0 24 24">
            <path d="M4 12h12" />
            <path d="m12 7 5 5-5 5" />
            <path d="M20 5v14" />
          </svg>
        </span>
        <span class="k">{{ t("sysinfo.current_exit") }}</span>
      </div>
      <div class="v">
        {{ exitName || t("sysinfo.exit_none") }}
      </div>
      <div class="f">{{ exitNote }}</div>
    </div>
  </div>
</template>

<style scoped>
.mono {
  font-family: var(--font-mono);
  font-size: 12px;
}
</style>
