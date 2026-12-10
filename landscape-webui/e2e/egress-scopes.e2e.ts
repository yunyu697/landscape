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
  ipv6_cidrs: [],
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

// 切片 scope：v4 与 v6 成员同表，但两个家族分开下发；界面上要能一眼分清，
// 否则 `2408:…` 混在 v4 那一串里会被读成"某个奇怪的 v4 地址"。
const groupScope = {
  scope_id: "scope-group",
  scope_kind: "group",
  scope_ref: "lab-mixed",
  preferred_primary_egress: "wiring-singbox",
  standby_egress: null,
  active_egress: "wiring-singbox",
  failover_policy: "on_unexpected_failure",
  ipv6_policy: "direct",
  state: "normal",
  maintenance: false,
  last_switch_at: null,
  switch_count_1h: 0,
  health_epoch: 1,
  last_reason: "scope_cidrs_published",
  version: 222,
  readonly: false,
  ipv4_cidrs: ["192.168.5.10/32"],
  ipv6_cidrs: ["2408:8256:1475:5ee4::d0/128", "2408:8256:1475:5ee4::d1/128"],
  system_flow: {
    system_flow_id: "flow-group",
    flow_id: null,
    flow_config_id: null,
    target_egress: "wiring-singbox",
    fallback_action: "direct",
    compiled_revision: 2,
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
      json: {
        items: [scope, groupScope],
        readonly: true,
        membership: "source_cidr",
      },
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

  // 拼接 scope 的成员：v4/v6 同表但分家族展示，混着时两行都打标、地址都在；
  // 默认 scope 没有成员，仍显示"默认全部 LAN"，不因为新增一列而变形。
  const groupLane = page.locator(".topo-lane").nth(1);
  await expect(groupLane).toContainText("192.168.5.10/32");
  await expect(groupLane).toContainText("2408:8256:1475:5ee4::d0/128");
  await expect(groupLane.locator(".member-family")).toHaveCount(2);
  await expect(groupLane.locator(".member-family").first()).toHaveText(/IPv4/i);
  await expect(groupLane.locator(".member-family").last()).toHaveText(/IPv6/i);
  await expect(
    page.locator(".topo-lane").first().locator(".member-family"),
  ).toHaveCount(0);

  // 作用域卡片里同一份成员也用同一套家族标，读的人不必来回对照两种写法。
  const groupRow = page
    .locator(".scope-row")
    .filter({ hasText: "scope-group" })
    .first();
  await expect(groupRow.locator(".member-family")).toHaveCount(2);
  await expect(groupRow.locator(".member-text")).toHaveCount(2);
  await expect(groupRow.locator(".member-text").last()).toHaveText(
    "2408:8256:1475:5ee4::d0/128 2408:8256:1475:5ee4::d1/128",
  );

  // 地址可以整条掉到下一行（两个地址之间是空格，断在那里读得通），但不能在
  // 一条地址内部折断——`2408:…::` 与 `d0/128` 被劈成两截就看不出是同一条了。
  // 逐个 token 量客户端矩形：一个 token 落在多个矩形里 = 折在地址内部。
  const tokensIntact = await groupRow
    .locator(".member-text")
    .evaluateAll((els) =>
      els.map((el) => {
        const text = el.textContent ?? "";
        const node = el.firstChild;
        if (!node || node.nodeType !== Node.TEXT_NODE) return true;
        let offset = 0;
        return text
          .split(/\s+/)
          .filter(Boolean)
          .every((token) => {
            const start = text.indexOf(token, offset);
            offset = start + token.length;
            const range = document.createRange();
            range.setStart(node, start);
            range.setEnd(node, start + token.length);
            return range.getClientRects().length === 1;
          });
      }),
    );
  expect(tokensIntact.every(Boolean)).toBe(true);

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
