<script setup lang="ts">
import { useIfaceNodeStore } from "@/stores/iface_node";
import {
  AddRound,
  FitScreenRound,
  LockOpenRound,
  LockRound,
  VisibilityOffRound,
  VisibilityRound,
} from "@vicons/material";
import { ref } from "vue";
import { useI18n } from "vue-i18n";

const emit = defineEmits(["fit-view"]);

const { t } = useI18n();
const show_create_dev = ref(false);
const ifaceNodeStore = useIfaceNodeStore();

function toggle_down_devices() {
  ifaceNodeStore.HIDE_DOWN(!ifaceNodeStore.hide_down_dev);
}
</script>

<template>
  <n-float-button-group
    shape="square"
    :left="12"
    :top="10"
    class="topology-tools"
    position="absolute"
    style="z-index: 6"
  >
    <n-float-button
      data-testid="topology-create-bridge"
      :aria-label="t('common.create_bridge_device')"
      :title="t('common.create_bridge_device')"
      @click="show_create_dev = true"
    >
      <n-icon :size="20"><AddRound /></n-icon>
    </n-float-button>
    <n-float-button
      data-testid="topology-fit-view"
      :aria-label="t('topology.fit_view')"
      :title="t('topology.fit_view')"
      @click="emit('fit-view')"
    >
      <n-icon :size="20"><FitScreenRound /></n-icon>
    </n-float-button>
    <n-float-button
      data-testid="topology-toggle-down"
      :aria-label="
        ifaceNodeStore.hide_down_dev
          ? t('topology.show_down_devices')
          : t('topology.hide_down_devices')
      "
      :title="
        ifaceNodeStore.hide_down_dev
          ? t('topology.show_down_devices')
          : t('topology.hide_down_devices')
      "
      @click="toggle_down_devices"
    >
      <n-icon :size="20">
        <VisibilityRound v-if="ifaceNodeStore.hide_down_dev" />
        <VisibilityOffRound v-else />
      </n-icon>
    </n-float-button>
    <n-float-button
      data-testid="topology-toggle-lock"
      :aria-label="
        ifaceNodeStore.view_locked
          ? t('topology.unlock_view')
          : t('topology.lock_view')
      "
      :title="
        ifaceNodeStore.view_locked
          ? t('topology.unlock_view')
          : t('topology.lock_view')
      "
      @click="ifaceNodeStore.TOGGLE_VIEW_LOCK"
    >
      <n-icon :size="20">
        <LockRound v-if="ifaceNodeStore.view_locked" />
        <LockOpenRound v-else />
      </n-icon>
    </n-float-button>
    <BridgeCreateModal v-model:show="show_create_dev" />
  </n-float-button-group>
</template>

<style scoped>
/* 竖排时高度 4×40≈160，正好压在左上角第一个节点的卡片上（连节点名和流量都被盖住）。
   改成贴顶横排后只占顶部一条，并且容器空白处不拦截点击，
   这样即使某个节点边缘被压到，也不会出现「点在 pill 上却点到工具栏」的情况。 */
.topology-tools {
  flex-direction: row;
  gap: 8px;
  pointer-events: none;
}

.topology-tools :deep(.n-float-button) {
  border-radius: 14px;
  pointer-events: auto;
}

.topology-tools :deep(.n-float-button:not(:last-child)) {
  border-bottom: 0;
}
</style>
