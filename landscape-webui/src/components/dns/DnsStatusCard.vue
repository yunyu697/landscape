<script setup lang="ts">
import { ref, computed, onMounted, watch } from "vue";
import SampleStatus from "@/components/sysinfo/SampleStatus.vue";
import { dnsLatencyStats } from "@/components/metric/dns/latencyStats";
import { useI18n } from "vue-i18n";
import {
  useThemeVars,
  NGrid,
  NStatistic,
  NText,
  NNumberAnimation,
  NIcon,
  NTooltip,
} from "naive-ui";
import { Refresh, HelpCircleOutline } from "@vicons/ionicons5";

import type { DnsLightweightSummaryResponse } from "@landscape-router/types/api/schemas";
import { get_dns_lightweight_summary } from "@/api/metric/dns";
import DnsRuleDrawer from "@/components/dns/DnsRuleDrawer.vue";
import WanIpRuleDrawer from "@/components/flow/wan/WanIpRuleDrawer.vue";
const themeVars = useThemeVars();
const { t } = useI18n();

const props = defineProps<{
  startTime?: number;
  compact?: boolean;
}>();

const summary = ref<DnsLightweightSummaryResponse | null>(null);
// 延迟统计只覆盖"要走上游解析"的查询；零流量或全命中缓存时后端回 0.0，
// 直接显示成 "0.0 ms" 会被读成"延迟极低"，改显示 —（与命中率同口径，LS-38）。
const latencyEmpty = computed(() => {
  const s = summary.value;
  if (!s) return true;
  if (s.total_effective_queries === 0) return true;
  return s.total_queries > 0 && s.cache_hit_count >= s.total_queries;
});
// 拦截率的基数是总查询量，零查询时 0/0 不能被算成 "0.0%"。
const blockEmpty = computed(
  () => !summary.value || summary.value.total_queries === 0,
);
const loading = ref(true);
const failed = ref(false);
const updatedAt = ref<number>();

const show_rule_drawer = ref(false);
const show_ip_rule = ref(false);

let requestId = 0;
const loadSummary = async () => {
  const id = ++requestId;
  loading.value = true;
  try {
    const result = await get_dns_lightweight_summary({
      start_time: props.startTime ?? 0,
      end_time: 0,
    });
    if (requestId === id) {
      summary.value = result;
      updatedAt.value = Date.now();
      failed.value = false;
    }
  } catch {
    if (requestId === id) failed.value = true;
  } finally {
    if (requestId === id) loading.value = false;
  }
};

watch(() => props.startTime, loadSummary);

onMounted(() => {
  loadSummary();
});

const calculatePercentFromValues = (
  hit: number | undefined,
  total: number | undefined,
) => {
  if (hit === undefined || total === undefined || total === 0) return null;
  return Number(((hit / total) * 100).toFixed(1));
};

const calculatePercent = (count: number) => {
  if (!summary.value || summary.value.total_queries === 0) return 0;
  return Number(((count / summary.value.total_queries) * 100).toFixed(1));
};

defineExpose({ refresh: loadSummary });
</script>

<template>
  <n-card class="dns-status-card">
    <template #header>
      <span>
        DNS
        <span class="ov-note">{{ t("metric.dns.dash.recent_5m") }}</span>
      </span>
    </template>
    <template #header-extra>
      <n-flex v-if="!compact" :size="6" align="center">
        <n-tooltip trigger="hover">
          <template #trigger>
            <n-button
              size="tiny"
              secondary
              circle
              :loading="loading"
              :aria-label="t('common.refresh')"
              @click="loadSummary"
            >
              <template #icon>
                <n-icon><Refresh /></n-icon>
              </template>
            </n-button>
          </template>
          {{ t("metric.dns.dash.refresh") || "Refresh" }}
        </n-tooltip>
        <n-button size="tiny" secondary @click="show_rule_drawer = true">
          {{ t("metric.dns.dash.rules") }}
        </n-button>
        <n-button size="tiny" secondary @click="show_ip_rule = true">
          {{ t("metric.dns.dash.ip_rules") }}
        </n-button>
      </n-flex>
    </template>

    <SampleStatus
      :failed="failed"
      :updated-at="updatedAt"
      @retry="loadSummary"
    />
    <div v-if="compact && summary">
      <strong class="overview-value">{{
        summary.total_queries.toLocaleString()
      }}</strong>
      <n-text depth="3" class="query-label">{{
        t("metric.dns.dash.total_queries")
      }}</n-text>
    </div>
    <template v-else-if="summary">
      <div class="ov-metrics">
        <div class="ov-metric">
          <div class="k">{{ t("metric.dns.dash.total_queries") }}</div>
          <div class="v">
            <n-tooltip trigger="hover">
              <template #trigger>
                <span>{{ summary.total_queries.toLocaleString() }}</span>
              </template>
              NX: {{ summary.nxdomain_count || 0 }} / Err:
              {{ summary.error_count || 0 }}
            </n-tooltip>
          </div>
        </div>

        <div class="ov-metric">
          <div class="k">
            {{ t("metric.dns.dash.cache_hit_rate_short") }}
            <n-tooltip trigger="hover" :width="240">
              <template #trigger>
                <n-icon size="13" depth="3" style="cursor: help">
                  <HelpCircleOutline />
                </n-icon>
              </template>
              {{ t("metric.dns.dash.cache_hit_tip") }}
            </n-tooltip>
          </div>
          <div
            v-if="
              calculatePercentFromValues(
                summary.cache_hit_count,
                summary.total_effective_queries,
              ) !== null
            "
            class="v"
          >
            {{
              calculatePercentFromValues(
                summary.cache_hit_count,
                summary.total_effective_queries,
              )
            }}<span class="u">%</span>
          </div>
          <div v-else class="v empty">—</div>
        </div>

        <div class="ov-metric">
          <div class="k">{{ t("metric.dns.dash.block_rate") }}</div>
          <div v-if="!blockEmpty" class="v">
            {{ calculatePercent(summary.block_count || 0)
            }}<span class="u">%</span>
          </div>
          <n-tooltip v-else trigger="hover" :width="260">
            <template #trigger>
              <div class="v empty">—</div>
            </template>
            {{ t("metric.dns.dash.latency_na_tip") }}
          </n-tooltip>
        </div>
      </div>

      <div class="ov-kv">
        <div v-for="stat in dnsLatencyStats" :key="stat.field">
          <div class="k">{{ t(stat.label) }}</div>
          <div
            class="v mono"
            :style="latencyEmpty ? undefined : { color: themeVars[stat.color] }"
          >
            <n-tooltip v-if="latencyEmpty" trigger="hover" :width="260">
              <template #trigger>
                <span class="stat-empty">—</span>
              </template>
              {{ t("metric.dns.dash.latency_na_tip") }}
            </n-tooltip>
            <span v-else>{{ (summary[stat.field] ?? 0).toFixed(1) }} ms</span>
          </div>
        </div>
      </div>
    </template>

    <DnsRuleDrawer v-model:show="show_rule_drawer" />
    <WanIpRuleDrawer v-model:show="show_ip_rule" />
  </n-card>
</template>

<style scoped>
:deep(.n-statistic__label) {
  white-space: nowrap;
}
.query-label {
  display: block;
  font-size: 12px;
}
.no-data-text {
  font-size: 11px;
}
.stat-empty {
  cursor: help;
  opacity: 0.38;
}
</style>
