import type {
  LandscapeStatus,
  LandscapeSystemInfo,
  Capability,
} from "@landscape-router/types/api/schemas";
import axios from "axios";
import { applyInterceptors } from "@/api";
import { createLandscapeStatus } from "@/lib/sys";

import {
  getBasicSysInfo,
  getIntervalFetchInfo,
  getCpuCount,
  getCapabilities,
} from "@landscape-router/types/api/system-info/system-info";

const sysAxios = applyInterceptors(
  axios.create({ baseURL: "/api/v1/system", timeout: 15000 }),
);

/** 面板自己的 systemd 单元状态（systemctl 直读，未收录进生成类型）。 */
export interface LandscapeUnitState {
  unit: string;
  active: string;
  enabled: string;
}

export async function get_sysinfo(): Promise<LandscapeSystemInfo> {
  return await getBasicSysInfo();
}

/** 服务被 systemd 停掉/崩溃时，采样仍在跑，概览需要单独问一次 systemctl。 */
export async function get_service_state(): Promise<LandscapeUnitState> {
  const res: any = await sysAxios.get("/info/service");
  return (
    res?.data ?? {
      unit: "landscape.service",
      active: "unknown",
      enabled: "unknown",
    }
  );
}

export async function get_capabilities(): Promise<Capability[]> {
  return await getCapabilities({ silent: true });
}

export async function interval_fetch_info(): Promise<LandscapeStatus> {
  const data = await getIntervalFetchInfo();
  return createLandscapeStatus(data);
}

export async function get_cpu_count(): Promise<number> {
  return await getCpuCount();
}
