<script setup lang="ts">
import {
  type Connection,
  VueFlow,
  useVueFlow,
  type Padding,
} from "@vue-flow/core";
import { MiniMap } from "@vue-flow/minimap";
import { useElementSize } from "@vueuse/core";
import { useDialog, useMessage, useThemeVars } from "naive-ui";
import { changeColor } from "seemly";
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from "vue";
import { useI18n } from "vue-i18n";

import { add_controller, set_controller } from "@/api/network";
import FlowHeaderExtra from "@/components/topology/FlowHeaderExtra.vue";
import FlowNode from "@/components/topology/FlowNode.vue";
import RouterCoreNode from "@/components/topology/RouterCoreNode.vue";
import TopologyEdge from "@/components/topology/TopologyEdge.vue";
import MobileTopology from "@/components/topology/MobileTopology.vue";
import TopologyDetailDrawer from "./TopologyDetailDrawer.vue";
import { NetDev } from "@/lib/network/dev";
import { getBridgeAttachIssue } from "@/lib/network/topology";
import { IfaceZoneType } from "@landscape-router/types/api/schemas";
import { useIfaceNodeStore } from "@/stores/iface_node";
import { CORE_NODE_ID } from "@/stores/iface_node";
import { useTopologyMetricsStore } from "@/stores/topologyMetrics";

interface Props {
  fit_padding?: number;
  /** 选中接口的 ifindex，由页面持有：详情卡画在画布下方，不压在画布上。 */
  selected?: number | null;
}

const props = withDefaults(defineProps<Props>(), {
  // 原型画布内边距只有 16px（节点 x=canvas+16），默认 0.3 会把整图缩进 15% 边距。
  fit_padding: 0,
  selected: null,
});

const emit = defineEmits<{ "update:selected": [value: number | null] }>();

const { t } = useI18n();
const {
  fitView,
  getViewport,
  onNodeClick,
  onNodesChange,
  onPaneClick,
  setCenter,
  setViewport,
} = useVueFlow();
const message = useMessage();
const dialog = useDialog();
const ifaceNodeStore = useIfaceNodeStore();
const topologyMetrics = useTopologyMetricsStore();
const themeVars = useThemeVars();
const containerRef = ref<HTMLElement | null>(null);
const { width, height } = useElementSize(containerRef);
const selectedIfaceId = computed({
  get: () => props.selected ?? null,
  set: (value: number | null) => emit("update:selected", value),
});
const connectionLoading = ref(false);
const selectedEdgeId = ref<string | null>(null);

const MOBILE_BREAKPOINT = 960;
const MIN_READABLE_ZOOM = 0.78;
const MINIMAP_WIDTH = 150;
const MINIMAP_HEIGHT = 92;
const TOP_ALIGN_PADDING = 56;

const isDrawerMode = computed(
  () => width.value > 0 && width.value < MOBILE_BREAKPOINT,
);
const selectedIface = computed(() =>
  ifaceNodeStore.visible_net_devs.find(
    (dev) => dev.index === selectedIfaceId.value,
  ),
);
// 原型里选中口只加高亮环，不淡化其余节点；连线也不再按选中态变淡。
const highlightedIfaces = computed<Set<number> | undefined>(() => undefined);
const flowNodes = computed(() => {
  const highlighted = highlightedIfaces.value;

  return ifaceNodeStore.nodes.map((node) => {
    // 核心节点始终留在画面上：它不属于任何网口，选中某个口时不该被淡化。
    const is_core = node.id === CORE_NODE_ID;
    return {
      ...node,
      class:
        !is_core && highlighted && !highlighted.has(Number(node.id))
          ? "is-dimmed"
          : "",
    };
  });
});
const ifaceStatsByIfindex = computed(
  () =>
    new Map(topologyMetrics.iface_stats.map((item) => [item.ifindex, item])),
);
const flowEdges = computed(() => {
  const highlighted = highlightedIfaces.value;
  const devs = ifaceNodeStore.visible_net_devs;
  const by_index = new Map(devs.map((dev) => [dev.index, dev]));

  /**
   * 连线状态按原型五态取（`linkLegend` + `IFEDGES.st`，ostium-ia.html 1362–1368）：
   * 上/下联看对端是否 up；桥成员线看成员是否 up（idle 虚线、broken 红虚线）。
   */
  function stateOf(edge: { source: string; target: string; data?: any }) {
    const ids = [Number(edge.source), Number(edge.target)].filter(
      (id) => !Number.isNaN(id),
    );
    const member = ids
      .map((id) => by_index.get(id))
      .find((dev) => dev?.controller_id !== undefined);
    const peer =
      member ??
      ids.map((id) => by_index.get(id)).find((dev) => dev !== undefined);

    if (edge.data?.relation === "bridge") {
      return peer?.dev_status.t === "up" ? "idle" : "broken";
    }
    return peer?.dev_status.t === "up" ? "live" : "disabled";
  }

  return ifaceNodeStore.edges.map((edge) => {
    let dimmed = false;
    if (highlighted) {
      if (edge.source === CORE_NODE_ID || edge.target === CORE_NODE_ID) {
        const other = edge.source === CORE_NODE_ID ? edge.target : edge.source;
        dimmed = !highlighted.has(Number(other));
      } else {
        dimmed =
          !highlighted.has(Number(edge.source)) ||
          !highlighted.has(Number(edge.target));
      }
    }

    return {
      ...edge,
      data: { ...edge.data, state: stateOf(edge) },
      class: [
        "normal-edge",
        `state-${stateOf(edge)}`,
        edge.data?.relation ? `relation-${edge.data.relation}` : "",
        dimmed ? "is-dimmed" : "",
        edge.id === selectedEdgeId.value ? "is-selected" : "",
      ],
    };
  });
});
const miniMapMaskColor = computed(() =>
  changeColor(themeVars.value.primaryColor, { alpha: 0.08 }),
);
const miniMapMaskStrokeColor = computed(() =>
  changeColor(themeVars.value.primaryColor, { alpha: 0.4 }),
);
const flowStyle = computed(() => ({
  "--topology-flow-accent": changeColor(themeVars.value.primaryColor, {
    alpha: 0.16,
  }),
  "--topology-flow-accent-soft": changeColor(themeVars.value.infoColor, {
    alpha: 0.08,
  }),
  "--topology-flow-bg": themeVars.value.cardColor,
  "--topology-flow-bg-soft": themeVars.value.cardColor,
  "--topology-flow-edge": changeColor(themeVars.value.textColor3, {
    alpha: 0.62,
  }),
  "--topology-flow-edge-active": themeVars.value.primaryColor,
  "--topology-flow-minimap-bg": changeColor(themeVars.value.cardColor, {
    alpha: 0.96,
  }),
  "--topology-flow-minimap-border": changeColor(themeVars.value.borderColor, {
    alpha: 0.96,
  }),
  "--topology-flow-minimap-shadow": `0 10px 24px ${changeColor(
    themeVars.value.textColor1,
    {
      alpha: 0.1,
    },
  )}`,
}));

function closePanel() {
  selectedIfaceId.value = null;
}

/**
 * fitView 依赖 VueFlow 内部已完成节点测量：挂载首帧节点数还是 0 时它会保持
 * zoom=1，四列拓扑（WAN → 路由核心 → 接入口 → 桥成员，约 1230px）在 1440
 * 宽（画布 1104）下右侧接口会被裁掉。这里按实测包围盒再收敛一次，确保内容
 * 完整落在画布内，同时不低于可读缩放。
 */
async function ensureContentWithinView(mode: "overview" | "readable") {
  const shell = containerRef.value?.querySelector<HTMLElement>(".vue-flow");
  if (!shell) {
    return;
  }

  const nodes = [...shell.querySelectorAll<HTMLElement>(".vue-flow__node")];
  if (nodes.length === 0) {
    return;
  }

  const viewport = getViewport();
  const shell_rect = shell.getBoundingClientRect();
  const margin = 8;
  const rects = nodes.map((node) => node.getBoundingClientRect());
  const left = Math.min(...rects.map((rect) => rect.left));
  const right = Math.max(...rects.map((rect) => rect.right));
  const top = Math.min(...rects.map((rect) => rect.top));
  const bottom = Math.max(...rects.map((rect) => rect.bottom));

  const content_w = (right - left) / viewport.zoom;
  const content_h = (bottom - top) / viewport.zoom;
  const avail_w = shell_rect.width - margin * 2;
  const avail_h = shell_rect.height - margin * 2;
  const fitted = Math.min(1, avail_w / content_w, avail_h / content_h);

  if (fitted >= viewport.zoom - 0.005) {
    return;
  }

  const min_zoom = mode === "overview" ? 0.3 : MIN_READABLE_ZOOM;
  const zoom = Math.max(fitted, min_zoom);
  // 内容原点在画布坐标系里的位置（当前 zoom 与位移已知）
  const origin_x = (left - shell_rect.left - viewport.x) / viewport.zoom;
  const origin_y = (top - shell_rect.top - viewport.y) / viewport.zoom;
  const screen_left =
    shell_rect.left + margin + (avail_w - content_w * zoom) / 2;
  const screen_top = shell_rect.top + margin + (avail_h - content_h * zoom) / 2;

  await setViewport(
    {
      x: screen_left - shell_rect.left - origin_x * zoom,
      y: screen_top - shell_rect.top - origin_y * zoom,
      zoom,
    },
    { duration: 0 },
  );
}

async function fitTopology(mode: "overview" | "readable" = "readable") {
  // 面板打开时可用宽度只剩约 600px，整图 fit 会把内容缩到 0.4 以下、字全糊；
  // 改为保持当前缩放，只把被选中的接口推到面板左边（LS-27）
  if (panelOpen.value && mode === "readable") {
    await ensureSelectionVisible();
    return;
  }

  const pad_pct =
    `${(((1 - 1 / (1 + props.fit_padding)) * 100) / 2).toFixed(1)}%` as `${number}%`;
  const pad_px = `${468 + 32}px` as `${number}px`;
  const fit_params: {
    duration?: number;
    minZoom?: number;
    padding: Padding;
  } = {
    duration: 180,
    // 面板开着时仍然允许主动「适应视图」：给右侧面板留出宽度，整图缩在左边
    padding: panelOpen.value
      ? { top: pad_pct, right: pad_px, bottom: pad_pct, left: pad_pct }
      : props.fit_padding,
  };

  if (mode === "readable" && !panelOpen.value) {
    fit_params.minZoom = MIN_READABLE_ZOOM;
  }

  await fitView(fit_params);

  if (!panelOpen.value) {
    await ensureContentWithinView(mode);
  }

  if (
    !ifaceNodeStore.nodes.length ||
    (isDrawerMode.value && mode === "overview")
  ) {
    return;
  }

  // 图比画布矮很多时（例如只有两三层接口），贴顶对齐会把内容顶到一角，
  // 保留 fitView 的居中更自然（LS-27 面板打开后缩到 0.5 时尤其明显）
  const lanes =
    containerRef.value?.querySelector<HTMLElement>(".vue-flow__nodes");
  const content_height = lanes?.getBoundingClientRect().height ?? 0;
  if (content_height > 0 && content_height < height.value * 0.72) {
    return;
  }

  const viewport = getViewport();
  const top_y = Math.min(
    ...ifaceNodeStore.nodes.map(
      (node) => node.position?.y ?? TOP_ALIGN_PADDING,
    ),
  );
  const topPadding = isDrawerMode.value ? 80 : TOP_ALIGN_PADDING;
  const aligned_y = topPadding - top_y * viewport.zoom;

  if (Math.abs(viewport.y - aligned_y) > 1) {
    await setViewport(
      {
        x: viewport.x,
        y: aligned_y,
        zoom: viewport.zoom,
      },
      { duration: 160 },
    );
  }
}

// 面板是画布内的 absolute 元素（固定在右侧，宽 468px + 16px 边距），
// 这里保证选中的接口卡片落在面板左侧仍可见的位置（LS-27）
async function ensureSelectionVisible() {
  const shell = containerRef.value;
  const ifindex = selectedIfaceId.value;
  if (!shell || ifindex === null) {
    return;
  }

  // 面板与画布是同级节点，不在 shell 子树内，必须从 document 取；否则
  // panel 恒为 null、right_limit 退化成画布右边界，选中的接口仍被面板盖住。
  const panel = document.querySelector<HTMLElement>(".topology-side-panel");
  const node_el = shell.querySelector<HTMLElement>(
    `.vue-flow__node[data-id="${ifindex}"]`,
  );
  if (!node_el) {
    return;
  }

  const shell_rect = shell.getBoundingClientRect();
  const node_rect = node_el.getBoundingClientRect();
  const right_limit = panel
    ? panel.getBoundingClientRect().left
    : shell_rect.right;
  const margin = 16;

  let dx = 0;
  if (node_rect.right > right_limit - margin) {
    dx = right_limit - margin - node_rect.right;
  }
  if (node_rect.left + dx < shell_rect.left + margin) {
    dx = shell_rect.left + margin - node_rect.left;
  }
  if (Math.abs(dx) < 2) {
    return;
  }

  const viewport = getViewport();
  await setViewport(
    { x: viewport.x + dx, y: viewport.y, zoom: viewport.zoom },
    { duration: 200 },
  );
}

function scheduleFitTopology(mode: "overview" | "readable" = "readable") {
  void nextTick(() => {
    requestAnimationFrame(() => {
      void fitTopology(mode);
    });
  });
}

function handleFitOverview() {
  scheduleFitTopology("overview");
}

function handleMiniMapClick(params: { position: { x: number; y: number } }) {
  const viewport = getViewport();

  void setCenter(params.position.x, params.position.y, {
    duration: 180,
    zoom: viewport.zoom,
  });
}

function miniMapNodeColor(node: any) {
  const dev = node?.data;

  if (dev?.dev_kind === "bridge") {
    return changeColor(themeVars.value.textColor3, { alpha: 0.78 });
  }

  if (dev?.zone_type === IfaceZoneType.wan) {
    return changeColor(themeVars.value.warningColor, { alpha: 0.88 });
  }

  if (dev?.zone_type === IfaceZoneType.lan) {
    return changeColor(themeVars.value.infoColor, { alpha: 0.88 });
  }

  return changeColor(themeVars.value.successColor, { alpha: 0.84 });
}

function miniMapNodeStrokeColor() {
  return changeColor(themeVars.value.bodyColor, { alpha: 0.96 });
}

function findDeviceByNodeId(nodeId?: string | null) {
  if (!nodeId) {
    return undefined;
  }

  const ifindex = Number(nodeId);
  if (Number.isNaN(ifindex)) {
    return undefined;
  }

  return ifaceNodeStore.FIND_DEV_BY_IFINDEX(ifindex);
}

function getConnectionWarning(
  controller: NetDev | undefined,
  child: NetDev | undefined,
) {
  const issue = getBridgeAttachIssue(controller, child);

  switch (issue) {
    case "device_not_found":
      return t("topology.device_not_found");
    case "bridge_connection_rule":
      return t("topology.bridge_connection_rule");
    case "device_has_parent":
      return t("topology.device_has_parent");
    case "connect_unavailable":
      return t("topology.panel.connect_unavailable");
    case "wifi_client_mode_warning":
      return t("topology.wifi_client_mode_warning");
  }
}

async function handleConnect(connection: Connection) {
  if (connectionLoading.value) {
    return;
  }

  const controller = findDeviceByNodeId(connection.source);
  const child = findDeviceByNodeId(connection.target);
  const warning = getConnectionWarning(controller, child);

  if (warning) {
    message.warning(warning);
    return;
  }

  connectionLoading.value = true;

  try {
    await add_controller({
      link_name: child!.name,
      link_ifindex: child!.index,
      master_name: controller!.name,
      master_ifindex: controller!.index,
    });
    await ifaceNodeStore.UPDATE_INFO();
    selectedIfaceId.value = child!.index;
  } finally {
    connectionLoading.value = false;
  }
}

async function detachFromBridge(controller: NetDev, child: NetDev) {
  await set_controller({
    link_name: child.name,
    link_ifindex: child.index,
    master_name: null,
    master_ifindex: null,
  });
  selectedEdgeId.value = null;
  await ifaceNodeStore.UPDATE_INFO();
  selectedIfaceId.value = child.index;
  message.success(
    t("topology.panel.detach_success", {
      child: child.name,
      bridge: controller.name,
    }),
  );
}

function handleEdgeClick(payload: {
  edge?: { id: string; source: string; target: string };
}) {
  const edge = payload?.edge;
  if (!edge) return;

  const controller = findDeviceByNodeId(edge.source);
  const child = findDeviceByNodeId(edge.target);

  if (!controller || !child) return;
  if (controller.dev_kind !== "bridge") {
    message.warning(t("topology.panel.detach_bridge_only"));
    return;
  }
  if (child.controller_id !== controller.index) {
    message.warning(t("topology.panel.detach_not_member"));
    return;
  }

  selectedEdgeId.value = edge.id;
  dialog.warning({
    title: t("topology.panel.detach_title"),
    content: t("topology.panel.detach_content", {
      child: child.name,
      bridge: controller.name,
    }),
    positiveText: t("topology.panel.detach_confirm"),
    negativeText: "取消",
    positiveButtonProps: { type: "error", tertiary: true },
    onPositiveClick: async () => {
      try {
        await detachFromBridge(controller, child);
      } catch (error: any) {
        message.error(error?.message ?? t("topology.panel.detach_failed"));
      }
    },
  });
}

ifaceNodeStore.SETTING_CALL_BACK(() => {
  scheduleFitTopology(isDrawerMode.value ? "overview" : "readable");
});

watch(isDrawerMode, (drawer) => {
  if (drawer) scheduleFitTopology("overview");
});

// Feed measured node heights back into the layout store (batched per frame).
const pending_heights = new Map<string, number>();
let heights_flush_handle: number | null = null;

onNodesChange((changes) => {
  for (const change of changes) {
    if (change.type !== "dimensions" || !change.dimensions) {
      continue;
    }
    if (change.dimensions.height > 0) {
      pending_heights.set(change.id, change.dimensions.height);
    }
  }

  if (pending_heights.size === 0 || heights_flush_handle !== null) {
    return;
  }

  heights_flush_handle = requestAnimationFrame(() => {
    heights_flush_handle = null;
    if (pending_heights.size === 0) {
      return;
    }
    ifaceNodeStore.UPDATE_NODE_HEIGHTS(pending_heights);
    pending_heights.clear();
  });
});

/** 详情卡已移到画布下方，画布不再为右侧浮层让宽。 */
const panelOpen = computed(() => false);

watch(
  width,
  (currentWidth) => {
    if (currentWidth <= 0) {
      return;
    }

    ifaceNodeStore.SET_LAYOUT_CONTEXT(Math.round(currentWidth), 0);
  },
  { immediate: true },
);

watch(selectedIface, (value) => {
  if (!value && selectedIfaceId.value !== null) {
    selectedIfaceId.value = null;
  }
});

onMounted(() => {
  ifaceNodeStore.UPDATE_INFO();
  topologyMetrics.active = true;
  topologyMetrics.UPDATE_INFO();
});

onUnmounted(() => {
  ifaceNodeStore.SETTING_CALL_BACK();
  if (heights_flush_handle !== null) {
    cancelAnimationFrame(heights_flush_handle);
    heights_flush_handle = null;
  }
  topologyMetrics.active = false;
});

onNodeClick(({ node }) => {
  if (node.data?.virtual) {
    return;
  }
  selectedIfaceId.value = Number(node.id);
});

onPaneClick(() => {
  selectedEdgeId.value = null;
  closePanel();
});
</script>

<template>
  <div ref="containerRef" class="topology-shell" data-testid="topology-page">
    <MobileTopology v-if="isDrawerMode" />
    <VueFlow
      v-else
      class="topology-flow"
      :style="flowStyle"
      :nodes="flowNodes"
      :edges="flowEdges"
      :nodes-draggable="false"
      :nodes-connectable="true"
      :elements-selectable="false"
      :connect-on-click="false"
      :zoom-on-scroll="false"
      :fit-view-on-init="false"
      @nodes-initialized="isDrawerMode && scheduleFitTopology('overview')"
      :min-zoom="isDrawerMode ? 0.15 : 0.5"
      :pane-click-distance="4"
      @connect="handleConnect"
      @edge-click="handleEdgeClick"
    >
      <template #edge-topo="edgeProps">
        <TopologyEdge v-bind="edgeProps" />
      </template>

      <template #node-router-core="nodeProps">
        <RouterCoreNode :data="nodeProps.data" />
      </template>

      <template #node-netflow="nodeProps">
        <FlowNode
          :node="nodeProps.data"
          :metric="ifaceStatsByIfindex.get(Number(nodeProps.id))"
          :selected="selectedIfaceId === Number(nodeProps.id)"
          :dimmed="
            Boolean(
              highlightedIfaces && !highlightedIfaces.has(Number(nodeProps.id)),
            )
          "
        />
      </template>

      <FlowHeaderExtra @fit-view="handleFitOverview" />

      <div
        v-if="!isDrawerMode"
        class="topology-legend nopan"
        data-testid="topology-legend"
        :aria-label="t('topology.legend.title')"
      >
        <span
          v-for="item in [
            { key: 'live', cls: 'live' },
            { key: 'idle', cls: 'idle' },
            { key: 'disabled', cls: 'disabled' },
            { key: 'broken', cls: 'broken' },
            { key: 'port', cls: 'port' },
          ]"
          :key="item.key"
          class="topology-legend__item"
        >
          <i
            class="topology-legend__line"
            :class="'topology-legend__line--' + item.cls"
          />
          {{ t(`topology.legend.${item.key}`) }}
        </span>
      </div>

      <div v-if="!isDrawerMode" class="topology-readonly nopan">
        {{ t("topology.board_readonly") }}
      </div>

      <MiniMap
        v-if="!isDrawerMode"
        class="topology-minimap"
        position="bottom-left"
        :aria-label="t('topology.minimap')"
        :height="MINIMAP_HEIGHT"
        :mask-border-radius="10"
        :mask-color="miniMapMaskColor"
        :mask-stroke-color="miniMapMaskStrokeColor"
        :mask-stroke-width="1.25"
        :node-border-radius="6"
        :node-color="miniMapNodeColor"
        :node-stroke-color="miniMapNodeStrokeColor"
        :node-stroke-width="1"
        :pannable="true"
        :width="MINIMAP_WIDTH"
        :zoomable="false"
        @click="handleMiniMapClick"
      />

      <TopologyDetailDrawer
        v-if="isDrawerMode"
        :node="selectedIface"
        :trap-focus="false"
        :block-scroll="false"
        @close="closePanel"
      />
    </VueFlow>
  </div>
</template>

<style>
@import "@vue-flow/core/dist/style.css";
@import "@vue-flow/core/dist/theme-default.css";
@import "@vue-flow/minimap/dist/style.css";
</style>

<style scoped>
.topology-shell {
  position: relative;
  width: 100%;
  min-height: 550px;
  height: 100%;
}

/* 画布只留卡片底色，不叠对角渐变：原型 `.ifcanvas` 是干净的卡面，
   绿色氛围光会把节点卡的 1px 边框吃掉（ostium-ia.html 152）。 */
.topology-flow {
  width: 100%;
  height: 100%;
  min-height: 550px;
  border-radius: var(--hig-r-card);
  background: var(--topology-flow-bg);
}

.topology-flow :deep(.vue-flow__node-netflow) {
  background: transparent;
  border: none;
  box-shadow: none;
  padding: 0;
  transition: opacity 0.18s ease;
}

.topology-flow :deep(.vue-flow__node-router-core) {
  background: transparent;
  border: none;
  box-shadow: none;
  padding: 0;
}

/* 线态全部落在 TopologyEdge 的 state-* 上（live/idle/disabled/broken），
   这里不再按 relation 覆写 dasharray，否则会把五种线态压成同一条灰线。 */

.topology-readonly {
  position: absolute;
  right: 14px;
  top: 14px;
  z-index: 5;
  display: inline-flex;
  align-items: center;
  height: 24px;
  padding: 0 10px;
  border-radius: 999px;
  background: var(--hig-hover);
  color: var(--hig-text3);
  font-size: 10.5px;
  line-height: 1;
  white-space: nowrap;
}

/* 原型 `.iflegend`（ostium-ia.html 194–202）：右 14 / 下 12、三列、字号 11、
   padding 8×11、gap 5×12，稿侧实测 390×53。 */
.topology-legend {
  position: absolute;
  right: 14px;
  bottom: 12px;
  z-index: 6;
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 5px 12px;
  width: 390px;
  box-sizing: border-box;
  padding: 9px 11px;
  border: 1px solid var(--hig-separator);
  background: var(--hig-card);
  font-size: var(--hig-ts-11);
  line-height: 14px;
  color: var(--hig-text3);
  border-radius: var(--hig-r-ctl);
  box-shadow: 0 1px 2px rgb(7 19 31 / 6%);
}

.topology-legend__item {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
  white-space: nowrap;
}

.topology-legend__line {
  width: 18px;
  flex: none;
  height: 0;
  border-top-width: 1.6px;
  border-top-style: solid;
  border-top-color: var(--hig-accent);
}

.topology-legend__line--idle {
  border-top-width: 1.2px;
  border-top-color: color-mix(in srgb, var(--hig-accent) 32%, transparent);
  opacity: 1;
}

.topology-legend__line--disabled {
  border-top-width: 1.2px;
  border-top-color: var(--hig-warn);
  border-top-style: dotted;
}

.topology-legend__line--broken {
  border-top-width: 1.4px;
  border-top-color: var(--hig-err);
  border-top-style: dashed;
}

.topology-legend__line--port {
  width: 12px;
  border: 1px solid var(--hig-err);
  border-radius: 999px;
  height: 12px;
  background: transparent;
}

.topology-flow :deep(.vue-flow__edge-path) {
  stroke-width: 2;
  stroke: var(--topology-flow-edge);
  transition: opacity 0.18s ease;
}

.topology-flow :deep(.vue-flow__edge.is-dimmed .vue-flow__edge-path) {
  opacity: 0.18;
}

.topology-flow :deep(.vue-flow__edge.animated path) {
  stroke-dasharray: 6 6;
}

.topology-flow :deep(.topology-minimap) {
  background: var(--topology-flow-minimap-bg);
  border: 1px solid var(--topology-flow-minimap-border);
  border-radius: 16px;
  box-shadow: var(--topology-flow-minimap-shadow);
  overflow: hidden;
}

/* 原型缩略图 `.ifmini`：left 344 / bottom 12、150×92、r10（ostium-ia.html 202）。 */
.topology-flow :deep(.vue-flow__panel.bottom.left) {
  left: 344px;
  bottom: 12px;
  margin: 0;
}

.topology-side-panel {
  position: absolute;
  z-index: 6;
  top: 16px;
  right: 16px;
  bottom: 16px;
  width: 468px;
  overflow: visible;
}

.topology-panel-enter-active,
.topology-panel-leave-active {
  transition:
    transform 0.22s ease,
    opacity 0.22s ease;
}

.topology-panel-enter-from,
.topology-panel-leave-to {
  opacity: 0;
  transform: translateX(14px);
}
</style>
