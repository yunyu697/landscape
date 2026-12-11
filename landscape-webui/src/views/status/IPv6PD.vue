<script lang="ts" setup>
import { get_all_ipv6pd_prefix_status } from "@/api/services/ipv6pd";
import type { IPV6PDPrefixStatus } from "@landscape-router/types/api/schemas";
import { link_label } from "@/lib/wan/wan_link";
import { useWanLinkStore } from "@/stores/wan_link";
import { computed, onMounted, ref } from "vue";
import { useI18n } from "vue-i18n";
const { t } = useI18n();
const wanLinkStore = useWanLinkStore();

onMounted(async () => {
  await get_info();
});

const loading = ref(false);
const now = ref(Date.now());
const infos = ref<{ label: string; value: IPV6PDPrefixStatus }[]>([]);

async function get_info() {
  try {
    loading.value = true;
    // The backend keys prefix statuses by the wan link uuid; resolve the
    // user-visible link label for display, falling back to the raw id.
    await wanLinkStore.UPDATE_INFO();
    let req_data = await get_all_ipv6pd_prefix_status();
    const result = [];
    for (const [key, value] of req_data) {
      result.push({
        label: link_label(wanLinkStore.links, key) || key,
        value,
      });
    }
    result.sort((a, b) => a.label.localeCompare(b.label));
    infos.value = result;
    now.value = Date.now();
  } finally {
    loading.value = false;
  }
}

function isValid(status: IPV6PDPrefixStatus): boolean {
  const actual = status.actual_prefix;
  return actual.last_update_time + actual.valid_lifetime * 1000 > now.value;
}

const stats = computed(() => ({
  total: infos.value.length,
  lenOk: infos.value.filter((i) => i.value.meets_expected_pd_len === true)
    .length,
  valid: infos.value.filter((i) => isValid(i.value)).length,
  expired: infos.value.filter((i) => !isValid(i.value)).length,
}));
</script>

<template>
  <div class="pg-page">
    <div class="pg-head">
      <div>
        <div class="pg-title">{{ t("network.ipv6pd_page.title") }}</div>
        <div class="pg-lede">{{ t("network.ipv6pd_page.lede") }}</div>
      </div>
      <span class="pg-sp" />
      <div class="pg-actions">
        <n-button :loading="loading" @click="get_info">{{
          t("common.refresh")
        }}</n-button>
      </div>
    </div>

    <div class="pg-stats">
      <div class="pg-stat">
        <div class="tp">
          <span class="ico" data-tone="prim">
            <svg viewBox="0 0 24 24" aria-hidden="true">
              <circle cx="12" cy="12" r="8" />
              <path d="M4 12h16" />
            </svg>
          </span>
          <span class="k">{{ t("network.ipv6pd_page.stat_total") }}</span>
        </div>
        <div class="v">{{ stats.total }}</div>
        <div class="f">{{ t("network.ipv6pd_page.stat_total_note") }}</div>
      </div>
      <div class="pg-stat">
        <div class="tp">
          <span class="ico" data-tone="ok">
            <svg viewBox="0 0 24 24" aria-hidden="true">
              <path d="M4 12l5 5L20 6" />
            </svg>
          </span>
          <span class="k">{{ t("network.ipv6pd_page.stat_len_ok") }}</span>
        </div>
        <div class="v">{{ stats.lenOk }}</div>
        <div class="f">{{ t("network.ipv6pd_page.stat_len_ok_note") }}</div>
      </div>
      <div class="pg-stat">
        <div class="tp">
          <span class="ico" data-tone="ok">
            <svg viewBox="0 0 24 24" aria-hidden="true">
              <path d="M12 7v5l3 2" />
              <circle cx="12" cy="12" r="8" />
            </svg>
          </span>
          <span class="k">{{ t("network.ipv6pd_page.stat_valid") }}</span>
        </div>
        <div class="v">{{ stats.valid }}</div>
        <div class="f">{{ t("network.ipv6pd_page.stat_valid_note") }}</div>
      </div>
      <div class="pg-stat">
        <div class="tp">
          <span class="ico" data-tone="gray">
            <svg viewBox="0 0 24 24" aria-hidden="true">
              <circle cx="12" cy="12" r="8" />
              <path d="M8 8l8 8M16 8l-8 8" />
            </svg>
          </span>
          <span class="k">{{ t("network.ipv6pd_page.stat_expired") }}</span>
        </div>
        <div class="v">{{ stats.expired }}</div>
        <div class="f">{{ t("network.ipv6pd_page.stat_expired_note") }}</div>
      </div>
    </div>

    <div class="pg-sec">
      <div class="pg-sec__head">
        <span>{{ t("network.ipv6pd_page.section") }}</span>
        <span class="pg-note">{{ infos.length }}</span>
        <span class="pg-sec__note">{{
          t("network.ipv6pd_page.section_note")
        }}</span>
      </div>
      <div v-if="infos.length" class="pg-sec__grid">
        <IAPrefixInfoCard
          v-for="(data, index) in infos"
          :key="index"
          :prefix_status="data.value"
          :iface_name="data.label"
        />
      </div>
      <div v-else class="pg-sec__empty">
        <n-empty :description="t('network.ipv6pd_empty')" />
      </div>
    </div>
  </div>
</template>
