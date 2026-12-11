<script setup lang="ts">
import { computed } from "vue";
import { useRoute } from "vue-router";
import { PulseOutline, TimeOutline } from "@vicons/ionicons5";
import { useCapabilityStore } from "@/stores/capability";

const route = useRoute();
const capability = useCapabilityStore();
const sections = [
  {
    label: "switcher.connections",
    live: "routes.connect-live",
    history: "routes.connect-history",
  },
  { label: "col.iface", live: "routes.connect-iface", history: null },
  {
    label: "filter.src_ip",
    live: "routes.connect-src",
    history: "routes.connect-history-src",
  },
  {
    label: "filter.dst_ip",
    live: "routes.connect-dst",
    history: "routes.connect-history-dst",
  },
] as const;
const current = computed(
  () =>
    sections.find(
      (section) =>
        section.live === route.name || section.history === route.name,
    ) ?? sections[0],
);
const history = computed(() => route.name === current.value.history);
const views = computed(() =>
  sections.flatMap((section) => {
    const name = history.value ? section.history : section.live;
    return name ? [{ name, label: section.label }] : [];
  }),
);
</script>

<template>
  <!-- 两枚分段胶囊：维度在左，时间模式在右。样式全由 hig.css 的 .pg-switch 提供，
       不再在这里写一套下划线导航 + 主题色 v-bind。 -->
  <div class="conn-switcher">
    <nav class="pg-switch" :aria-label="$t('metric.connect.title')">
      <RouterLink
        v-for="view in views"
        :key="view.name"
        :to="{ name: view.name, query: route.query }"
      >
        {{ $t(`metric.connect.${view.label}`) }}
      </RouterLink>
    </nav>
    <nav class="pg-switch conn-modes">
      <RouterLink :to="{ name: current.live, query: route.query }">
        <n-icon :component="PulseOutline" :size="16" aria-hidden="true" />
        {{ $t("metric.connect.switcher.live") }}
      </RouterLink>
      <RouterLink
        v-if="capability.HAS('metric_persistent')"
        :to="{
          name: current.history ?? sections[0].history,
          query: route.query,
        }"
      >
        <n-icon :component="TimeOutline" :size="16" aria-hidden="true" />
        {{ $t("metric.connect.switcher.history") }}
      </RouterLink>
    </nav>
  </div>
</template>

<style scoped>
.conn-switcher {
  display: flex;
  align-items: center;
  justify-content: space-between;
  flex-wrap: wrap;
  gap: 8px 12px;
  width: 100%;
  min-width: 0;
}
.conn-switcher .pg-switch {
  flex-wrap: wrap;
}
@media (max-width: 760px) {
  .conn-switcher {
    align-items: flex-start;
  }
  .conn-modes {
    width: 100%;
  }
  .conn-modes > a {
    flex: 1;
  }
}
</style>
