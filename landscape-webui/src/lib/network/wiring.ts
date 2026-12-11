import { IfaceZoneType } from "@landscape-router/types/api/schemas";
import type { NetDev } from "./dev";

/**
 * 接口接线的真实模型（不是画布上的拖线）：
 *   none   未接入   → zone undefined，且没有 controller（不参与转发）
 *   core   接入核心 → zone wan（上联出口）或 lan（下接入）
 *   bridge 加入网桥 → zone undefined，controller 指向网桥
 *
 * 画布上的连线只是这份设置的推导结果；这里给出「草稿 → 顺序 API 调用」的纯函数，
 * 组件只负责执行，便于单测覆盖切换顺序。
 */

export type WiringOwn = "none" | "core" | "bridge";
export type WiringDir = "up" | "down";

export interface WiringBridge {
  name: string;
  ifindex: number;
}

export interface WiringState {
  own: WiringOwn;
  dir: WiringDir;
  bridge_name: string | null;
}

export interface WiringDraft extends WiringState {
  /** 保存时要断开的目标网桥成员（接口名，不含当前口）。 */
  detach: string[];
}

export type WiringOp =
  | { kind: "detach"; iface: string }
  | { kind: "zone"; iface: string; zone: IfaceZoneType }
  | {
      kind: "attach";
      iface: string;
      master_name: string;
      master_ifindex: number;
    };

const ZONE_UNDEFINED = IfaceZoneType.undefined;

export function bridgeOf(node: NetDev, bridges: WiringBridge[]) {
  if (node.controller_id === undefined) {
    return undefined;
  }
  return (
    bridges.find((bridge) => bridge.ifindex === node.controller_id) ??
    (node.controller_name
      ? { name: node.controller_name, ifindex: node.controller_id }
      : undefined)
  );
}

/** 从后端真值读出当前生效的接线（用于打开详情时的初值）。 */
export function readWiring(node: NetDev, bridges: WiringBridge[]): WiringState {
  const bridge = bridgeOf(node, bridges);

  if (node.dev_kind !== "bridge" && bridge) {
    return { own: "bridge", dir: "down", bridge_name: bridge.name };
  }

  if (node.zone_type === ZONE_UNDEFINED) {
    return { own: "none", dir: "down", bridge_name: null };
  }

  return {
    own: "core",
    dir: node.zone_type === IfaceZoneType.wan ? "up" : "down",
    bridge_name: null,
  };
}

export function initialDraft(
  node: NetDev,
  bridges: WiringBridge[],
): WiringDraft {
  return { ...readWiring(node, bridges), detach: [] };
}

export function draftChanged(
  node: NetDev,
  draft: WiringDraft,
  bridges: WiringBridge[],
) {
  const saved = readWiring(node, bridges);
  if (draft.own !== saved.own || draft.dir !== saved.dir) {
    return true;
  }
  if (draft.own === "bridge" && draft.bridge_name !== saved.bridge_name) {
    return true;
  }
  return draft.own === "bridge" && draft.detach.length > 0;
}

/**
 * 生成保存接线要按顺序执行的 API 操作。空数组表示已生效、无需下发。
 *
 * 顺序约束：
 * - 变成网桥成员必须先回到 zone undefined，再挂 controller
 *   （后端 change_zone(Wan) 会顺带摘 controller，Lan 不会）。
 * - 接回核心必须先摘 controller，再落 zone；否则网桥成员还占着链路。
 * - 「未接入」先摘 controller，再清 zone。
 */
export function buildWiringPlan(
  node: NetDev,
  draft: WiringDraft,
  bridges: WiringBridge[],
): WiringOp[] {
  const ops: WiringOp[] = [];

  if (draft.own === "bridge") {
    if (node.dev_kind === "bridge") {
      return ops;
    }
    const bridge = draft.bridge_name
      ? bridges.find((item) => item.name === draft.bridge_name)
      : undefined;
    if (!bridge) {
      return ops;
    }

    if (node.controller_id !== bridge.ifindex) {
      if (node.zone_type !== ZONE_UNDEFINED) {
        ops.push({ kind: "zone", iface: node.name, zone: ZONE_UNDEFINED });
      }
      ops.push({
        kind: "attach",
        iface: node.name,
        master_name: bridge.name,
        master_ifindex: bridge.ifindex,
      });
    } else if (node.zone_type !== ZONE_UNDEFINED) {
      // controller 已经是这个网桥，但 zone 残留：只把 zone 清掉。
      ops.push({ kind: "zone", iface: node.name, zone: ZONE_UNDEFINED });
    }

    for (const member of draft.detach) {
      if (member !== node.name) {
        ops.push({ kind: "detach", iface: member });
      }
    }
    return ops;
  }

  if (node.controller_id !== undefined) {
    ops.push({ kind: "detach", iface: node.name });
  }

  if (draft.own === "none") {
    if (node.zone_type !== ZONE_UNDEFINED) {
      ops.push({ kind: "zone", iface: node.name, zone: ZONE_UNDEFINED });
    }
    return ops;
  }

  const target = draft.dir === "up" ? IfaceZoneType.wan : IfaceZoneType.lan;
  if (node.zone_type !== target) {
    ops.push({ kind: "zone", iface: node.name, zone: target });
  }
  return ops;
}

export type UplinkVerdict =
  { kind: "idle" } | { kind: "only" } | { kind: "second"; other: string };

/** 核心上联：不是禁止第二个，而是把「已有上联」如实报出来。 */
export function uplinkVerdict(
  node: NetDev,
  devices: NetDev[],
  draft: WiringDraft,
): UplinkVerdict {
  if (draft.own !== "core" || draft.dir !== "up") {
    return { kind: "idle" };
  }
  const others = devices.filter(
    (dev) => dev.name !== node.name && dev.zone_type === IfaceZoneType.wan,
  );
  if (others.length === 0) {
    return { kind: "only" };
  }
  return { kind: "second", other: others.map((dev) => dev.name).join(" / ") };
}

export function bridgeMembers(
  devices: NetDev[],
  bridge_ifindex: number | undefined,
) {
  if (bridge_ifindex === undefined) {
    return [] as NetDev[];
  }
  return devices.filter((dev) => dev.controller_id === bridge_ifindex);
}
