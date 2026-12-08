import { expect, test } from "./fixtures";

const NOW = 1_795_000_000;

const scope = {
  scope_id: "scope-default",
  scope_kind: "default_lan",
  scope_ref: null,
  preferred_primary_egress: "wiring-mihomo",
  standby_egress: "wiring-singbox",
  active_egress: "wiring-mihomo",
  failover_policy: "on_unexpected_failure",
  ipv6_policy: "direct",
  state: "normal",
  maintenance: false,
  last_switch_at: null,
  switch_count_1h: 0,
  health_epoch: 1,
  last_reason: "app_start_reattach",
  version: 221,
  readonly: true,
  ipv4_cidrs: [],
  system_flow: {
    system_flow_id: "flow-default",
    flow_id: 0,
    flow_config_id: null,
    target_egress: "wiring-mihomo",
    fallback_action: "direct",
    compiled_revision: 1,
    state: "active",
    last_error: null,
  },
};

const wirings = [
  {
    wiring_id: "wiring-mihomo",
    app_id: "mihomo",
    wiring_kind: "tun",
    iface_name: "mihomo-tun",
    link_id: "link-mihomo",
    subnet: "198.18.0.1/30",
    mixed_port: 7890,
    controller_port: 9090,
    dns_port: null,
    dns_upstream: null,
    mtu: 9000,
    state: "active",
    last_error: null,
    last_health_at: NOW,
    last_ifindex: 185,
    health_json: {
      process_alive: true,
      mixed_port_ok: true,
      tun_present: true,
      checked_at: NOW,
      ifindex: 185,
    },
  },
  {
    wiring_id: "wiring-singbox",
    app_id: "sing-box",
    wiring_kind: "tun",
    iface_name: "singbox-tun",
    link_id: "link-singbox",
    subnet: "198.19.0.1/30",
    mixed_port: 7891,
    controller_port: 9091,
    dns_port: null,
    dns_upstream: null,
    mtu: 9000,
    state: "active",
    last_error: null,
    last_health_at: NOW,
    last_ifindex: 186,
    health_json: {
      process_alive: true,
      mixed_port_ok: true,
      tun_present: true,
      checked_at: NOW,
      ifindex: 186,
    },
  },
];

const switches = [
  {
    event_id: "evt-1",
    scope_id: "scope-default",
    event_type: "auto_failover",
    actor: "system",
    reason: "active_unhealthy",
    from_egress: "wiring-mihomo",
    to_egress: "wiring-singbox",
    result: "success",
    occurred_at: NOW,
    completed_at: NOW,
    duration_ms: 1200,
    detail_json: null,
  },
  {
    event_id: "evt-2",
    scope_id: "scope-default",
    event_type: "auto_failback",
    actor: "system",
    reason: "active_recovered",
    from_egress: "wiring-singbox",
    to_egress: "wiring-mihomo",
    result: "success",
    occurred_at: NOW - 600,
    completed_at: NOW - 600,
    duration_ms: 800,
    detail_json: null,
  },
  {
    event_id: "evt-3",
    scope_id: "scope-default",
    event_type: "manual_switch",
    actor: "user",
    reason: "manual_switch",
    from_egress: "wiring-mihomo",
    to_egress: "wiring-singbox",
    result: "success",
    occurred_at: NOW - 1200,
    completed_at: NOW - 1200,
    duration_ms: null,
    detail_json: null,
  },
];

const publishes = Array.from({ length: 60 }, (_, i) => ({
  event_id: `evt-publish-${i}`,
  scope_id: "scope-default",
  event_type: "system_flow_publish",
  actor: "system",
  reason: "system_flow_publish",
  from_egress: null,
  to_egress: null,
  result: "success",
  occurred_at: NOW - 1800 - i * 60,
  completed_at: NOW - 1800 - i * 60,
  duration_ms: null,
  detail_json: null,
}));

const allEvents = [...switches, ...publishes];

test("shows TUN details on demand and the full event list only when asked", async ({
  page,
}) => {
  await page.route("**/api/v1/app-wirings", (route) =>
    route.fulfill({ json: { items: wirings, readonly: true } }),
  );
  await page.route("**/api/v1/scopes", (route) =>
    route.fulfill({
      json: { items: [scope], readonly: true, membership: "source_cidr" },
    }),
  );
  // 分页契约：服务端切片 + 回 total，前端据此算页数。
  await page.route("**/api/v1/failover-events**", (route) => {
    const url = new URL(route.request().url());
    const limit = Number(url.searchParams.get("limit") ?? 50);
    const offset = Number(url.searchParams.get("offset") ?? 0);
    route.fulfill({
      json: {
        items: allEvents.slice(offset, offset + limit),
        total: allEvents.length,
        limit,
        offset,
        readonly: true,
      },
    });
  });

  await page.goto("/network/egress");

  // 拓扑：来源 → 作用域判定 → 当前出口；出口池列出两条 TUN。
  const topo = page.locator(".topo");
  await expect(topo).toContainText("All LAN (default)");
  await expect(topo).toContainText("mihomo-tun");
  await expect(topo).toContainText("198.18.0.1/30");
  await expect(topo).toContainText("Proxy port:7890");
  await expect(page.locator(".topo-chip")).toHaveCount(2);
  await expect(page.locator(".topo-foot")).toContainText(
    "When both egresses are down: Direct",
  );

  const wiringCard = page
    .locator(".wiring-row")
    .filter({ hasText: "mihomo-tun" })
    .first();
  await expect(wiringCard).toContainText("198.18.0.1/30");
  await expect(wiringCard).not.toContainText("Wiring ID");

  await wiringCard.getByRole("button", { name: "Details" }).click();
  const drawer = page.locator(".n-drawer");
  await expect(drawer).toBeVisible();
  await expect(drawer).toContainText("mihomo wiring details");
  await expect(drawer).toContainText("TUN subnet");
  await expect(drawer).toContainText("198.18.0.1/30");
  await expect(drawer).toContainText("Interface index");
  await expect(drawer).toContainText("185");
  await expect(drawer).toContainText("wiring-mihomo");

  await page.keyboard.press("Escape");
  await expect(drawer).toBeHidden();

  // 默认面只给切换/控制事件，例行 Flow 发布不上首页。
  await expect(
    page.getByText("System Flow publish", { exact: true }),
  ).toHaveCount(0);

  await page.getByRole("button", { name: "Show all" }).click();
  const modal = page.locator(".n-modal");
  await expect(modal).toBeVisible();
  await expect(modal).toContainText("All switch events");
  await expect(modal).toContainText("63 total");
  await expect(
    modal.getByText("System Flow publish", { exact: true }).first(),
  ).toBeVisible();

  // 超过一页必须能在弹层里翻，不需要整表下载。
  await expect(modal).toContainText("Page 1 / 2");
  await modal.getByRole("button", { name: "Next" }).click();
  await expect(modal).toContainText("Page 2 / 2");
  await expect(
    modal.getByText("System Flow publish", { exact: true }).first(),
  ).toBeVisible();

  await page.keyboard.press("Escape");
  await expect(modal).toBeHidden();
});
