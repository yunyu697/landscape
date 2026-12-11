<script setup lang="ts">
import PageFresh from "@/components/layout/PageFresh.vue";
import { computed, ref } from "vue";
import { useI18n } from "vue-i18n";
import { Add } from "@vicons/carbon";

import MobileInterfaceList from "@/components/topology/MobileInterfaceList.vue";
import BridgeCreateModal from "@/components/iface/BridgeCreateModal.vue";
import NetFlow from "@/components/topology/NetFlow.vue";
import AppIcon from "@/components/icons/AppIcon.vue";
import { useMobileLayout } from "@/composables/useMobileLayout";
import { useIfaceNodeStore } from "@/stores/iface_node";
import { ServiceExhibitSwitch } from "@/lib/network/services";
import { IfaceZoneType } from "@landscape-router/types/api/schemas";
import type { IconRole } from "@/icons/lucide.gen";

interface TopoStat {
  key: string;
  label: string;
  value: number;
  note: string;
  icon: IconRole;
  tone: string;
}

const { t } = useI18n();
const mobile = useMobileLayout();
const mapOpen = ref(false);
const showBridge = ref(false);
const ifaceNodeStore = useIfaceNodeStore();

const devs = computed(() => ifaceNodeStore.net_devs);

/** 页头四卡：数量全部由画布同一份节点派生，不另起一套口径。 */
const stats = computed<TopoStat[]>(() => {
  const list = devs.value;
  const connected = list.filter((d) => d.dev_status.t === "up").length;
  const unzoned = list.filter(
    (d) => d.zone_type === IfaceZoneType.undefined && d.dev_kind !== "bridge",
  ).length;
  const services = list.reduce((n, d) => {
    const s = new ServiceExhibitSwitch(d as never);
    return (
      n +
      (s.mss_clamp ? 1 : 0) +
      (s.nat_config ? 1 : 0) +
      (s.firewall ? 1 : 0) +
      (s.ipv6pd ? 1 : 0)
    );
  }, 0);
  const ethernet = list.filter((d) => d.dev_type === "ethernet").length;
  const tun = list.filter((d) => d.dev_type !== "ethernet").length;
  return [
    {
      key: "ifaces",
      label: t("topology.stat_ifaces"),
      value: list.length,
      note: t("topology.stat_ifaces_note", { eth: ethernet, tun }),
      icon: "network",
      tone: "prim",
    },
    {
      key: "connected",
      label: t("topology.stat_connected"),
      value: connected,
      note: list
        .filter((d) => d.dev_status.t === "up")
        .map((d) => d.name)
        .slice(0, 3)
        .join(" · "),
      icon: "devices",
      tone: "prim",
    },
    {
      key: "services",
      label: t("topology.stat_services"),
      value: services,
      note: t("topology.stat_services_note"),
      icon: "flow",
      tone: "",
    },
    {
      key: "unzoned",
      label: t("topology.stat_unzoned"),
      value: unzoned,
      note: list
        .filter(
          (d) =>
            d.zone_type === IfaceZoneType.undefined && d.dev_kind !== "bridge",
        )
        .map((d) => d.name)
        .slice(0, 4)
        .join(" · "),
      icon: "warning",
      tone: "warn",
    },
  ];
});
</script>

<template>
  <div class="pg-page topology-page">
    <div class="pg-head">
      <div>
        <h2 class="pg-title">{{ t("routes.topology") }}</h2>
        <div class="pg-lede">{{ t("topology.page_lede") }}</div>
      </div>
      <PageFresh />
      <span class="pg-sp" />
      <div class="pg-actions">
        <div
          v-if="mobile"
          class="pg-switch"
          role="group"
          :aria-label="t('topology.interfaces')"
        >
          <label>
            <input
              type="radio"
              name="topology-view"
              :checked="!mapOpen"
              @change="mapOpen = false"
            />
            {{ t("topology.list_view") }}
          </label>
          <label>
            <input
              type="radio"
              name="topology-view"
              :checked="mapOpen"
              @change="mapOpen = true"
            />
            {{ t("topology.graph_view") }}
          </label>
        </div>
        <n-button
          size="small"
          :aria-label="t('common.create_bridge_device')"
          :title="t('common.create_bridge_device')"
          @click="showBridge = true"
        >
          <template #icon>
            <n-icon :component="Add" :size="16" />
          </template>
          {{ t("common.create_bridge_device") }}
        </n-button>
      </div>
    </div>

    <div class="pg-stats topology-stats">
      <div v-for="s in stats" :key="s.key" class="pg-stat">
        <div class="tp">
          <span class="ico" :data-tone="s.tone">
            <AppIcon :role="s.icon" :size="16" />
          </span>
          <span class="k">{{ s.label }}</span>
        </div>
        <div class="v">{{ s.value }}</div>
        <div class="f">{{ s.note || "--" }}</div>
      </div>
    </div>

    <section class="pg-card pg-board">
      <div class="pg-board__head">
        <strong>{{ t("topology.board_title") }}</strong>
        <span class="pg-board__note">{{ t("topology.board_note") }}</span>
        <span class="pg-sp" />
        <span class="pg-board__hint">{{ t("topology.board_readonly") }}</span>
      </div>
      <MobileInterfaceList v-if="mobile && !mapOpen" />
      <NetFlow v-else class="topology" />
    </section>

    <BridgeCreateModal v-model:show="showBridge" />
  </div>
</template>

<style scoped>
/* 画布按原型「接口拓扑」卡：卡头 16/600 + 12 说明，正文才放画布 */
.pg-board {
  display: flex;
  flex-direction: column;
  flex: 1 1 auto;
  min-height: 0;
  margin-bottom: 0;
  background: var(--hig-card);
  border: 1px solid var(--hig-separator);
  border-radius: var(--hig-r-card);
  overflow: hidden;
}
.pg-board__head {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 16px 20px 0;
  flex: 0 0 auto;
}
.pg-board__head > strong {
  font-size: 16px;
  font-weight: 600;
  line-height: 20px;
  color: var(--hig-text);
}
.pg-board__note,
.pg-board__hint {
  font-size: 12px;
  line-height: 16px;
  color: var(--hig-text3);
}
.pg-board__hint {
  white-space: nowrap;
}
.pg-board > .topology,
.pg-board > :deep(.topology-shell) {
  flex: 1 1 auto;
  min-height: 0;
  height: 100%;
}
.pg-board :deep(.topology-shell),
.pg-board :deep(.topology-flow) {
  min-height: 0;
}
</style>
