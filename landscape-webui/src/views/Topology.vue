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
  <div class="topology-page">
    <div v-if="mobile" class="section-heading">
      <h2>{{ t("topology.interfaces") }}</h2>
      <div class="network-actions">
        <n-button
          quaternary
          circle
          size="small"
          :aria-label="t('common.create_bridge_device')"
          :title="t('common.create_bridge_device')"
          @click="showBridge = true"
        >
          <template #icon>
            <n-icon :component="Add" :size="18" />
          </template>
        </n-button>
        <div
          class="view-switch"
          role="group"
          :aria-label="t('topology.interfaces')"
        >
          <button
            type="button"
            :aria-pressed="!mapOpen"
            @click="mapOpen = false"
          >
            {{ t("topology.list_view") }}
          </button>
          <button type="button" :aria-pressed="mapOpen" @click="mapOpen = true">
            {{ t("topology.graph_view") }}
          </button>
        </div>
      </div>
    </div>

    <MobileInterfaceList v-if="mobile && !mapOpen" />
    <NetFlow v-else class="topology" />
    <BridgeCreateModal v-model:show="showBridge" />
  </div>
</template>

<style scoped>
.topology-page {
  flex: 1;
  display: flex;
  flex-direction: column;
  gap: 16px;
  padding: 20px;
  min-width: 0;
}
.section-heading {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
}
.section-heading h2 {
  margin: 0;
  font-size: 24px;
  font-weight: 700;
  line-height: 1.2;
  letter-spacing: -0.2px;
}
.network-actions {
  display: flex;
  align-items: center;
  gap: 8px;
}
.view-switch {
  display: flex;
  gap: 2px;
  padding: 2px;
  border-radius: 999px;
  background: var(--m3-surface-container);
}
.view-switch button {
  padding: 4px 10px;
  border: 0;
  border-radius: 999px;
  background: transparent;
  color: var(--m3-on-surface-variant);
  font-size: 12px;
  cursor: pointer;
}
.view-switch button[aria-pressed="true"] {
  background: var(--m3-surface-lowest);
  color: var(--m3-on-surface);
}
@media (max-width: 700px) {
  .topology-page {
    padding: 16px;
  }
}
</style>
