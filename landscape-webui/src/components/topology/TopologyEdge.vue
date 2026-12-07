<script setup lang="ts">
import { computed } from "vue";
import type { EdgeProps } from "@vue-flow/core";

const props = defineProps<EdgeProps>();

/** 近距离用直线，远距离用曲率克制的三次贝塞尔 S 形线。 */
const geometry = computed(() => {
  const x1 = props.sourceX;
  const y1 = props.sourceY;
  const x2 = props.targetX;
  const y2 = props.targetY;
  const dx = x2 - x1;
  const dy = y2 - y1;
  const len = Math.hypot(dx, dy) || 1;

  if (len < 150) {
    return { straight: true, x1, y1, x2, y2, d: "" };
  }

  // 单峰 S 形：控制点落在主轴的 45%/55% 位置，曲率克制且不会越过两端。
  const c1x = x1 + dx * 0.45;
  const c1y = y1 + dy * 0.06;
  const c2x = x1 + dx * 0.55;
  const c2y = y2 - dy * 0.06;

  return {
    straight: false,
    x1,
    y1,
    x2,
    y2,
    d: `M ${x1} ${y1} C ${c1x} ${c1y}, ${c2x} ${c2y}, ${x2} ${y2}`,
  };
});
</script>

<template>
  <!-- 淡化由 vue-flow 外层 .vue-flow__edge.is-dimmed 承担；选中态读 EdgeProps.selected -->
  <g class="topo-edge" :class="{ 'is-selected': props.selected }">
    <line
      v-if="geometry.straight"
      :x1="geometry.x1"
      :y1="geometry.y1"
      :x2="geometry.x2"
      :y2="geometry.y2"
      class="topo-edge__line"
    />
    <path v-else :d="geometry.d" class="topo-edge__line" />
  </g>
</template>

<style scoped>
.topo-edge__line {
  fill: none;
  stroke: var(--topology-flow-edge, #79747e);
  stroke-width: 1.5;
  stroke-linecap: round;
  stroke-opacity: 0.72;
  stroke-dasharray: 5 7;
  animation: topo-dash 1.4s linear infinite;
}
.topo-edge {
  cursor: pointer;
}
.topo-edge:hover .topo-edge__line {
  stroke-opacity: 1;
  stroke-dasharray: 4 5;
}
.topo-edge.is-selected .topo-edge__line {
  stroke: var(--topology-flow-edge-active, currentColor);
  stroke-opacity: 1;
  stroke-width: 2;
  stroke-dasharray: none;
}
@keyframes topo-dash {
  to {
    stroke-dashoffset: -12;
  }
}
@media (prefers-reduced-motion: reduce) {
  .topo-edge__line {
    animation: none;
  }
}
</style>
