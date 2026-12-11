<script setup lang="ts">
import { ref } from "vue";
import { useI18n } from "vue-i18n";
import { Add } from "@vicons/carbon";

import MobileInterfaceList from "@/components/topology/MobileInterfaceList.vue";
import BridgeCreateModal from "@/components/iface/BridgeCreateModal.vue";
import NetFlow from "@/components/topology/NetFlow.vue";
import { useMobileLayout } from "@/composables/useMobileLayout";

const { t } = useI18n();
const mobile = useMobileLayout();
const mapOpen = ref(false);
const showBridge = ref(false);
</script>

<template>
  <div class="pg-page topology-page">
    <div class="pg-head">
      <div>
        <h2 class="pg-title">{{ t("routes.topology") }}</h2>
        <div class="pg-lede">{{ t("topology.page_lede") }}</div>
      </div>
      <span class="pg-sp" />
      <div class="pg-actions">
        <div
          v-if="mobile"
          class="pg-switch"
          role="group"
          :aria-label="t('topology.interfaces')"
        >
          <label>
            <input
              type="radio"
              name="topology-view"
              :checked="!mapOpen"
              @change="mapOpen = false"
            />
            {{ t("topology.list_view") }}
          </label>
          <label>
            <input
              type="radio"
              name="topology-view"
              :checked="mapOpen"
              @change="mapOpen = true"
            />
            {{ t("topology.graph_view") }}
          </label>
        </div>
        <n-button
          size="small"
          :aria-label="t('common.create_bridge_device')"
          :title="t('common.create_bridge_device')"
          @click="showBridge = true"
        >
          <template #icon>
            <n-icon :component="Add" :size="16" />
          </template>
          {{ t("common.create_bridge_device") }}
        </n-button>
      </div>
    </div>

    <MobileInterfaceList v-if="mobile && !mapOpen" />
    <NetFlow v-else class="topology" />
    <BridgeCreateModal v-model:show="showBridge" />
  </div>
</template>

<style scoped>
/* 页头由 hig.css 的 .pg-head 统一给；这里只管画布撑满剩余高度 */
.topology-page > .topology {
  flex: 1 1 auto;
  min-height: 0;
}
</style>
