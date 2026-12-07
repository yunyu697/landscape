import { RouteRecordRaw } from "vue-router";
import DNSMetricPage from "@/views/metric/DNSMetricPage.vue";
import LiveMetric from "@/views/metric/conn/LiveMetric.vue";
import ConnectHistoryPage from "@/views/metric/conn/ConnectHistoryPage.vue";
import IfaceMetric from "@/views/metric/conn/IfaceMetric.vue";
import LiveIpMetric from "@/views/metric/conn/LiveIpMetric.vue";

// 侧栏只有「DNS 指标」和「连接」两个入口，连接这侧的六个视图统一把高亮
// 归到 routes.connect-live：维度切换交给页面顶部的 switcher。
const CONN_MENU = "routes.connect-live";

const metric_route: Array<RouteRecordRaw> = [
  {
    path: "/metrics/conn/live",
    name: "routes.connect-live",
    component: LiveMetric,
  },
  {
    path: "/metrics/conn/history",
    name: "routes.connect-history",
    component: ConnectHistoryPage,
    meta: { capability: "metric_persistent", activeMenu: CONN_MENU },
  },
  {
    path: "/metrics/conn/iface",
    name: "routes.connect-iface",
    component: IfaceMetric,
    meta: { activeMenu: CONN_MENU },
  },
  {
    path: "/metrics/conn/src",
    name: "routes.connect-src",
    component: LiveIpMetric,
    props: { direction: "src" },
    meta: { activeMenu: CONN_MENU },
  },
  {
    path: "/metrics/conn/dst",
    name: "routes.connect-dst",
    component: LiveIpMetric,
    props: { direction: "dst" },
    meta: { activeMenu: CONN_MENU },
  },
  {
    path: "/metrics/conn/history-src",
    name: "routes.connect-history-src",
    component: ConnectHistoryPage,
    props: { direction: "src" },
    meta: {
      capability: "metric_persistent",
      activeMenu: CONN_MENU,
    },
  },
  {
    path: "/metrics/conn/history-dst",
    name: "routes.connect-history-dst",
    component: ConnectHistoryPage,
    props: { direction: "dst" },
    meta: {
      capability: "metric_persistent",
      activeMenu: CONN_MENU,
    },
  },
  {
    path: "/metrics/dns",
    name: "routes.dns-metric",
    component: DNSMetricPage,
  },
];

export default metric_route;
