<script setup lang="ts">
import { computed } from "vue";
import { useI18n } from "vue-i18n";

import { HelpFilled } from "@vicons/carbon";
import type { IPV6PDPrefixStatus } from "@landscape-router/types/api/schemas";
import { useFrontEndStore } from "@/stores/front_end_config";
import { usePreferenceStore } from "@/stores/preference";
const prefStore = usePreferenceStore();
const { t } = useI18n();

const frontEndStore = useFrontEndStore();

interface Props {
  prefix_status: IPV6PDPrefixStatus;
  iface_name: string;
  show_action?: boolean;
}

const props = withDefaults(defineProps<Props>(), {
  show_action: false,
});

const emit = defineEmits(["refresh"]);

async function refresh() {
  emit("refresh");
}

const actualPrefix = computed(() => props.prefix_status.actual_prefix);
const validExpiry = computed(
  () =>
    actualPrefix.value.last_update_time +
    actualPrefix.value.valid_lifetime * 1000,
);

// WAN PD owns the acquired-prefix vs WAN-expectation verdict. LAN snapshot
// compatibility is intentionally reported by the LAN prefix-group UI instead.
const status = computed(() => {
  if (props.prefix_status.meets_expected_pd_len === true) {
    if (validExpiry.value > new Date().getTime()) {
      return true;
    }
  }

  return false;
});
</script>

<template>
  <n-card
    class="m3-detail-card"
    style="min-height: 224px"
    content-style="display: flex; flex-direction: column; gap: 14px; flex: 1; min-height: 0;"
    size="small"
    :hoverable="true"
  >
    <template #header>
      <StatusTitle :enable="status" :remark="props.iface_name"></StatusTitle>
    </template>
    <div
      class="m3-detail-summary"
      style="grid-template-columns: minmax(0, 1.45fr) minmax(0, 1fr)"
    >
      <div class="m3-detail-cell">
        <div class="m3-detail-label">
          {{ t("lan_ipv6.prefix_info.prefix") }}
        </div>
        <div class="m3-detail-value-lg m3-detail-mono">
          {{ frontEndStore.MASK_INFO(actualPrefix.prefix_ip) }}/{{
            actualPrefix.prefix_len
          }}
        </div>
      </div>
      <div class="m3-detail-cell">
        <div class="m3-detail-label">
          {{ t("lan_ipv6.prefix_info.prefix_len_status") }}
        </div>
        <n-tag
          v-if="prefix_status.meets_expected_pd_len === true"
          :bordered="false"
          type="success"
          size="small"
        >
          {{ t("lan_ipv6.prefix_info.prefix_len_matches") }}
        </n-tag>
        <n-tag
          v-else-if="prefix_status.meets_expected_pd_len === false"
          :bordered="false"
          type="warning"
          size="small"
        >
          {{ t("lan_ipv6.prefix_info.prefix_len_mismatch") }}
        </n-tag>
      </div>
    </div>

    <div
      class="m3-detail-summary"
      style="grid-template-columns: repeat(3, minmax(0, 1fr))"
    >
      <div class="m3-detail-cell">
        <div class="m3-detail-label">
          <n-flex align="center" :size="2">
            <span>{{ t("lan_ipv6.prefix_info.ip_preferred_time") }}</span>
            <n-popover trigger="hover">
              <template #trigger>
                <n-button text size="tiny" :aria-label="t('common.help')">
                  <template #icon>
                    <n-icon :size="14"><HelpFilled /></n-icon>
                  </template>
                </n-button>
              </template>
              <span>{{
                t("lan_ipv6.prefix_info.ip_preferred_time_desc")
              }}</span>
            </n-popover>
          </n-flex>
        </div>
        <div class="m3-detail-value">
          <DurationTime
            :seconds="actualPrefix.preferred_lifetime"
            mode="detailed"
          />
        </div>
      </div>
      <div class="m3-detail-cell">
        <div class="m3-detail-label">
          <n-flex align="center" :size="2">
            <span>{{ t("lan_ipv6.prefix_info.ip_valid_time") }}</span>
            <n-popover trigger="hover">
              <template #trigger>
                <n-button text size="tiny" :aria-label="t('common.help')">
                  <template #icon>
                    <n-icon :size="14"><HelpFilled /></n-icon>
                  </template>
                </n-button>
              </template>
              <span>{{ t("lan_ipv6.prefix_info.ip_valid_time_desc") }}</span>
            </n-popover>
          </n-flex>
        </div>
        <div class="m3-detail-value">
          <DurationTime
            :seconds="actualPrefix.valid_lifetime"
            mode="detailed"
          />
        </div>
      </div>
      <div class="m3-detail-cell">
        <div class="m3-detail-label">
          <n-flex align="center" :size="2">
            <span>{{ t("lan_ipv6.prefix_info.last_update") }}</span>
            <n-popover trigger="hover">
              <template #trigger>
                <n-button text size="tiny" :aria-label="t('common.help')">
                  <template #icon>
                    <n-icon :size="14"><HelpFilled /></n-icon>
                  </template>
                </n-button>
              </template>
              <span>{{
                t("lan_ipv6.prefix_info.dhcpv6_client_prefix_time")
              }}</span>
            </n-popover>
          </n-flex>
        </div>
        <div class="m3-detail-value">
          <n-time
            :time="actualPrefix.last_update_time"
            format="yyyy-MM-dd hh:mm:ss"
            :time-zone="prefStore.timezone"
          />
        </div>
      </div>
    </div>
  </n-card>
</template>
