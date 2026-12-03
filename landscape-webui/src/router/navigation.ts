import type { Component } from "vue";
import {
  AltRouteFilled,
  AltRouteRound,
  AppsFilled,
  AppsRound,
  DashboardFilled,
  DashboardRound,
  DevicesFilled,
  DevicesRound,
  DnsFilled,
  DnsRound,
  HubFilled,
  HubRound,
  InfoRound,
  QueryStatsFilled,
  QueryStatsRound,
  RouterFilled,
  RouterRound,
  PublicFilled,
  PublicRound,
  SettingsFilled,
  SettingsRound,
  ShieldFilled,
  ShieldRound,
  VerifiedFilled,
  VerifiedRound,
} from "@vicons/material";
import { BrandDocker } from "@vicons/tabler";
import { Docker } from "@vicons/fa";

export interface NavigationItem {
  name: string;
  icon?: Component;
  iconActive?: Component;
  children?: NavigationItem[];
  hideWhenUnavailable?: boolean;
}

/** kind → 该应用自己的路由名。侧边栏子菜单按这个挂。 */
export const APP_ROUTE: Record<string, string> = {
  mihomo: "routes.app-mihomo",
  "sing-box": "routes.app-singbox",
  tailscale: "routes.app-tailscale",
};

/**
 * 应用组：启用的应用排在前面（顺序由调用方按 orderApps 排好），
 * 「应用管理」永远最后——它是常驻入口，不跟着应用增删动位置。
 */
export function withApps(base: NavigationItem[], enabled: string[]): NavigationItem[] {
  return base.map((item) => {
    if (item.name !== "routes.apps") return item;
    const kids = enabled
      .filter((kind) => APP_ROUTE[kind])
      .map((kind) => ({ name: APP_ROUTE[kind] }));
    return { ...item, children: [...kids, { name: "routes.apps-manage" }] };
  });
}

export const navigation: NavigationItem[] = [
  {
    name: "routes.dashboard",
    icon: DashboardRound,
    iconActive: DashboardFilled,
  },
  {
    name: "routes.flow",
    icon: AltRouteRound,
    iconActive: AltRouteFilled,
  },
  {
    name: "routes.mac-binding",
    icon: DevicesRound,
    iconActive: DevicesFilled,
  },
  {
    name: "routes.network-status",
    icon: RouterRound,
    iconActive: RouterFilled,
    children: [
      { name: "routes.lan-devices" },
      { name: "routes.routes" },
      { name: "routes.ipv6-pd" },
    ],
  },
  {
    name: "routes.firewall-nat",
    icon: ShieldRound,
    iconActive: ShieldFilled,
    children: [
      { name: "routes.firewall" },
      { name: "routes.nat-v4" },
      { name: "routes.nat-v6" },
    ],
  },
  {
    name: "routes.dns",
    icon: DnsRound,
    iconActive: DnsFilled,
    children: [
      { name: "routes.dns-upstream" },
      { name: "routes.dns-redirect" },
    ],
  },
  {
    name: "routes.geo",
    icon: PublicRound,
    iconActive: PublicFilled,
    children: [{ name: "routes.geo-domain" }, { name: "routes.geo-ip" }],
  },
  {
    name: "routes.domains",
    icon: VerifiedRound,
    iconActive: VerifiedFilled,
    children: [
      { name: "routes.dns-provider-profiles" },
      { name: "routes.ddns" },
      { name: "routes.cert-accounts" },
      { name: "routes.certs" },
    ],
  },
  {
    name: "routes.gateway",
    icon: HubRound,
    iconActive: HubFilled,
  },
  {
    name: "routes.docker",
    icon: BrandDocker,
    iconActive: Docker,
  },
  {
    name: "routes.apps",
    icon: AppsRound,
    iconActive: AppsFilled,
    // 静态占位：侧栏的真实孩子由 withApps 按「已启用的应用」生成。
    // 标题栏（RouteTabs）读的是这份静态表，缺了 children 就判不出
    // 「应用 › xxx」这层父子，所以这里必须列全。
    children: [
      { name: "routes.app-mihomo" },
      { name: "routes.app-singbox" },
      { name: "routes.app-tailscale" },
      { name: "routes.apps-manage" },
    ],
  },
  {
    // 指标只留两个入口：DNS 指标、连接。连接的实时/历史/网卡/源/目的
    // 由页面顶部的 switcher 切，不再在侧栏重复列一遍。
    name: "routes.metric-group",
    icon: QueryStatsRound,
    iconActive: QueryStatsFilled,
    children: [
      { name: "routes.dns-metric" },
      { name: "routes.connect-live" },
    ],
  },
  {
    name: "routes.config",
    icon: SettingsRound,
    iconActive: SettingsFilled,
  },
  {
    // 以前只能从页脚版权行进，主导航里完全找不到。
    name: "routes.about",
    icon: InfoRound,
  },
];
