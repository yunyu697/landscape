<script setup lang="ts">
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import AppIcon from "@/components/icons/AppIcon.vue";
import { Handle, Position } from "@vue-flow/core";

/**
 * 显式「路由核心」枢纽：内核里 WAN 口与 LAN/TUN 之间只有 IP 转发关系，
 * 没有成对的 IFLA_MASTER 可读，图若不画这个节点，WAN 口与 tun 就会
 * 永远看起来「没有连线」。
 *
 * 形态按原型 `.ifcore`（ostium-ia.html 159–164 / 1472）：44px 圆环 + 13/600
 * 标题 + 11 副行，不是一张带边框的卡片，避免和接口卡在同一列里抢视觉权重。
 */
const props = defineProps<{ data?: { wan?: number; down?: number } }>();

const { t } = useI18n();
const wan = computed(() => props.data?.wan ?? 0);
const down = computed(() => props.data?.down ?? 0);
</script>

<template>
  <div class="router-core" :aria-label="t('topology.core.title')">
    <Handle
      type="target"
      :position="Position.Left"
      class="router-core__handle"
      :style="{ top: '26px' }"
    />
    <Handle
      type="source"
      :position="Position.Right"
      class="router-core__handle"
      :style="{ top: '26px' }"
    />
    <span class="router-core__icon">
      <AppIcon role="gateway" :size="20" />
    </span>
    <span class="router-core__title">{{ t("topology.core.title") }}</span>
    <span class="router-core__meta">
      {{ t("topology.core.meta", { wan, down }) }}
    </span>
  </div>
</template>

<style scoped>
.router-core {
  box-sizing: border-box;
  width: 120px;
  height: 92px;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  color: var(--hig-text);
  user-select: none;
}

.router-core__icon {
  display: grid;
  place-items: center;
  width: 44px;
  height: 44px;
  border-radius: 50%;
  border: 1px solid color-mix(in srgb, var(--hig-accent) 32%, transparent);
  background: color-mix(in srgb, var(--hig-accent) 10%, transparent);
  color: var(--hig-accent);
}

.router-core__handle {
  width: 6px;
  height: 6px;
  border: 0;
  background: transparent;
  opacity: 0;
}

.router-core__title {
  margin-top: 8px;
  font-size: var(--hig-ts-13);
  line-height: 16px;
  font-weight: 600;
}

.router-core__meta {
  margin-top: 2px;
  font-size: var(--hig-ts-11);
  line-height: 14px;
  color: var(--hig-text3);
  font-variant-numeric: tabular-nums;
}
</style>
