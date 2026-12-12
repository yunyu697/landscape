<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { useWindowSize } from "@vueuse/core";
import { useI18n } from "vue-i18n";
import { useRoute, useRouter } from "vue-router";
import CopyRight from "@/components/CopyRight.vue";
import AppIcon from "@/components/icons/AppIcon.vue";
import LandscapeMark from "@/components/brand/LandscapeMark.vue";
import { useCapabilityStore } from "@/stores/capability";
import { navigation, type NavigationItem } from "@/router/navigation";

const props = defineProps<{ mobile: boolean }>();
const route = useRoute();
const router = useRouter();
const { t } = useI18n();
const capabilityStore = useCapabilityStore();
const open = defineModel<boolean>("open", { default: false });
const { width: window_width } = useWindowSize();
const is_wide = computed(() => window_width.value >= 1280);
const expanded = ref(false);
// 移动端复用同一份 rail DOM：抽屉打开时按展开态渲染，关掉就滑出屏幕。
const show_full = computed(
  () => is_wide.value || expanded.value || props.mobile,
);

/** 侧栏结构是静态的七组（对齐原型 NAV）；应用详情从「应用管理」卡片进。 */
const nav = computed(() => navigation);

function isAvailable(item: NavigationItem): boolean {
  // 占位入口不绑路由，router.resolve 会拿不到 meta，直接放行让它在侧栏可见
  if (item.disabled) return true;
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

/**
 * 分组可折叠，对齐设计稿的 .grph + .grpbody 两层结构：
 * 组头只做层级（chevron + 13/600），导航是组里的项。
 * 默认全展开，避免进来就看不到入口；点组头才收起，点项才是导航。
 */
const collapsed = ref<Record<string, boolean>>({});
function isOpen(name: string) {
  return !collapsed.value[name];
}
function toggleGroup(group: NavigationItem) {
  // 折叠成图标栏时，点组图标先把 rail 展开，否则这一下只会改一个看不见的折叠态。
  if (!show_full.value) {
    expanded.value = true;
    return;
  }
  collapsed.value = {
    ...collapsed.value,
    [group.name]: !collapsed.value[group.name],
  };
}
/**
 * 原型 renderNav 每次 hashchange 都重建整份 nav，展开态一律回 1。
 * 这里照同一套手感：换页后所有分组恢复展开，不留上一页的折叠残留。
 */
watch(
  () => route.fullPath,
  () => {
    collapsed.value = {};
  },
);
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
        <strong>Ostium</strong>
        <span>Router Console</span>
      </div>
      <button
        v-if="!is_wide && !mobile"
        class="rail-toggle"
        :aria-label="
          show_full ? t('common.collapse_nav') : t('common.expand_nav')
        "
        :title="show_full ? t('common.collapse_nav') : t('common.expand_nav')"
        @click="expanded = !expanded"
      >
        <AppIcon
          :role="show_full ? 'chevron-left' : 'chevron-right'"
          :size="14"
        />
      </button>
      <button
        v-if="expanded && !mobile"
        class="rail-toggle"
        :aria-label="t('common.close_nav')"
        :title="t('common.close_nav')"
        @click="expanded = false"
      >
        <AppIcon role="chevron-left" :size="14" />
      </button>
      <button
        v-if="mobile"
        class="rail-toggle"
        :aria-label="t('common.close_nav')"
        :title="t('common.close_nav')"
        @click="open = false"
      >
        <AppIcon role="chevron-left" :size="14" />
      </button>
    </div>

    <div class="rail-scroll">
      <div
        v-for="group in railGroups"
        :key="group.name"
        class="rail-group"
        :class="{
          'is-active': isGroupActive(group),
          'rail-section': !!group.children?.length,
        }"
      >
        <button
          v-if="group.children?.length"
          class="rail-item rail-parent rail-head-btn"
          :class="{ 'is-open': isOpen(group.name) }"
          :aria-expanded="isOpen(group.name)"
          @click="toggleGroup(group)"
        >
          <span v-if="show_full" class="rail-caret">
            <AppIcon role="chevron-right" :size="11" />
          </span>
          <AppIcon
            v-else-if="group.iconRole"
            :role="group.iconRole"
            :size="20"
          />
          <span class="rail-label">{{ t(group.name) }}</span>
        </button>
        <button
          v-else
          class="rail-item rail-parent"
          :class="{ on: isGroupActive(group) }"
          @click="handleGroup(group)"
        >
          <AppIcon
            v-if="group.iconRole"
            :role="group.iconRole"
            :size="show_full ? 16 : 20"
          />
          <span class="rail-label">{{ t(group.name) }}</span>
        </button>

        <div
          v-if="show_full && group.children?.length && isOpen(group.name)"
          class="rail-children"
        >
          <button
            v-for="child in group.children"
            :key="child.name"
            class="rail-child"
            :class="{
              on:
                !child.disabled &&
                String(route.meta.activeMenu ?? route.name) === child.name,
              'is-soon': child.disabled,
            }"
            :disabled="child.disabled"
            :aria-current="
              !child.disabled &&
              String(route.meta.activeMenu ?? route.name) === child.name
                ? 'page'
                : undefined
            "
            @click="!child.disabled && openRoute(child.name)"
          >
            <AppIcon v-if="child.iconRole" :role="child.iconRole" :size="16" />
            <span v-else class="rail-child__dot" />
            <span>{{ t(child.name) }}</span>
          </button>
        </div>
      </div>
    </div>

    <div v-if="show_full" class="rail-foot">
      <CopyRight v-if="mobile" :icon="true" />
      <template v-else>Ostium</template>
    </div>
  </nav>
</template>
