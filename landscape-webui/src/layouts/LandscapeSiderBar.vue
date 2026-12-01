<script setup lang="ts">
import { computed, h, onMounted, ref, type Component, type VNodeChild } from "vue";
import { useWindowSize } from "@vueuse/core";
import { ChevronLeftRound, ChevronRightRound } from "@vicons/material";
import { NIcon, type MenuOption } from "naive-ui";
import { useI18n } from "vue-i18n";
import { useRoute, useRouter } from "vue-router";
import CopyRight from "@/components/CopyRight.vue";
import LandscapeMark from "@/components/brand/LandscapeMark.vue";
import { useCapabilityStore } from "@/stores/capability";
import { useAppsCatalog } from "@/stores/apps_catalog";
import { navigation, withApps, type NavigationItem } from "@/router/navigation";

const route = useRoute();
const router = useRouter();
const { t } = useI18n();
const capabilityStore = useCapabilityStore();
const appsCatalog = useAppsCatalog();
defineProps<{ mobile: boolean }>();
const open = defineModel<boolean>("open", { default: false });
const { width: window_width } = useWindowSize();
const is_wide = computed(() => window_width.value >= 1280);
const expanded = ref(false);
const show_full = computed(() => is_wide.value || expanded.value);

/** 应用组的孩子是动态的：启用了谁就多挂谁，应用管理固定在最后 */
const nav = computed(() => withApps(navigation, appsCatalog.enabledKinds));

function isAvailable(item: NavigationItem): boolean {
  if (item.children) return item.children.some((c) => isAvailable(c));
  const capability = router.resolve({ name: item.name }).meta.capability;
  return typeof capability !== "string" || capabilityStore.HAS(capability);
}

function buildMenu(items: NavigationItem[]): MenuOption[] {
  return items.flatMap(({ name, icon, children, hideWhenUnavailable }): MenuOption[] => {
    const options = children ? buildMenu(children) : undefined;
    const capability = children
      ? undefined
      : router.resolve({ name }).meta.capability;
    const disabled =
      typeof capability === "string" && !capabilityStore.HAS(capability);
    if (disabled && hideWhenUnavailable) return [];
    return [
      {
        key: name,
        label: t(name),
        icon: icon
          ? (() => h(NIcon, null, { default: () => h(icon as any) }) as any)
          : undefined,
        children: options,
        disabled: options ? options.every((child) => child.disabled) : disabled,
      },
    ];
  });
}

const menuOptions = computed(() => buildMenu(nav.value));
const railGroups = computed(() =>
  nav.value
    .filter((item) => isAvailable(item))
    .map((item) => ({
      ...item,
      children: item.children?.filter((c) => isAvailable(c)),
    })),
);

const activeMenu = computed(() => String(route.meta.activeMenu ?? route.name));

onMounted(() => {
  // 侧边栏要按「启用了哪些应用」长孩子，所以进来先拿一次目录
  appsCatalog.LOAD();
});

function isGroupActive(group: NavigationItem) {
  if (group.name === activeMenu.value) return true;
  return !!group.children?.some((c) => c.name === activeMenu.value);
}

function openRoute(name: string) {
  open.value = false;
  router.push({ name });
  if (!is_wide.value) expanded.value = false;
}

function handleGroup(group: NavigationItem) {
  if (group.children?.length) {
    if (!show_full.value) {
      expanded.value = true;
      return;
    }
    openRoute(group.children[0].name);
    return;
  }
  openRoute(group.name);
}
</script>

<template>
  <n-drawer v-if="mobile" v-model:show="open" placement="left" :width="280">
    <n-drawer-content
      :title="t('common.navigation')"
      closable
      :body-content-style="{ padding: 0 }"
    >
      <n-menu :options="menuOptions" :value="activeMenu" @update:value="openRoute" />
      <template #footer><CopyRight :icon="true" /></template>
    </n-drawer-content>
  </n-drawer>

  <nav
    v-else
    class="m3-rail"
    :class="{ 'is-expanded': show_full }"
    aria-label="主导航"
  >
    <div class="rail-head">
      <div class="rail-logo" aria-hidden="true"><LandscapeMark /></div>
      <div v-if="show_full" class="rail-brand">
        <strong>Landscape</strong>
        <span>Router Console</span>
      </div>
      <button
        v-if="!is_wide"
        class="rail-toggle"
        :aria-label="show_full ? '收起导航' : '展开导航'"
        :title="show_full ? '收起导航' : '展开导航'"
        @click="expanded = !expanded"
      >
        <n-icon :size="20">
          <ChevronLeftRound v-if="show_full" />
          <ChevronRightRound v-else />
        </n-icon>
      </button>
    </div>

    <div class="rail-scroll">
      <div
        v-for="group in railGroups"
        :key="group.name"
        class="rail-group"
        :class="{ 'is-active': isGroupActive(group) }"
      >
        <button
          class="rail-item rail-parent"
          :class="{ on: isGroupActive(group) && !group.children?.length }"
          :aria-current="isGroupActive(group) ? 'page' : undefined"
          @click="handleGroup(group)"
        >
          <n-icon
            v-if="group.icon"
            :component="
              (isGroupActive(group) && group.iconActive
                ? group.iconActive
                : group.icon) as any
            "
            :size="show_full ? 24 : 26"
          />
          <span class="rail-label">{{ t(group.name) }}</span>
        </button>

        <div v-if="show_full && group.children?.length" class="rail-children">
          <button
            v-for="child in group.children"
            :key="child.name"
            class="rail-child"
            :class="{ on: String(route.meta.activeMenu ?? route.name) === child.name }"
            @click="openRoute(child.name)"
          >
            <span class="rail-child__dot" />
            <span>{{ t(child.name) }}</span>
          </button>
        </div>
      </div>
    </div>

    <div v-if="show_full" class="rail-foot">Landscape Router</div>
  </nav>
</template>
