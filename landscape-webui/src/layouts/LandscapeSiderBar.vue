<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { useWindowSize } from "@vueuse/core";
import { ChevronLeftRound, ChevronRightRound } from "@vicons/material";
import { useI18n } from "vue-i18n";
import { useRoute, useRouter } from "vue-router";
import CopyRight from "@/components/CopyRight.vue";
import LandscapeMark from "@/components/brand/LandscapeMark.vue";
import { useCapabilityStore } from "@/stores/capability";
import { useAppsCatalog } from "@/stores/apps_catalog";
import { navigation, withApps, type NavigationItem } from "@/router/navigation";

const props = defineProps<{ mobile: boolean }>();
const route = useRoute();
const router = useRouter();
const { t } = useI18n();
const capabilityStore = useCapabilityStore();
const appsCatalog = useAppsCatalog();
const open = defineModel<boolean>("open", { default: false });
const { width: window_width } = useWindowSize();
const is_wide = computed(() => window_width.value >= 1280);
const expanded = ref(false);
// 移动端复用同一份 rail DOM：抽屉打开时按展开态渲染，关掉就滑出屏幕。
const show_full = computed(
  () => is_wide.value || expanded.value || props.mobile,
);

/** 应用组的孩子是动态的：启用了谁就多挂谁，应用管理固定在最后 */
const nav = computed(() => withApps(navigation, appsCatalog.enabledKinds));

function isAvailable(item: NavigationItem): boolean {
  if (item.children) return item.children.some((c) => isAvailable(c));
  const capability = router.resolve({ name: item.name }).meta.capability;
  return typeof capability !== "string" || capabilityStore.HAS(capability);
}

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
  <div
    v-if="mobile"
    class="rail-scrim"
    :class="{ show: open }"
    aria-hidden="true"
    @click="open = false"
  />

  <nav
    class="m3-rail"
    id="primary-navigation"
    tabindex="-1"
    :class="{
      'is-expanded': show_full,
      'is-mobile': mobile,
      'is-open': mobile && open,
    }"
    :inert="mobile && !open"
    :aria-label="t('common.main_nav')"
  >
    <div class="rail-head">
      <div class="rail-logo" aria-hidden="true"><LandscapeMark /></div>
      <div v-if="show_full" class="rail-brand">
        <strong>Landscape</strong>
        <span>Router Console</span>
      </div>
      <button
        v-if="!is_wide && !mobile"
        class="rail-toggle"
        :aria-label="show_full ? t('common.collapse_nav') : t('common.expand_nav')"
        :title="show_full ? t('common.collapse_nav') : t('common.expand_nav')"
        @click="expanded = !expanded"
      >
        <n-icon :size="20">
          <ChevronLeftRound v-if="show_full" />
          <ChevronRightRound v-else />
        </n-icon>
      </button>
      <button
        v-if="mobile"
        class="rail-toggle"
        :aria-label="t('common.close_nav')"
        :title="t('common.close_nav')"
        @click="open = false"
      >
        <n-icon :size="20">
          <ChevronLeftRound />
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
            :aria-current="
              String(route.meta.activeMenu ?? route.name) === child.name
                ? 'page'
                : undefined
            "
            @click="openRoute(child.name)"
          >
            <span class="rail-child__dot" />
            <span>{{ t(child.name) }}</span>
          </button>
        </div>
      </div>
    </div>

    <div v-if="show_full" class="rail-foot">
      <CopyRight v-if="mobile" :icon="true" />
      <template v-else>Landscape Router</template>
    </div>
  </nav>
</template>
