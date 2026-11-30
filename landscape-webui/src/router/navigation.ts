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
  },
  {
    name: "routes.metric-group",
    icon: QueryStatsRound,
    iconActive: QueryStatsFilled,
    children: [
      { name: "routes.dns-metric" },
      { name: "routes.self-monitor-memory", hideWhenUnavailable: true },
      { name: "routes.connect-live" },
      { name: "routes.connect-iface" },
      { name: "routes.connect-src" },
      { name: "routes.connect-dst" },
      { name: "routes.connect-history" },
    ],
  },
  {
    name: "routes.config",
    icon: SettingsRound,
    iconActive: SettingsFilled,
  },
];
