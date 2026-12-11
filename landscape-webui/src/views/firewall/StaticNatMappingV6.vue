<script lang="ts" setup>
import { get_static_nat_mappings_v6 } from "@/api/static_nat_mapping";
import type { StaticNatMappingV6ConfigView as StaticNatMappingV6Config } from "@landscape-router/types/api/schemas";
import { computed, ref, onMounted } from "vue";
import { useI18n } from "vue-i18n";

const mapping_rules = ref<StaticNatMappingV6Config[]>([]);
const { t } = useI18n();
const loading = ref(true);
const load_error = ref(false);

async function refresh_rules() {
  loading.value = true;
  load_error.value = false;
  try {
    mapping_rules.value = await get_static_nat_mappings_v6();
  } catch {
    mapping_rules.value = [];
    load_error.value = true;
  } finally {
    loading.value = false;
  }
}

const stats = computed(() => {
  const list = mapping_rules.value;
  return {
    total: list.length,
    enabled: list.filter((rule) => rule.enable).length,
    bound: list.filter((rule) => rule.wan_link_id).length,
    target: list.filter((rule) => rule.lan_target).length,
  };
});

onMounted(refresh_rules);

const show_edit_modal = ref(false);
</script>
<template>
  <div class="pg-page">
    <div class="pg-head">
      <div>
        <div class="pg-title">{{ t("firewall.nat_v6_page_title") }}</div>
        <div class="pg-lede">{{ t("firewall.nat_v6_page_lede") }}</div>
      </div>
      <span class="pg-sp" />
      <div class="pg-actions">
        <n-button :loading="loading" @click="refresh_rules">{{
          t("common.refresh")
        }}</n-button>
        <n-button type="primary" @click="show_edit_modal = true">{{
          t("common.create")
        }}</n-button>
      </div>
    </div>

    <div class="pg-stats">
      <div class="pg-stat">
        <div class="tp">
          <span class="ico" data-tone="prim">
            <svg viewBox="0 0 24 24" aria-hidden="true">
              <rect x="3" y="5" width="18" height="14" rx="2" />
              <path d="M8 12h8M12 9v6" />
            </svg>
          </span>
          <span class="k">{{ t("firewall.nat_stat_total") }}</span>
        </div>
        <div class="v">{{ stats.total }}</div>
        <div class="f">{{ t("firewall.nat_stat_total_note") }}</div>
      </div>
      <div class="pg-stat">
        <div class="tp">
          <span class="ico" data-tone="ok">
            <svg viewBox="0 0 24 24" aria-hidden="true">
              <path d="M5 12l4 4 10-10" />
            </svg>
          </span>
          <span class="k">{{ t("firewall.nat_stat_enabled") }}</span>
        </div>
        <div class="v">{{ stats.enabled }}</div>
        <div class="f">{{ t("firewall.nat_stat_enabled_note") }}</div>
      </div>
      <div class="pg-stat">
        <div class="tp">
          <span class="ico" data-tone="gray">
            <svg viewBox="0 0 24 24" aria-hidden="true">
              <path d="M12 4v10" />
              <path d="M8 10l4 4 4-4" />
              <path d="M4 19h16" />
            </svg>
          </span>
          <span class="k">{{ t("firewall.nat_stat_bound") }}</span>
        </div>
        <div class="v">{{ stats.bound }}</div>
        <div class="f">{{ t("firewall.nat_stat_bound_note") }}</div>
      </div>
      <div class="pg-stat">
        <div class="tp">
          <span class="ico" data-tone="gray">
            <svg viewBox="0 0 24 24" aria-hidden="true">
              <circle cx="12" cy="12" r="8" />
              <circle cx="12" cy="12" r="3" />
            </svg>
          </span>
          <span class="k">{{ t("firewall.nat_stat_target") }}</span>
        </div>
        <div class="v">{{ stats.target }}</div>
        <div class="f">{{ t("firewall.nat_stat_target_note") }}</div>
      </div>
    </div>

    <div class="pg-sec">
      <div class="pg-sec__head">
        {{ t("firewall.nat_section") }}
        <span class="pg-note">{{
          t("firewall.nat_count_note", { n: mapping_rules.length })
        }}</span>
      </div>
      <n-spin :show="loading" :description="t('common.loading')">
        <div v-if="mapping_rules.length > 0" class="pg-sec__grid">
          <StaticMappingV6Card
            v-for="rule in mapping_rules"
            :key="rule.id"
            :rule="rule"
            @refresh="refresh_rules()"
          />
        </div>
        <div v-else-if="!loading" class="pg-sec__empty">
          <n-empty
            :description="
              load_error
                ? t('common.load_error')
                : t('firewall.static_mapping_v6_empty')
            "
          />
        </div>
      </n-spin>
    </div>

    <MappingEditV6Modal @refresh="refresh_rules" v-model:show="show_edit_modal">
    </MappingEditV6Modal>
  </div>
</template>
