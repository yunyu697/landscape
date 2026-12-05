<script setup lang="ts">
import { get_firewall_blacklists } from "@/api/firewall_blacklist";
import FirewallBlacklistEditModal from "@/components/firewall/FirewallBlacklistEditModal.vue";
import FirewallBlacklistCard from "@/components/firewall/FirewallBlacklistCard.vue";
import type { FirewallBlacklistConfig } from "@landscape-router/types/api/schemas";
import { onMounted, ref } from "vue";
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

onMounted(async () => {
  await read_configs();
});
</script>
<template>
  <n-flex vertical style="flex: 1; padding: 10px">
    <n-flex align="center">
      <n-button @click="show_create_modal = true">{{
        t("common.create")
      }}</n-button>
      <n-text depth="3">
        {{ t("firewall.card.ip_blacklist_desc") }}
      </n-text>
    </n-flex>

    <n-divider />

    <n-spin :show="loading" :description="t('common.loading')">
      <div class="firewall-content">
        <n-grid
          v-if="configs.length > 0"
          x-gap="12"
          y-gap="10"
          cols="1 600:2 900:3 1200:4 1600:5"
        >
          <n-grid-item
            v-for="config in configs"
            :key="config.id"
            style="display: flex"
          >
            <FirewallBlacklistCard :rule="config" @refresh="read_configs()" />
          </n-grid-item>
        </n-grid>

        <n-empty
          v-else-if="load_error && !loading"
          :description="t('common.load_error')"
          style="margin-top: 100px"
        />
        <n-empty
          v-else-if="!loading"
          style="margin-top: 100px"
        >
          <div class="hig-empty-desc">{{ t("common.no_firewall_rules") }}</div>
          <div class="hig-empty-hint">{{ t("common.no_firewall_rules_hint") }}</div>
        </n-empty>
      </div>
    </n-spin>

    <FirewallBlacklistEditModal
      v-model:show="show_create_modal"
      :id="null"
      @refresh="read_configs()"
    />
  </n-flex>
</template>

<style scoped>
.firewall-content {
  min-height: 180px;
}
</style>
