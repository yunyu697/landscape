<script setup lang="ts">
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import AppIcon from "@/components/icons/AppIcon.vue";

/**
 * 显式「路由核心」枢纽：内核里 WAN 口与 LAN/TUN 之间只有 IP 转发关系，
 * 没有成对的 IFLA_MASTER 可读，图若不画这个节点，WAN 口与 tun 就会
 * 永远看起来「没有连线」。这里把它画成一个哑光卡片，上下联计数写在副行。
 */
const props = defineProps<{ data?: { wan?: number; down?: number } }>();

const { t } = useI18n();
const wan = computed(() => props.data?.wan ?? 0);
const down = computed(() => props.data?.down ?? 0);
</script>

<template>
  <div class="router-core" :aria-label="t('topology.core.title')">
    <span class="router-core__icon">
      <AppIcon role="gateway" :size="18" />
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
  width: 148px;
  height: 104px;
  padding: 12px;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 4px;
  border-radius: var(--hig-r-7);
  border: 0.5px solid var(--hig-separator);
  background: var(--hig-card);
  color: var(--hig-text);
  user-select: none;
}

.router-core__icon {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 28px;
  height: 28px;
  border-radius: var(--hig-r-6);
  background: var(--hig-subtle);
  color: var(--hig-accent);
}

.router-core__title {
  font-size: var(--hig-ts-13);
  line-height: 16px;
  font-weight: 600;
}

.router-core__meta {
  font-size: var(--hig-ts-10);
  line-height: 13px;
  color: var(--hig-text3);
  font-variant-numeric: tabular-nums;
}
</style>
