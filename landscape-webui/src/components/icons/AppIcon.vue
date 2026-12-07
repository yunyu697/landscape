<script setup lang="ts">
import { computed } from "vue";
import { ICONS, ICON_SET, type IconRole } from "@/icons/lucide.gen";

/**
 * 图标唯一出口。角色 -> Lucide，见 design/icons/ICON-SPEC.md。
 * 页面里禁止手写 path，也不要再引 @vicons/*。
 */
const props = withDefaults(
  defineProps<{ role: IconRole; size?: number; stroke?: number }>(),
  { size: ICON_SET.size, stroke: ICON_SET.stroke },
);

const body = computed(() => ICONS[props.role] ?? "");
</script>

<template>
  <svg
    class="app-icon"
    :width="size"
    :height="size"
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    :stroke-width="stroke"
    stroke-linecap="round"
    stroke-linejoin="round"
    aria-hidden="true"
    v-html="body"
  />
</template>

<style scoped>
.app-icon {
  display: block;
  flex: 0 0 auto;
}
</style>
