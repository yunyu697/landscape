<script setup lang="ts">
import { useI18n } from "vue-i18n";
import { computed } from "vue";
import { useRouter } from "vue-router";
import { useThemeVars } from "naive-ui";
import { ChartLine } from "@vicons/carbon";
import SampleStatus from "./SampleStatus.vue";
import { useFetchIntervalStore } from "@/stores/fetch_interval";
import { useSysInfo } from "@/stores/systeminfo";

import { useCapabilityStore } from "@/stores/capability";
const capabilities = useCapabilityStore();
const sysinfo = useSysInfo();
const polling = useFetchIntervalStore();
const router = useRouter();
defineProps<{ compact?: boolean }>();
const { t } = useI18n({ useScope: "global" });
const themeVars = useThemeVars();

// Format bytes to GB with 2 decimal places
const formatGB = (bytes: number) => (bytes / 1024 / 1024 / 1024).toFixed(2);

// Memory data
const memData = computed(() => {
  const mem = sysinfo.router_status.mem;
  return {
    total: formatGB(mem.total_mem),
    used: formatGB(mem.used_mem),
    free: formatGB(mem.total_mem - mem.used_mem),
    percentage: mem.total_mem > 0 ? (mem.used_mem / mem.total_mem) * 100 : 0,
  };
});

// Swap data
const swapData = computed(() => {
  const mem = sysinfo.router_status.mem;
  return {
    total: formatGB(mem.total_swap),
    used: formatGB(mem.used_swap),
    free: formatGB(mem.total_swap - mem.used_swap),
    percentage: mem.total_swap > 0 ? (mem.used_swap / mem.total_swap) * 100 : 0,
    enabled: mem.total_swap > 0,
  };
});

// Get color based on usage percentage
const getUsageColor = (percentage: number) => {
  if (percentage >= 90) return themeVars.value.errorColor;
  if (percentage >= 70) return themeVars.value.warningColor;
  return "var(--m3-primary)";
};
</script>

<template>
  <n-card>
    <template #header>
      <span>
        {{ t("sysinfo.mem") }}
        <span class="ov-note">{{ memData.used }} / {{ memData.total }} GB</span>
      </span>
    </template>
    <template #header-extra>
      <n-tooltip v-if="capabilities.HAS('mem_track')" trigger="hover">
        <template #trigger>
          <n-button
            quaternary
            circle
            size="tiny"
            :aria-label="t('self_monitor.mem.title')"
            @click="router.push('/self-monitor/memory')"
          >
            <template #icon>
              <n-icon><ChartLine /></n-icon>
            </template>
          </n-button>
        </template>
        {{ t("self_monitor.mem.title") }}
      </n-tooltip>
    </template>

    <SampleStatus
      :failed="sysinfo.sampleFailed"
      :updated-at="sysinfo.lastSampleAt"
      @retry="polling.refreshNow"
    />
    <template v-if="sysinfo.lastSampleAt !== undefined">
      <div v-if="compact">
        <strong class="overview-value"
          >{{ memData.percentage.toFixed(1) }}%</strong
        >
        <div class="overview-meter" aria-hidden="true">
          <span
            :style="{
              width: memData.percentage + '%',
              background: getUsageColor(memData.percentage),
            }"
          />
        </div>
      </div>
      <template v-else>
        <div class="ov-row">
          <span class="nm">{{ t("sysinfo.memory_usage") }}</span>
          <div class="ov-bar" aria-hidden="true">
            <i
              :style="{
                width: Math.max(2, memData.percentage) + '%',
                background: getUsageColor(memData.percentage),
              }"
            />
          </div>
          <span class="pc">{{ memData.percentage.toFixed(1) }}%</span>
        </div>
        <div class="ov-kv">
          <div>
            <div class="k">{{ t("sysinfo.used") }}</div>
            <div class="v mono">{{ memData.used }} GB</div>
          </div>
          <div>
            <div class="k">{{ t("sysinfo.total") }}</div>
            <div class="v mono">{{ memData.total }} GB</div>
          </div>
          <div>
            <div class="k">{{ t("sysinfo.free") }}</div>
            <div class="v mono">{{ memData.free }} GB</div>
          </div>
        </div>

        <div class="ov-row">
          <span class="nm">{{ t("sysinfo.swap_usage") }}</span>
          <div
            class="ov-bar"
            :class="{ muted: !swapData.enabled }"
            aria-hidden="true"
          >
            <i
              v-if="swapData.enabled"
              :style="{
                width: Math.max(2, swapData.percentage) + '%',
                background: getUsageColor(swapData.percentage),
              }"
            />
          </div>
          <span class="pc">
            {{ swapData.enabled ? swapData.percentage.toFixed(1) + "%" : "--" }}
          </span>
        </div>
        <div class="ov-kv">
          <div>
            <div class="k">{{ t("sysinfo.used") }}</div>
            <div class="v mono">
              {{ swapData.enabled ? swapData.used + " GB" : "--" }}
            </div>
          </div>
          <div>
            <div class="k">{{ t("sysinfo.total") }}</div>
            <div class="v mono">
              {{ swapData.enabled ? swapData.total + " GB" : "--" }}
            </div>
          </div>
          <div>
            <div class="k">{{ t("sysinfo.free") }}</div>
            <div class="v mono">
              {{ swapData.enabled ? swapData.free + " GB" : "--" }}
            </div>
          </div>
        </div>
      </template>
    </template>
  </n-card>
</template>

<style scoped>
.usage-bar-container {
  height: 12px;
  background-color: rgba(128, 128, 128, 0.1);
  border-radius: 6px;
  overflow: hidden;
  position: relative;
}

.usage-bar-container.disabled {
  opacity: 0.5;
}

.usage-bar-fill {
  height: 100%;
  border-radius: 6px;
  transition:
    width 0.3s ease,
    background-color 0.3s ease;
  min-width: 4px;
}

/* Dark mode support */
:global(.n-config-provider--dark) .usage-bar-container {
  background-color: rgba(255, 255, 255, 0.08);
}
</style>
