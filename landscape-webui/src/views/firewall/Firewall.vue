<script setup lang="ts">
import PageFresh from "@/components/layout/PageFresh.vue";
import { get_firewall_blacklists } from "@/api/firewall_blacklist";
import FirewallBlacklistEditModal from "@/components/firewall/FirewallBlacklistEditModal.vue";
import FirewallBlacklistCard from "@/components/firewall/FirewallBlacklistCard.vue";
import type { FirewallBlacklistConfig } from "@landscape-router/types/api/schemas";
import { computed, onMounted, ref } from "vue";
import { useI18n } from "vue-i18n";

const configs = ref<FirewallBlacklistConfig[]>([]);
const show_create_modal = ref(false);
const loading = ref(true);
const load_error = ref(false);
const { t } = useI18n();

async function read_configs() {
  loading.value = true;
  load_error.value = false;
  try {
    configs.value = await get_firewall_blacklists();
  } catch {
    configs.value = [];
    load_error.value = true;
  } finally {
    loading.value = false;
  }
}

const stats = computed(() => {
  const list = configs.value;
  return {
    total: list.length,
    enabled: list.filter((rule) => rule.enable).length,
    sources: list.reduce((sum, rule) => sum + (rule.source?.length ?? 0), 0),
  };
});

onMounted(async () => {
  await read_configs();
});
</script>
<template>
  <div class="pg-page">
    <div class="pg-head">
      <div>
        <div class="pg-title">{{ t("firewall.fw_page_title") }}</div>
        <div class="pg-lede">{{ t("firewall.fw_page_lede") }}</div>
      </div>
      <PageFresh />
      <span class="pg-sp" />
      <div class="pg-actions">
        <n-button :loading="loading" @click="read_configs()">{{
          t("common.refresh")
        }}</n-button>
        <n-button type="primary" @click="show_create_modal = true">{{
          t("common.create")
        }}</n-button>
      </div>
    </div>

    <div class="pg-stats">
      <div class="pg-stat">
        <div class="tp">
          <span class="ico" data-tone="prim">
            <svg viewBox="0 0 24 24" aria-hidden="true">
              <rect x="4" y="4" width="16" height="16" rx="2" />
              <path d="M8 9h8M8 13h8M8 17h5" />
            </svg>
          </span>
          <span class="k">{{ t("firewall.fw_stat_rules") }}</span>
        </div>
        <div class="v">{{ stats.total }}</div>
        <div class="f">{{ t("firewall.fw_stat_rules_note") }}</div>
      </div>
      <div class="pg-stat">
        <div class="tp">
          <span class="ico" data-tone="ok">
            <svg viewBox="0 0 24 24" aria-hidden="true">
              <path d="M5 12l4 4 10-10" />
            </svg>
          </span>
          <span class="k">{{ t("firewall.fw_stat_enabled") }}</span>
        </div>
        <div class="v">{{ stats.enabled }}</div>
        <div class="f">{{ t("firewall.fw_stat_enabled_note") }}</div>
      </div>
      <div class="pg-stat">
        <div class="tp">
          <span class="ico" data-tone="gray">
            <svg viewBox="0 0 24 24" aria-hidden="true">
              <circle cx="7" cy="8" r="2.5" />
              <circle cx="17" cy="16" r="2.5" />
              <path d="M9 9.5 15 14.5" />
            </svg>
          </span>
          <span class="k">{{ t("firewall.fw_stat_sources") }}</span>
        </div>
        <div class="v">{{ stats.sources }}</div>
        <div class="f">{{ t("firewall.fw_stat_sources_note") }}</div>
      </div>
    </div>

    <div class="pg-sec">
      <div class="pg-sec__head">
        {{ t("firewall.fw_section") }}
        <span class="pg-note">{{
          t("firewall.fw_count_note", { n: configs.length })
        }}</span>
      </div>
      <n-spin :show="loading" :description="t('common.loading')">
        <div v-if="configs.length > 0" class="pg-sec__grid">
          <FirewallBlacklistCard
            v-for="config in configs"
            :key="config.id"
            :rule="config"
            @refresh="read_configs()"
          />
        </div>
        <div v-else-if="!loading" class="pg-sec__empty">
          <n-empty
            :description="
              load_error
                ? t('common.load_error')
                : t('common.no_firewall_rules')
            "
          >
            <template v-if="!load_error" #extra>
              <div class="hig-empty-hint">
                {{ t("common.no_firewall_rules_hint") }}
              </div>
            </template>
          </n-empty>
        </div>
      </n-spin>
    </div>

    <FirewallBlacklistEditModal
      v-model:show="show_create_modal"
      :id="null"
      @refresh="read_configs()"
    />
  </div>
</template>
