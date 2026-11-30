<script setup lang="ts">
import { computed } from "vue";
import { useRouter, useRoute } from "vue-router";
import { useViewTabsStore } from "@/stores/view_tabs";
import { useCapabilityStore } from "@/stores/capability";
import { useI18n } from "vue-i18n";
import { navigation, type NavigationItem } from "@/router/navigation";

const router = useRouter();
const route = useRoute();
const viewTabs = useViewTabsStore();
const capabilityStore = useCapabilityStore();
const { t } = useI18n();

/** Only read-only views can be added to the System Overview workspace. */
const VIEW_GROUPS: { name: string; children: string[] }[] = [
  {
    name: "routes.network-status",
    children: ["routes.lan-devices", "routes.routes", "routes.ipv6-pd"],
  },
  {
    name: "routes.metric-group",
    children: [
      "routes.dns-metric",
      "routes.self-monitor-memory",
      "routes.connect-live",
      "routes.connect-iface",
      "routes.connect-src",
      "routes.connect-dst",
      "routes.connect-history",
    ],
  },
];

function available(name: string) {
  const capability = router.resolve({ name }).meta.capability;
  return typeof capability !== "string" || capabilityStore.HAS(capability);
}

const currentGroup = computed<NavigationItem | undefined>(() =>
  navigation.find(
    (group) =>
      group.name === route.name ||
      group.children?.some((child) => child.name === route.name),
  ),
);

const isOverview = computed(
  () => currentGroup.value?.name === "routes.dashboard",
);

const tabs = computed(() => {
  const group = currentGroup.value;
  if (isOverview.value) {
    return viewTabs.tabs.map((tab) => ({
      name: tab.name,
      path: router.resolve({ name: tab.name }).path,
      closable: tab.added,
    }));
  }
  return [];
});

const page_parent = computed(() => {
  const group = currentGroup.value;
  if (!group || group.name === "routes.dashboard") return undefined;
  if (!group.children?.some((child) => child.name === route.name)) return undefined;
  return t(group.name);
});

const page_title = computed(() => t(String(route.name)) || "Dashboard");

const pageOptions = computed(() =>
  VIEW_GROUPS.flatMap((group) =>
    group.children
      .filter(
        (name) =>
          available(name) && !viewTabs.tabs.some((tab) => tab.name === name),
      )
      .map((name) => ({
        key: name,
        label: `${t(group.name)} · ${t(name)}`,
      })),
  ),
);

function openPage(name: string) {
  viewTabs.addTab(name);
  router.push({ name });
}

function handleTagClose(name: string) {
  viewTabs.removeTab(name);
  if (String(route.name) === name) router.push("/");
}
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
        v-for="tab in tabs"
        :key="tab.name"
        class="m3-tab"
        :class="{ on: tab.path === route.path }"
        @click="router.push(tab.path)"
      >
        <span>{{ t(tab.name) || "Dashboard" }}</span>
        <span
          v-if="tab.closable"
          class="tab-close"
          role="button"
          aria-label="关闭页签"
          @click.stop="handleTagClose(tab.name)"
        >✕</span>
      </button>
    </div>
    <div v-if="isOverview" class="tab-actions">
      <n-dropdown
        trigger="click"
        placement="bottom-end"
        :options="pageOptions"
        @select="openPage"
      >
        <button
          class="tab-add"
          title="添加查看页签"
          aria-label="添加查看页签"
        >
          ＋
        </button>
      </n-dropdown>
    </div>
  </div>
</template>
