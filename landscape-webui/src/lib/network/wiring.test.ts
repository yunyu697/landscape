import { describe, expect, it } from "vitest";
import { IfaceZoneType } from "@landscape-router/types/api/schemas";
import type { NetDev } from "./dev";
import {
  bridgeMembers,
  buildWiringPlan,
  draftChanged,
  initialDraft,
  readWiring,
  uplinkVerdict,
} from "./wiring";

function dev(partial: Partial<NetDev> & { name: string; index: number }) {
  return {
    zone_type: IfaceZoneType.undefined,
    controller_id: undefined,
    controller_name: undefined,
    dev_kind: "ethernet",
    ...partial,
  } as unknown as NetDev;
}

const br_lan = { name: "br-lan", ifindex: 6 };
const bridges = [br_lan];
const ens18 = dev({ name: "ens18", index: 2, zone_type: IfaceZoneType.wan });
const ens19 = dev({
  name: "ens19",
  index: 3,
  controller_id: 6,
  controller_name: "br-lan",
});
const mihomo = dev({ name: "mihomo-tun", index: 186 });
const devices = [ens18, ens19, mihomo];

describe("readWiring", () => {
  it("treats a bridge member as bridge wiring", () => {
    expect(readWiring(ens19, bridges)).toEqual({
      own: "bridge",
      dir: "down",
      bridge_name: "br-lan",
    });
  });

  it("treats an unzoned interface without controller as not wired", () => {
    expect(readWiring(mihomo, bridges)).toEqual({
      own: "none",
      dir: "down",
      bridge_name: null,
    });
  });

  it("maps wan zone to core uplink", () => {
    expect(readWiring(ens18, bridges).own).toBe("core");
    expect(readWiring(ens18, bridges).dir).toBe("up");
  });
});

describe("buildWiringPlan", () => {
  it("detaches a bridge member before zoning it back to the core", () => {
    const draft = {
      ...initialDraft(ens19, bridges),
      own: "core" as const,
      dir: "up" as const,
      bridge_name: "br-lan",
    };
    expect(buildWiringPlan(ens19, draft, bridges)).toEqual([
      { kind: "detach", iface: "ens19" },
      { kind: "zone", iface: "ens19", zone: IfaceZoneType.wan },
    ]);
  });

  it("only clears the zone when a wan interface is unwired", () => {
    const draft = {
      ...initialDraft(ens18, bridges),
      own: "none" as const,
      dir: "down" as const,
    };
    expect(buildWiringPlan(ens18, draft, bridges)).toEqual([
      { kind: "zone", iface: "ens18", zone: IfaceZoneType.undefined },
    ]);
  });

  it("attaches an unzoned interface directly to the bridge", () => {
    const draft = {
      ...initialDraft(mihomo, bridges),
      own: "bridge" as const,
      dir: "down" as const,
      bridge_name: "br-lan",
    };
    expect(buildWiringPlan(mihomo, draft, bridges)).toEqual([
      {
        kind: "attach",
        iface: "mihomo-tun",
        master_name: "br-lan",
        master_ifindex: 6,
      },
    ]);
  });

  it("clears the zone before attaching a lan interface to the bridge", () => {
    const lan = dev({ name: "ens20", index: 9, zone_type: IfaceZoneType.lan });
    const draft = {
      ...initialDraft(lan, bridges),
      own: "bridge" as const,
      bridge_name: "br-lan",
    };
    expect(buildWiringPlan(lan, draft, bridges)).toEqual([
      { kind: "zone", iface: "ens20", zone: IfaceZoneType.undefined },
      {
        kind: "attach",
        iface: "ens20",
        master_name: "br-lan",
        master_ifindex: 6,
      },
    ]);
  });

  it("returns no ops when the draft already matches the backend", () => {
    expect(
      buildWiringPlan(ens18, initialDraft(ens18, bridges), bridges),
    ).toEqual([]);
    expect(
      buildWiringPlan(ens19, initialDraft(ens19, bridges), bridges),
    ).toEqual([]);
  });

  it("never attaches a bridge to itself", () => {
    const br = dev({
      name: "br-lan",
      index: 6,
      dev_kind: "bridge",
      zone_type: IfaceZoneType.lan,
    });
    const draft = {
      ...initialDraft(br, bridges),
      own: "bridge" as const,
      bridge_name: "br-lan",
    };
    expect(buildWiringPlan(br, draft, bridges)).toEqual([]);
    expect(draftChanged(br, draft, bridges)).toBe(true);
  });

  it("appends pending member detaches after the node ops", () => {
    const draft = {
      ...initialDraft(mihomo, bridges),
      own: "bridge" as const,
      bridge_name: "br-lan",
      detach: ["ens19"],
    };
    expect(buildWiringPlan(mihomo, draft, bridges)).toEqual([
      {
        kind: "attach",
        iface: "mihomo-tun",
        master_name: "br-lan",
        master_ifindex: 6,
      },
      { kind: "detach", iface: "ens19" },
    ]);
  });
});

describe("uplinkVerdict", () => {
  it("reports an existing uplink instead of silently allowing a second one", () => {
    const draft = {
      ...initialDraft(mihomo, bridges),
      own: "core" as const,
      dir: "up" as const,
    };
    expect(uplinkVerdict(mihomo, devices, draft)).toEqual({
      kind: "second",
      other: "ens18",
    });
  });

  it("is idle unless the draft is a core uplink", () => {
    const draft = initialDraft(mihomo, bridges);
    expect(uplinkVerdict(mihomo, devices, draft)).toEqual({ kind: "idle" });
  });
});

describe("bridgeMembers", () => {
  it("lists members by controller ifindex", () => {
    expect(bridgeMembers(devices, 6).map((item) => item.name)).toEqual([
      "ens19",
    ]);
    expect(bridgeMembers(devices, 9)).toEqual([]);
  });
});
