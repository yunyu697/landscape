<script lang="ts" setup>
import { get_cert_accounts } from "@/api/cert/account";
import type { CertAccountConfig } from "@landscape-router/types/api/schemas";
import { ref, onMounted } from "vue";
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

onMounted(async () => {
  await refresh();
});
</script>

<template>
  <n-flex vertical style="flex: 1">
    <n-flex>
      <n-button @click="show_edit_modal = true">
        {{ t("common.create") }}
      </n-button>
    </n-flex>
    <n-spin :show="loading" :description="t('common.loading')">
      <div class="cert-accounts-content">
        <n-flex
          v-if="load_error && !loading"
          justify="center"
          style="padding: 40px"
        >
          <n-empty :description="t('common.load_error')" />
        </n-flex>
        <n-flex
          v-else-if="items.length === 0 && !loading"
          justify="center"
          style="padding: 40px"
        >
          <n-empty>
            <div class="hig-empty-desc">{{ t("cert.no_accounts") }}</div>
            <div class="hig-empty-hint">{{ t("cert.no_accounts_hint") }}</div>
          </n-empty>
        </n-flex>
        <n-flex v-else-if="items.length > 0">
          <n-grid x-gap="12" y-gap="10" cols="1 600:2 1200:3">
            <n-grid-item
              v-for="item in items"
              :key="item.id"
              style="display: flex"
            >
              <CertAccountCard @refresh="refresh()" :rule="item" />
            </n-grid-item>
          </n-grid>
        </n-flex>
      </div>
    </n-spin>

    <CertAccountEditModal
      :rule_id="null"
      @refresh="refresh"
      v-model:show="show_edit_modal"
    />
  </n-flex>
</template>

<style scoped>
.cert-accounts-content {
  min-height: 180px;
}
</style>
