<script lang="ts" setup>
import { get_cert_accounts } from "@/api/cert/account";
import type { CertAccountConfig } from "@landscape-router/types/api/schemas";
import { computed, ref, onMounted } from "vue";
import { useI18n } from "vue-i18n";

const items = ref<CertAccountConfig[]>([]);
const { t } = useI18n();
const show_edit_modal = ref(false);
const loading = ref(true);
const load_error = ref(false);

async function refresh() {
  loading.value = true;
  load_error.value = false;
  try {
    items.value = await get_cert_accounts();
  } catch {
    items.value = [];
    load_error.value = true;
  } finally {
    loading.value = false;
  }
}

const stats = computed(() => {
  const list = items.value;
  const registered = list.filter((item) => item.status === "registered").length;
  const error = list.filter((item) => item.status === "error").length;
  const staging = list.filter((item) => item.use_staging).length;
  return {
    total: list.length,
    registered,
    pending: list.length - registered - error,
    error,
    staging,
  };
});

onMounted(async () => {
  await refresh();
});
</script>

<template>
  <div class="pg-page">
    <div class="pg-head">
      <div>
        <div class="pg-title">{{ t("cert.account_title") }}</div>
        <div class="pg-lede">{{ t("cert.account_page_lede") }}</div>
      </div>
      <PageFresh />
      <span class="pg-sp" />
      <div class="pg-actions">
        <n-button :loading="loading" @click="refresh">{{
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
              <circle cx="9" cy="8" r="3.2" />
              <path d="M3 19c0-3.2 2.7-5.4 6-5.4s6 2.2 6 5.4" />
              <path d="M17 9h5M17 12h4" />
            </svg>
          </span>
          <span class="k">{{ t("cert.account_stat_total") }}</span>
        </div>
        <div class="v">{{ stats.total }}</div>
        <div class="f">{{ t("cert.account_stat_total_note") }}</div>
      </div>
      <div class="pg-stat">
        <div class="tp">
          <span class="ico" data-tone="ok">
            <svg viewBox="0 0 24 24" aria-hidden="true">
              <path d="M5 12l4 4 10-10" />
            </svg>
          </span>
          <span class="k">{{ t("cert.account_stat_used") }}</span>
        </div>
        <div class="v">{{ stats.registered }}</div>
        <div class="f">{{ t("cert.account_stat_used_note") }}</div>
      </div>
      <div class="pg-stat">
        <div class="tp">
          <span class="ico" data-tone="gray">
            <svg viewBox="0 0 24 24" aria-hidden="true">
              <circle cx="12" cy="12" r="9" />
              <path d="M12 8v5l3 2" />
            </svg>
          </span>
          <span class="k">{{ t("cert.account_stat_unused") }}</span>
        </div>
        <div class="v">{{ stats.pending }}</div>
        <div class="f">{{ t("cert.account_stat_unused_note") }}</div>
      </div>
      <div class="pg-stat">
        <div class="tp">
          <span class="ico" data-tone="gray">
            <svg viewBox="0 0 24 24" aria-hidden="true">
              <path d="M4 17l6-10 4 6 2-3 4 7z" />
            </svg>
          </span>
          <span class="k">{{ t("cert.account_stat_staging") }}</span>
        </div>
        <div class="v">{{ stats.staging }}</div>
        <div class="f">{{ t("cert.account_stat_staging_note") }}</div>
      </div>
    </div>

    <div class="pg-sec">
      <div class="pg-sec__head">
        {{ t("cert.account_section") }}
        <span class="pg-note">{{
          t("cert.account_count_note", { n: items.length })
        }}</span>
      </div>
      <n-spin :show="loading" :description="t('common.loading')">
        <div v-if="load_error && !loading" class="pg-sec__empty">
          <n-empty :description="t('common.load_error')" />
        </div>
        <div v-else-if="items.length === 0 && !loading" class="pg-sec__empty">
          <n-empty>
            <div class="hig-empty-desc">{{ t("cert.no_accounts") }}</div>
            <div class="hig-empty-hint">{{ t("cert.no_accounts_hint") }}</div>
          </n-empty>
        </div>
        <div v-else-if="items.length > 0" class="pg-sec__grid">
          <CertAccountCard
            v-for="item in items"
            :key="item.id"
            :rule="item"
            @refresh="refresh()"
          />
        </div>
      </n-spin>
    </div>

    <CertAccountEditModal
      :rule_id="null"
      @refresh="refresh"
      v-model:show="show_edit_modal"
    />
  </div>
</template>
