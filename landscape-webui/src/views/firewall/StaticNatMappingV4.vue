<script lang="ts" setup>
import { get_static_nat_mappings_v4 } from "@/api/static_nat_mapping";
import type { StaticNatMappingV4ConfigView as StaticNatMappingV4Config } from "@landscape-router/types/api/schemas";
import { ref, onMounted } from "vue";
import { useI18n } from "vue-i18n";

const mapping_rules = ref<StaticNatMappingV4Config[]>([]);
const { t } = useI18n();
const loading = ref(true);
const load_error = ref(false);

async function refresh_rules() {
  loading.value = true;
  load_error.value = false;
  try {
    mapping_rules.value = await get_static_nat_mappings_v4();
  } catch {
    mapping_rules.value = [];
    load_error.value = true;
  } finally {
    loading.value = false;
  }
}

onMounted(refresh_rules);

const show_edit_modal = ref(false);
</script>
<template>
  <n-flex vertical style="flex: 1" class="mapping-page">
    <n-flex align="center">
      <n-button @click="show_edit_modal = true">{{
        t("common.create")
      }}</n-button>
    </n-flex>
    <n-spin :show="loading" :description="t('common.loading')">
      <div class="mapping-content">
        <n-grid
          v-if="mapping_rules.length > 0"
          x-gap="12"
          y-gap="10"
          cols="1 600:2 1200:3 1600:3"
        >
          <n-grid-item
            v-for="rule in mapping_rules"
            :key="rule.id"
            style="display: flex"
          >
            <StaticMappingV4Card @refresh="refresh_rules()" :rule="rule">
            </StaticMappingV4Card>
          </n-grid-item>
        </n-grid>
        <n-empty
          v-else-if="load_error && !loading"
          :description="t('common.load_error')"
          class="mapping-empty"
        />
        <n-empty
          v-else-if="!loading"
          :description="t('firewall.static_mapping_v4_empty')"
          class="mapping-empty"
        />
      </div>
    </n-spin>

    <MappingEditV4Modal @refresh="refresh_rules" v-model:show="show_edit_modal">
    </MappingEditV4Modal>
  </n-flex>
</template>

<style scoped>
.mapping-content {
  min-height: 180px;
  display: flex;
  flex-direction: column;
}

.mapping-empty {
  flex: 1;
  display: grid;
  place-items: center;
  padding: 48px 0;
}

.mapping-empty :deep(.n-empty__description) {
  max-width: 520px;
  margin: 0 auto;
}
</style>
