import type { IconRole } from "@/icons/lucide.gen";

export interface NavigationItem {
  name: string;
  /** 图标角色，取值见 design/icons/ICON-SPEC.md；渲染由 AppIcon 负责 */
  iconRole?: IconRole;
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
export function withApps(
  base: NavigationItem[],
  enabled: string[],
): NavigationItem[] {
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
    iconRole: "dashboard",
  },
  {
    name: "routes.flow",
    iconRole: "flow",
  },
  {
    name: "routes.mac-binding",
    iconRole: "devices",
  },
  {
    name: "routes.network-status",
    iconRole: "network",
    children: [
      { name: "routes.lan-devices" },
      { name: "routes.egress-scopes" },
      { name: "routes.routes" },
      { name: "routes.ipv6-pd" },
    ],
  },
  {
    name: "routes.firewall-nat",
    iconRole: "firewall",
    children: [
      { name: "routes.firewall" },
      { name: "routes.nat-v4" },
      { name: "routes.nat-v6" },
    ],
  },
  {
    name: "routes.dns",
    iconRole: "dns",
    children: [
      { name: "routes.dns-upstream" },
      { name: "routes.dns-redirect" },
    ],
  },
  {
    name: "routes.geo",
    iconRole: "geo",
    children: [{ name: "routes.geo-domain" }, { name: "routes.geo-ip" }],
  },
  {
    name: "routes.domains",
    iconRole: "domains",
    children: [
      { name: "routes.dns-provider-profiles" },
      { name: "routes.ddns" },
      { name: "routes.cert-accounts" },
      { name: "routes.certs" },
    ],
  },
  {
    name: "routes.gateway",
    iconRole: "gateway",
  },
  {
    name: "routes.docker",
    iconRole: "docker",
  },
  {
    name: "routes.apps",
    iconRole: "apps",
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
    iconRole: "metrics",
    children: [{ name: "routes.dns-metric" }, { name: "routes.connect-live" }],
  },
  {
    name: "routes.config",
    iconRole: "settings",
  },
  {
    // 以前只能从页脚版权行进，主导航里完全找不到。
    name: "routes.about",
    iconRole: "about",
  },
];
