<script setup lang="ts">
import { computed } from "vue";
import type { EdgeProps } from "@vue-flow/core";

const props = defineProps<EdgeProps>();

const state = computed(
  () => (props.data?.state as string | undefined) ?? "live",
);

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
    return {
      straight: true,
      x1,
      y1,
      x2,
      y2,
      d: `M ${x1} ${y1} L ${x2} ${y2}`,
    };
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
  <!-- 淡化由 vue-flow 外层 .vue-flow__edge.is-dimmed 承担；选中态读 EdgeProps.selected；
       线态读 data.state（live / idle / disabled / broken），对齐原型 linkLegend 五态。 -->
  <g
    class="topo-edge"
    :class="[`state-${state}`, { 'is-selected': props.selected }]"
  >
    <line
      v-if="geometry.straight"
      :x1="geometry.x1"
      :y1="geometry.y1"
      :x2="geometry.x2"
      :y2="geometry.y2"
      class="topo-edge__line"
    />
    <path v-else :d="geometry.d" class="topo-edge__line" />
    <!-- 原型「已连接 · 有数据」的线上有流动光点（IFEDGES live → fdot，1440 行） -->
    <circle v-if="state === 'live'" class="topo-edge__dot" r="2.4">
      <animateMotion
        :path="geometry.d"
        :dur="'2.4s'"
        repeatCount="indefinite"
      />
    </circle>
  </g>
</template>

<style scoped>
.topo-edge__line {
  fill: none;
  stroke: var(--topology-flow-edge, #79747e);
  stroke-width: 1.2;
  stroke-linecap: round;
  stroke-opacity: 0.72;
  transition:
    stroke-opacity 0.18s ease,
    stroke-width 0.18s ease;
}

/* 已连接 · 有数据：主色细实线 + 流动光点 */
.state-live .topo-edge__line {
  stroke: var(--topology-flow-edge-active, currentColor);
  stroke-width: 1.6;
  stroke-opacity: 0.9;
}

/* 已连接 · 无数据：主色但压淡，仍是实线 */
.state-idle .topo-edge__line {
  stroke: var(--topology-flow-edge-active, currentColor);
  stroke-width: 1.2;
  stroke-opacity: 0.32;
}

/* 已连接 · 未启用：琥珀点线 */
.state-disabled .topo-edge__line {
  stroke: var(--hig-warn);
  stroke-width: 1.2;
  stroke-dasharray: 3 6;
  stroke-opacity: 0.8;
}

/* 已接线 · 对端不通：err 线 */
.state-broken .topo-edge__line {
  stroke: var(--hig-err);
  stroke-width: 1.4;
  stroke-opacity: 0.85;
  stroke-dasharray: 6 8;
}

.topo-edge {
  cursor: pointer;
}

.topo-edge:hover .topo-edge__line {
  stroke-opacity: 1;
}

.topo-edge.is-selected .topo-edge__line {
  stroke: var(--topology-flow-edge-active, currentColor);
  stroke-opacity: 1;
  stroke-width: 2;
  stroke-dasharray: none;
}

.topo-edge__dot {
  fill: color-mix(
    in srgb,
    var(--topology-flow-edge-active, currentColor) 72%,
    transparent
  );
  stroke: none;
}

@media (prefers-reduced-motion: reduce) {
  .topo-edge__dot {
    display: none;
  }
}
</style>
