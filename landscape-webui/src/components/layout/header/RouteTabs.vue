<script setup lang="ts">
import { computed } from "vue";
import { useRouter, useRoute } from "vue-router";
import { useI18n } from "vue-i18n";
import { navigation, type NavigationItem } from "@/router/navigation";

const router = useRouter();
const route = useRoute();
const { t } = useI18n();

/** 概览永远只有这两页：系统概览是一张可增减卡片的画布，拓扑自己占满一屏 */
const OVERVIEW_TABS = [
  { name: "routes.dashboard", path: "/" },
  { name: "routes.topology", path: "/topology" },
];
const OVERVIEW_NAMES = OVERVIEW_TABS.map((tab) => tab.name);

const currentGroup = computed<NavigationItem | undefined>(() =>
  navigation.find(
    (group) =>
      group.name === route.name ||
      group.children?.some((child) => child.name === route.name),
  ),
);

const isOverview = computed(() => OVERVIEW_NAMES.includes(String(route.name)));

const page_parent = computed(() => {
  const group = currentGroup.value;
  if (!group || group.name === "routes.dashboard") return undefined;
  if (!group.children?.some((child) => child.name === route.name)) return undefined;
  return t(group.name);
});

const page_title = computed(() => t(String(route.name)) || "Dashboard");
</script>

<template>
  <div class="m3-tabs">
    <div v-if="!isOverview" class="page-location">
      <span v-if="page_parent" class="page-location__parent">{{ page_parent }}</span>
      <span v-if="page_parent" class="page-location__sep">›</span>
      <span class="page-location__current">{{ page_title }}</span>
    </div>
    <div v-else class="tabstrip">
      <button
        v-for="tab in OVERVIEW_TABS"
        :key="tab.name"
        class="m3-tab"
        :class="{ on: tab.path === route.path }"
        :aria-current="tab.path === route.path ? 'page' : undefined"
        @click="router.push(tab.path)"
      >
        <span>{{ t(tab.name) || "Dashboard" }}</span>
      </button>
    </div>
  </div>
</template>
