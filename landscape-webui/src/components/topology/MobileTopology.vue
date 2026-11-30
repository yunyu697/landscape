<script setup lang="ts">
import { computed, ref } from "vue";
import { useI18n } from "vue-i18n";
import { useThemeVars } from "naive-ui";
import { ChevronRight } from "@vicons/carbon";
import { get_visible_devices, useIfaceNodeStore } from "@/stores/iface_node";
import type { NetDev } from "@/lib/network/dev";
import TopologyDetailDrawer from "./TopologyDetailDrawer.vue";

const { t } = useI18n();
const theme = useThemeVars();
const store = useIfaceNodeStore();
const selectedIndex = ref<number>();

const devices = computed(() => get_visible_devices(store.net_devs, false));
const selected = computed(() => devices.value.find((d) => d.index === selectedIndex.value));

function parentName(index?: number) {
  if (index === undefined) return undefined;
  return store.FIND_DEV_BY_IFINDEX(index)?.name;
}

function zoneOf(dev: NetDev) {
  if (dev.zone_type && dev.zone_type !== "undefined") return dev.zone_type;
  if (dev.controller_id !== undefined) {
    const parent = store.FIND_DEV_BY_IFINDEX(dev.controller_id);
    if (parent?.zone_type && parent.zone_type !== "undefined") {
      return parent.zone_type;
    }
  }
  return "undefined";
}

function zoneLabel(dev: NetDev) {
  const zone = zoneOf(dev);
  return zone === "undefined" ? t("interface.zone_undefined") : zone.toUpperCase();
}
</script>

<template>
  <section class="mobile-topo" aria-label="移动拓扑">
    <div v-for="(dev, i) in devices" :key="dev.index" class="mt-row">
      <div class="mt-spine">
        <span class="mt-dot" :class="zoneOf(dev)" />
        <span v-if="i < devices.length - 1" class="mt-line" />
      </div>
      <button class="mt-card" @click="selectedIndex = dev.index">
        <div class="mt-head">
          <span class="mt-name">{{ dev.name }}</span>
          <span class="mt-state" :class="{ down: dev.dev_status.t !== 'up' }">
            {{ dev.dev_status.t === "up" ? "已连接" : t("topology.link_state." + dev.dev_status.t) }}
          </span>
          <span class="mt-chev"><ChevronRight /></span>
        </div>
        <div class="mt-meta">
          <span class="mt-zone">{{ zoneLabel(dev) }}</span>
          <span>{{ dev.dev_kind === "bridge" ? "网桥" : "以太网" }}</span>
          <span v-if="dev.controller_id !== undefined" class="mt-rel">
            ↔ {{ parentName(dev.controller_id) || "br-lan" }}
          </span>
        </div>
      </button>
    </div>
    <TopologyDetailDrawer :node="selected" @close="selectedIndex = undefined" />
  </section>
</template>

<style scoped>
.mobile-topo { padding: 12px 14px 24px; }
.mt-row { display: flex; gap: 8px; }
.mt-spine { position: relative; width: 14px; flex: 0 0 14px; display: flex; justify-content: center; }
.mt-dot { width: 8px; height: 8px; margin-top: 22px; border-radius: 50%; background: var(--m3-primary); box-shadow: 0 0 0 3px color-mix(in srgb, var(--m3-primary) 14%, transparent); }
.mt-dot.lan { background: #386A20; }
.mt-line { position: absolute; top: 30px; bottom: -8px; width: 1px; background: var(--m3-outline-variant); }
.mt-card { flex: 1; min-width: 0; margin-bottom: 10px; padding: 12px 14px; border: 0; border-radius: var(--m3-card-radius); background: var(--m3-card-bg); color: var(--m3-on-surface); text-align: left; }
.mt-head { display: flex; align-items: center; gap: 8px; }
.mt-name { font-size: 15px; font-weight: 600; }
.mt-state { margin-left: auto; font-size: 11px; color: var(--m3-success); }
.mt-state.down { color: var(--m3-on-surface-variant); }
.mt-chev { display: grid; place-items: center; width: 16px; color: var(--m3-on-surface-variant); }
.mt-meta { display: flex; flex-wrap: wrap; gap: 6px; margin-top: 8px; font-size: 11px; color: var(--m3-on-surface-variant); }
.mt-zone { padding: 1px 7px; border-radius: 8px; background: var(--m3-secondary-container); color: var(--m3-on-secondary-container); }
.mt-rel { color: var(--m3-primary); }
</style>
