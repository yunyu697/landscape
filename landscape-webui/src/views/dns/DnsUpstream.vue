<script lang="ts" setup>
import { get_dns_upstreams } from "@/api/dns_rule/upstream";
import type { DnsUpstreamConfig } from "@landscape-router/types/api/schemas";
import { ref, onMounted } from "vue";
import { useI18n } from "vue-i18n";

const redirect_rules = ref<DnsUpstreamConfig[]>([]);
const { t } = useI18n();
const loading = ref(true);

async function refresh_rules() {
  loading.value = true;
  try {
    redirect_rules.value = await get_dns_upstreams();
  } catch {
    redirect_rules.value = [];
  } finally {
    loading.value = false;
  }
}

onMounted(refresh_rules);

const show_edit_modal = ref(false);
</script>
<template>
  <n-flex vertical style="flex: 1">
    <n-flex>
      <n-button @click="show_edit_modal = true">{{
        t("common.create")
      }}</n-button>
    </n-flex>
    <n-spin :show="loading" :description="t('common.loading')">
      <div class="list-content">
        <n-grid
          v-if="redirect_rules.length > 0"
          x-gap="12"
          y-gap="10"
          cols="1 600:2 1200:3 1600:3"
        >
          <n-grid-item
            v-for="rule in redirect_rules"
            :key="rule.id"
            style="display: flex"
          >
            <DnsUpstreamCard @refresh="refresh_rules()" :rule="rule">
            </DnsUpstreamCard>
          </n-grid-item>
        </n-grid>
        <n-empty
          v-else-if="!loading"
          :description="t('dns.upstream_empty')"
          class="list-empty"
        />
      </div>
    </n-spin>

    <UpstreamEditModal
      :rule_id="null"
      @refresh="refresh_rules"
      v-model:show="show_edit_modal"
    >
    </UpstreamEditModal>
  </n-flex>
</template>

<style scoped>
.list-content {
  min-height: 180px;
  display: flex;
  flex-direction: column;
}

.list-empty {
  flex: 1;
  display: grid;
  place-items: center;
  padding: 48px 0;
}

.list-empty :deep(.n-empty__description) {
  max-width: 520px;
  margin: 0 auto;
}
</style>
