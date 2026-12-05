<script setup lang="ts">
import { computed } from "vue";
import { useRoute } from "vue-router";
import { useThemeVars } from "naive-ui";
import { PulseOutline, TimeOutline } from "@vicons/ionicons5";
import { useCapabilityStore } from "@/stores/capability";

const route = useRoute();
const theme = useThemeVars();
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
  <nav class="connect-switcher" :aria-label="$t('metric.connect.title')">
    <div class="sections">
      <RouterLink
        v-for="view in views"
        :key="view.name"
        :to="{ name: view.name, query: route.query }"
      >
        {{ $t(`metric.connect.${view.label}`) }}
      </RouterLink>
    </div>
    <div class="modes">
      <RouterLink :to="{ name: current.live, query: route.query }">
        <n-icon :component="PulseOutline" aria-hidden="true" />
        {{ $t("metric.connect.switcher.live") }}
      </RouterLink>
      <RouterLink
        v-if="capability.HAS('metric_persistent')"
        :to="{
          name: current.history ?? sections[0].history,
          query: route.query,
        }"
      >
        <n-icon :component="TimeOutline" aria-hidden="true" />
        {{ $t("metric.connect.switcher.history") }}
      </RouterLink>
    </div>
  </nav>
</template>

<style scoped>
/* 一行导航：维度（连接/网卡/源/目的）在左，时间模式（实时/历史）在右。
   旧版把两组控件上下各占一层，页面顶部因此常驻两排导航。 */
.connect-switcher {
  display: flex;
  align-items: center;
  justify-content: space-between;
  flex-wrap: wrap;
  gap: 6px 12px;
  width: 100%;
  min-width: 0;
}
.sections,
.modes {
  display: flex;
  align-items: center;
}
.sections {
  flex-wrap: wrap;
  gap: 2px;
}
.modes {
  gap: 2px;
  padding: 2px;
  border: 1px solid v-bind("theme.dividerColor");
  border-radius: 6px;
  background: v-bind("theme.cardColor");
}
.connect-switcher a {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  height: 18px;
  padding: 0 8px;
  line-height: 18px;
  border-radius: 5px;
  color: v-bind("theme.textColor2");
  text-decoration: none;
  white-space: nowrap;
  font-size: 13px;
}
.connect-switcher a:hover {
  background: v-bind("theme.hoverColor");
}
.connect-switcher a:focus-visible {
  outline: 2px solid v-bind("theme.primaryColor");
}
.connect-switcher a[aria-current="page"] {
  color: v-bind("theme.primaryColor");
  font-weight: 600;
}
.sections a[aria-current="page"] {
  text-decoration: underline;
  text-underline-offset: 5px;
}
.modes a[aria-current="page"] {
  background: color-mix(in srgb, v-bind("theme.primaryColor") 14%, transparent);
}
@media (max-width: 760px) {
  .connect-switcher {
    align-items: flex-start;
  }
  .modes {
    width: 100%;
  }
  .modes a {
    flex: 1;
    justify-content: center;
  }
}
</style>
