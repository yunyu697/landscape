<script setup lang="ts">
import AppIcon from "@/components/icons/AppIcon.vue";
import type { IconRole } from "@/icons/lucide.gen";

/**
 * 整页状态（404 / 不可用）：两处错误页共用同一套排版，避免一套琥珀圆、一套 emoji。
 * 图标只走 AppIcon（design/icons/ICON-SPEC.md），不手写 path。
 */
withDefaults(
  defineProps<{
    icon: IconRole;
    title: string;
    desc?: string;
    tone?: "warn" | "err";
  }>(),
  { tone: "warn" },
);
</script>

<template>
  <div class="status-page" :class="`status-page--${tone}`">
    <AppIcon class="status-page__icon" :role="icon" :size="48" :stroke="1.5" />
    <h1 class="status-page__title">{{ title }}</h1>
    <p v-if="desc" class="status-page__desc">{{ desc }}</p>
    <div class="status-page__action">
      <slot />
    </div>
  </div>
</template>

<style scoped>
.status-page {
  flex: 1;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 8px;
  padding: 48px 24px;
  text-align: center;
  background: transparent;
}
.status-page--warn .status-page__icon {
  color: var(--hig-warn);
}
.status-page--err .status-page__icon {
  color: var(--hig-err);
}
.status-page__title {
  margin: 0;
  font-size: var(--hig-ts-17, 17px);
  line-height: 22px;
  font-weight: 600;
  color: var(--hig-text);
}
.status-page__desc {
  margin: 0;
  max-width: 360px;
  font-size: var(--hig-ts-13, 13px);
  line-height: 18px;
  color: var(--hig-text2);
}
.status-page__action {
  margin-top: 12px;
}
.status-page__action :deep(.n-button) {
  height: var(--hig-ctl-h, 32px);
  padding: 0 14px;
  font-size: var(--hig-ts-13, 13px);
  border-radius: var(--hig-r-ctl, 10px);
}
</style>
