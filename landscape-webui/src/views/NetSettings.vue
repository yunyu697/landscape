<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import { useMessage } from "naive-ui";
import { IfaceZoneType } from "@landscape-router/types/api/schemas";

import PageFresh from "@/components/layout/PageFresh.vue";
import AppIcon from "@/components/icons/AppIcon.vue";
import TopologyDetailPanel from "@/components/topology/TopologyDetailPanel.vue";
import { add_controller, create_bridge } from "@/api/network";
import { NetDev } from "@/lib/network/dev";
import { useIfaceNodeStore } from "@/stores/iface_node";

const { t } = useI18n();
const message = useMessage();
const store = useIfaceNodeStore();

const selectedName = ref<string | null>(null);
const showAdd = ref(false);
const addType = ref<"bridge" | "vlan" | "pppoe">("bridge");
const bridgeName = ref("");
const initialMembers = ref<Set<string>>(new Set());
const creating = ref(false);
const createError = ref("");
const memberBusy = ref<string | null>(null);

const devs = computed(() =>
  store.visible_net_devs.filter(
    (d) => d.dev_type?.toLowerCase() !== "loopback",
  ),
);

const appMap = computed(() => store.app_wiring_by_iface);

const groups = computed(() => {
  const wan: NetDev[] = [];
  const lan: NetDev[] = [];
  const free: NetDev[] = [];
  const app: NetDev[] = [];
  for (const dev of devs.value) {
    if (appMap.value.has(dev.name)) {
      app.push(dev);
    } else if (dev.zone_type === IfaceZoneType.wan) {
      wan.push(dev);
    } else if (dev.zone_type === IfaceZoneType.lan) {
      lan.push(dev);
    } else {
      free.push(dev);
    }
  }
  return [
    {
      key: "wan",
      label: "netset.group_wan",
      desc: "netset.group_wan_desc",
      rows: wan,
    },
    {
      key: "lan",
      label: "netset.group_lan",
      desc: "netset.group_lan_desc",
      rows: lan,
    },
    {
      key: "free",
      label: "netset.group_unassigned",
      desc: "netset.group_unassigned_desc",
      rows: free,
    },
    {
      key: "app",
      label: "netset.group_app",
      desc: "netset.group_app_desc",
      rows: app,
    },
  ].filter((g) => g.rows.length > 0);
});

const selected = computed(
  () => devs.value.find((d) => d.name === selectedName.value) ?? null,
);
const selectedIsApp = computed(
  () => !!selected.value && appMap.value.has(selected.value.name),
);
const selectedIsBridge = computed(() => selected.value?.dev_kind === "bridge");
const selectedParent = computed(() => {
  const parent = selected.value?.controller_name;
  if (!parent) return null;
  return devs.value.find((d) => d.name === parent) ?? null;
});
const selectedIsMember = computed(
  () => !selectedIsBridge.value && selectedParent.value !== null,
);
const siblings = computed(() => {
  const parent = selected.value?.controller_name;
  if (!parent) return [];
  return devs.value.filter(
    (d) => d.controller_name === parent && d.name !== selected.value?.name,
  );
});
const members = computed(() =>
  selectedIsBridge.value
    ? devs.value.filter((d) => d.controller_name === selected.value?.name)
    : [],
);
const memberNames = computed(() => new Set(members.value.map((d) => d.name)));
const availablePorts = computed(() =>
  selectedIsBridge.value
    ? devs.value.filter(
        (d) =>
          d.dev_kind !== "bridge" &&
          !appMap.value.has(d.name) &&
          !memberNames.value.has(d.name),
      )
    : [],
);

const memberOptions = computed(() =>
  devs.value.filter(
    (d) => d.dev_kind !== "bridge" && !appMap.value.has(d.name),
  ),
);

const summary = computed(() => ({
  total: devs.value.length,
  configured: devs.value.filter(
    (d) =>
      !appMap.value.has(d.name) &&
      (d.zone_type === IfaceZoneType.wan || d.zone_type === IfaceZoneType.lan),
  ).length,
  unassigned: groups.value.find((g) => g.key === "free")?.rows.length ?? 0,
  app: groups.value.find((g) => g.key === "app")?.rows.length ?? 0,
}));

function zoneLabel(zone: IfaceZoneType) {
  if (zone === IfaceZoneType.wan) return "WAN";
  if (zone === IfaceZoneType.lan) return "LAN";
  return t("netset.port_role_free");
}

function zoneTone(zone: IfaceZoneType) {
  if (zone === IfaceZoneType.wan) return "prim";
  if (zone === IfaceZoneType.lan) return "mint";
  return "gray";
}

function portRole(dev: NetDev) {
  if (dev.zone_type === IfaceZoneType.wan) return t("netset.port_role_wan");
  if (dev.zone_type === IfaceZoneType.lan) return t("netset.port_role_lan");
  return t("netset.port_role_free");
}

/** 网桥成员的角色按所属网桥的归属推导：成员口自身 zone 可能仍是 undefined，
    但在 LAN 网桥下它实际承载 LAN，标成「未分配」会误导。 */
function memberRole(dev: NetDev) {
  if (dev.zone_type === IfaceZoneType.undefined && dev.controller_name) {
    const parent = devs.value.find((d) => d.name === dev.controller_name);
    if (parent?.zone_type === IfaceZoneType.lan) {
      return t("netset.port_role_lan_member");
    }
    if (parent?.zone_type === IfaceZoneType.wan) {
      return t("netset.port_role_wan_member");
    }
  }
  return portRole(dev);
}

function typeLabel(dev: NetDev) {
  if (dev.dev_kind === "bridge") return t("topology.bridge");
  if (dev.wifi_info) return "Wi-Fi";
  if (dev.dev_kind === "tun") return "TUN";
  return dev.dev_type || "—";
}

function statusLabel(dev: NetDev) {
  return dev.dev_status.t === "up"
    ? t("topology.link_state.up")
    : t("topology.link_state.down");
}

function attachLabel(dev: NetDev) {
  if (appMap.value.has(dev.name)) return t("netset.app_managed");
  return dev.controller_name || "—";
}

function selectNode(dev: NetDev) {
  selectedName.value = dev.name;
}

function toggleInitial(name: string) {
  const next = new Set(initialMembers.value);
  if (next.has(name)) next.delete(name);
  else next.add(name);
  initialMembers.value = next;
}

function openAdd() {
  addType.value = "bridge";
  bridgeName.value = "";
  initialMembers.value = new Set();
  createError.value = "";
  showAdd.value = true;
}

async function submitAdd() {
  if (addType.value !== "bridge") return;
  const name = bridgeName.value.trim();
  if (!name) {
    createError.value = t("netset.name_required");
    return;
  }
  if (!/^[A-Za-z0-9_-]{1,15}$/.test(name)) {
    createError.value = t("netset.name_invalid");
    return;
  }
  creating.value = true;
  createError.value = "";
  try {
    await create_bridge(name);
    await store.UPDATE_INFO();
    const bridge = devs.value.find((d) => d.name === name);
    if (bridge) {
      for (const memberName of initialMembers.value) {
        const member = devs.value.find((d) => d.name === memberName);
        if (!member) continue;
        await add_controller({
          link_name: member.name,
          link_ifindex: member.index,
          master_name: bridge.name,
          master_ifindex: bridge.index,
        });
      }
      await store.UPDATE_INFO();
      selectedName.value = bridge.name;
    }
    showAdd.value = false;
  } catch (e: any) {
    createError.value = t("netset.create_failed", {
      message: e?.response?.data?.message || e?.message || "",
    });
  } finally {
    creating.value = false;
  }
}

async function addMember(port: NetDev) {
  if (!selected.value) return;
  memberBusy.value = port.name;
  try {
    await add_controller({
      link_name: port.name,
      link_ifindex: port.index,
      master_name: selected.value.name,
      master_ifindex: selected.value.index,
    });
    await store.UPDATE_INFO();
    message.success(t("netset.member_added", { name: port.name }));
  } catch (e: any) {
    message.error(
      t("netset.member_failed", {
        message: e?.response?.data?.message || e?.message || "",
      }),
    );
  } finally {
    memberBusy.value = null;
  }
}

async function removeMember(port: NetDev) {
  memberBusy.value = port.name;
  try {
    await add_controller({
      link_name: port.name,
      link_ifindex: port.index,
      master_name: null,
      master_ifindex: null,
    });
    await store.UPDATE_INFO();
    message.success(t("netset.member_removed", { name: port.name }));
  } catch (e: any) {
    message.error(
      t("netset.member_failed", {
        message: e?.response?.data?.message || e?.message || "",
      }),
    );
  } finally {
    memberBusy.value = null;
  }
}

onMounted(async () => {
  await store.UPDATE_INFO();
  const query = new URLSearchParams(window.location.search).get("iface");
  if (query && devs.value.some((d) => d.name === query)) {
    selectedName.value = query;
  } else {
    selectedName.value = devs.value[0]?.name ?? null;
  }
});
</script>

<template>
  <div class="pg-page netset-page">
    <div class="pg-head">
      <div>
        <h2 class="pg-title">{{ t("routes.net-settings") }}</h2>
        <div class="pg-lede">{{ t("netset.page_lede") }}</div>
      </div>
      <PageFresh />
      <span class="pg-sp" />
    </div>

    <section class="pg-card netset-list">
      <div class="netset-list__head">
        <strong>{{ t("netset.title") }}</strong>
        <span class="netset-list__sum">
          {{
            t("netset.summary", {
              total: summary.total,
              configured: summary.configured,
              unassigned: summary.unassigned,
              app: summary.app,
            })
          }}
        </span>
        <span class="pg-sp" />
        <router-link class="netset-topology" to="/topology">
          <AppIcon role="network" :size="13" />
          {{ t("netset.topology_link") }}
        </router-link>
        <n-button size="small" type="primary" @click="openAdd">
          {{ t("netset.add_interface") }}
        </n-button>
      </div>

      <div class="netset-table-wrap">
        <table class="netset-table">
          <thead>
            <tr>
              <th>{{ t("netset.col_iface") }}</th>
              <th>{{ t("netset.col_zone") }}</th>
              <th>{{ t("netset.col_type") }}</th>
              <th>{{ t("netset.col_attach") }}</th>
              <th>{{ t("netset.col_status") }}</th>
              <th class="act">{{ t("netset.col_action") }}</th>
            </tr>
          </thead>
          <tbody>
            <template v-for="group in groups" :key="group.key">
              <tr class="grp">
                <td colspan="6">
                  <b>{{ t(group.label) }}</b>
                  <em>{{ group.rows.length }} · {{ t(group.desc) }}</em>
                </td>
              </tr>
              <tr
                v-for="dev in group.rows"
                :key="dev.name"
                :class="{
                  sel: dev.name === selectedName,
                  approw: appMap.has(dev.name),
                }"
                @click="selectNode(dev)"
              >
                <td>
                  <span class="nm">
                    {{ dev.name }}
                  </span>
                  <span class="sub">{{
                    appMap.has(dev.name)
                      ? t("netset.app_managed")
                      : typeLabel(dev)
                  }}</span>
                </td>
                <td>
                  <span class="chip" :data-tone="zoneTone(dev.zone_type)">
                    <i class="dot" />{{ zoneLabel(dev.zone_type) }}
                  </span>
                </td>
                <td>{{ typeLabel(dev) }}</td>
                <td class="dim">{{ attachLabel(dev) }}</td>
                <td>
                  <span
                    class="chip"
                    :data-tone="dev.dev_status.t === 'up' ? 'mint' : 'gray'"
                  >
                    <i class="dot" />{{ statusLabel(dev) }}
                  </span>
                </td>
                <td class="act">
                  <span class="lnk">{{
                    appMap.has(dev.name)
                      ? t("netset.action_view")
                      : t("netset.action_set")
                  }}</span>
                </td>
              </tr>
            </template>
          </tbody>
        </table>
        <div v-if="!devs.length" class="netset-empty">
          {{ t("netset.empty") }}
        </div>
      </div>
      <div class="netset-list__foot">
        <i class="dot gray" />
        {{ t("netset.app_row_hint") }}
      </div>
    </section>

    <section v-if="selected" class="pg-card netset-detail">
      <div class="netset-detail__head">
        <div>
          <strong>{{ selected.name }} · {{ t("netset.detail_title") }}</strong>
          <span class="meta">
            {{ zoneLabel(selected.zone_type) }} · {{ typeLabel(selected) }} ·
            {{ statusLabel(selected) }}
          </span>
        </div>
        <span class="pg-sp" />
        <span v-if="selectedIsApp" class="chip mint">
          <i class="dot" />{{ t("netset.readonly_app") }}
        </span>
      </div>

      <div v-if="selectedIsBridge" class="bridge-members">
        <div class="bridge-members__head">
          <b>{{ t("netset.members_title") }}</b>
          <span>{{ t("netset.members_desc") }}</span>
        </div>
        <div v-if="members.length" class="member-grid">
          <div v-for="port in members" :key="port.name" class="member-port on">
            <div class="member-port__id">
              <span class="mono">{{ port.name }}</span>
              <span class="chip" :data-tone="zoneTone(port.zone_type)">
                <i class="dot" />{{ memberRole(port) }}
              </span>
            </div>
            <n-button
              size="tiny"
              secondary
              :loading="memberBusy === port.name"
              @click="removeMember(port)"
              >{{ t("netset.remove_member") }}</n-button
            >
          </div>
        </div>
        <div v-else class="bridge-empty">{{ t("netset.members_empty") }}</div>

        <div class="bridge-members__sub">
          {{ t("netset.available_ports") }}
        </div>
        <div v-if="availablePorts.length" class="member-grid">
          <div
            v-for="port in availablePorts"
            :key="port.name"
            class="member-port"
          >
            <div class="member-port__id">
              <span class="mono">{{ port.name }}</span>
              <span class="chip" :data-tone="zoneTone(port.zone_type)">
                <i class="dot" />{{ memberRole(port) }}
              </span>
              <span v-if="port.controller_name" class="member-port__parent">
                {{ port.controller_name }}
              </span>
            </div>
            <n-button
              size="tiny"
              tertiary
              :loading="memberBusy === port.name"
              @click="addMember(port)"
              >{{ t("netset.add_member") }}</n-button
            >
          </div>
        </div>
        <div v-else class="bridge-empty">
          {{ t("netset.available_ports_empty") }}
        </div>
      </div>

      <div v-if="selectedIsMember" class="bridge-members peer-members">
        <div class="bridge-members__head">
          <b>{{ t("netset.parent_members_title") }}</b>
          <span>{{ t("netset.parent_members_desc") }}</span>
        </div>
        <div class="member-grid">
          <button
            v-if="selectedParent"
            type="button"
            class="member-port on"
            @click="selectNode(selectedParent)"
          >
            <div class="member-port__id">
              <span class="mono">{{ selectedParent.name }}</span>
              <span
                class="chip"
                :data-tone="zoneTone(selectedParent.zone_type)"
              >
                <i class="dot" />{{ memberRole(selectedParent) }}
              </span>
              <span class="member-port__parent">{{
                t("netset.member_of_bridge")
              }}</span>
            </div>
            <span class="peer-arrow">{{ t("netset.open_bridge") }}</span>
          </button>
          <button
            v-for="port in siblings"
            :key="port.name"
            type="button"
            class="member-port"
            @click="selectNode(port)"
          >
            <div class="member-port__id">
              <span class="mono">{{ port.name }}</span>
              <span class="chip" :data-tone="zoneTone(port.zone_type)">
                <i class="dot" />{{ memberRole(port) }}
              </span>
              <span class="member-port__parent">{{
                t("netset.sibling_member")
              }}</span>
            </div>
            <span class="peer-arrow">{{ t("netset.open_port") }}</span>
          </button>
        </div>
        <div v-if="!siblings.length" class="bridge-empty">
          {{ t("netset.no_siblings") }}
        </div>
        <div class="bridge-members__sub netset-safety">
          {{ t("netset.member_edit_hint") }}
        </div>
      </div>

      <div class="netset-detail__body">
        <TopologyDetailPanel
          :key="selected.index"
          :node="selected"
          :readonly="selectedIsApp"
          :show-readonly-banner="false"
        />
      </div>
    </section>

    <n-modal v-model:show="showAdd" :mask-closable="!creating">
      <n-card
        class="add-card"
        :title="t('netset.add_title')"
        :bordered="false"
        role="dialog"
        aria-modal="true"
      >
        <div class="add-desc">{{ t("netset.add_desc") }}</div>
        <div class="add-types">
          <button
            v-for="kind in ['bridge', 'vlan', 'pppoe'] as const"
            :key="kind"
            type="button"
            class="add-type"
            :class="{ on: addType === kind, planned: kind !== 'bridge' }"
            @click="addType = kind"
          >
            <span class="add-type__t"
              ><b>{{
                t(
                  kind === "bridge"
                    ? "netset.type_bridge"
                    : kind === "vlan"
                      ? "netset.type_vlan"
                      : "netset.type_pppoe",
                )
              }}</b>
              <em v-if="kind !== 'bridge'">{{ t("netset.planned") }}</em></span
            >
            <span class="add-type__d">{{
              t(
                kind === "bridge"
                  ? "netset.type_bridge_desc"
                  : kind === "vlan"
                    ? "netset.type_vlan_desc"
                    : "netset.type_pppoe_desc",
              )
            }}</span>
          </button>
        </div>

        <div v-if="addType === 'bridge'" class="add-form">
          <label class="add-row">
            <span>{{ t("netset.bridge_name") }}</span>
            <n-input
              v-model:value="bridgeName"
              :placeholder="t('netset.bridge_name_placeholder')"
              maxlength="15"
              show-count
            />
          </label>
          <div class="add-row add-row--block">
            <span>{{ t("netset.initial_members") }}</span>
            <div class="add-hint">{{ t("netset.initial_members_hint") }}</div>
            <div class="add-chips">
              <button
                v-for="port in memberOptions"
                :key="port.name"
                type="button"
                class="add-chip"
                :class="{ on: initialMembers.has(port.name) }"
                @click="toggleInitial(port.name)"
              >
                <span class="mono">{{ port.name }}</span>
                <em>{{ memberRole(port) }}</em>
              </button>
              <span v-if="!memberOptions.length" class="add-empty">{{
                t("netset.no_member")
              }}</span>
            </div>
          </div>
          <div v-if="createError" class="add-err">{{ createError }}</div>
        </div>
        <div v-else class="planned-note">{{ t("netset.planned_hint") }}</div>

        <template #footer>
          <n-flex justify="end">
            <n-button :disabled="creating" @click="showAdd = false">{{
              t("netset.cancel")
            }}</n-button>
            <n-button
              type="primary"
              :loading="creating"
              :disabled="addType !== 'bridge' || !bridgeName.trim()"
              @click="submitAdd"
            >
              {{ creating ? t("netset.creating") : t("netset.create") }}
            </n-button>
          </n-flex>
        </template>
      </n-card>
    </n-modal>
  </div>
</template>

<style scoped>
.netset-page {
  display: flex;
  flex-direction: column;
  gap: 16px;
}

.netset-list {
  /* 页面是固定高的纵向 flex，列表不能让详情卡挤扁，否则表尾会被 overflow:hidden 裁掉 */
  flex: 0 0 auto;
  border: 1px solid var(--hig-separator);
  border-radius: var(--hig-r-card);
  background: var(--hig-card);
  overflow: hidden;
}
.netset-list__head {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 14px 16px;
  border-bottom: 1px solid var(--hig-separator);
}
.netset-list__head strong {
  font-size: 14px;
  font-weight: 600;
  color: var(--hig-text);
}
.netset-list__sum {
  font-size: 11.5px;
  color: var(--hig-text3);
}
.netset-topology {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  height: 28px;
  padding: 0 10px;
  border: 1px solid var(--hig-separator);
  border-radius: var(--hig-r-ctl);
  color: var(--hig-text2);
  font-size: 11.5px;
  text-decoration: none;
}
.netset-topology:hover {
  border-color: var(--hig-accent);
  color: var(--hig-text);
}
.netset-table-wrap {
  overflow-x: auto;
}
.netset-table {
  width: 100%;
  border-collapse: collapse;
}
.netset-table th {
  padding: 8px 14px;
  border-bottom: 1px solid var(--hig-separator);
  background: var(--hig-field);
  color: var(--hig-text3);
  font-size: 11px;
  font-weight: 600;
  text-align: left;
  white-space: nowrap;
}
.netset-table td {
  padding: 10px 14px;
  border-bottom: 1px solid var(--hig-separator);
  color: var(--hig-text2);
  font-size: 12px;
}
.netset-table tr.grp td {
  padding: 6px 14px;
  background: var(--hig-field);
  color: var(--hig-text3);
  font-size: 10.5px;
}
.netset-table tr.grp b {
  color: var(--hig-text2);
  font-size: 11px;
}
.netset-table tr.grp em {
  margin-left: 8px;
  font-style: normal;
  color: var(--hig-text3);
}
.netset-table tbody tr:not(.grp) {
  cursor: pointer;
}
.netset-table tbody tr:not(.grp):hover td {
  background: var(--hig-field);
}
.netset-table tbody tr.sel td {
  background: color-mix(in srgb, var(--hig-accent) 7%, var(--hig-card));
}
.netset-table tbody tr.approw td {
  background: color-mix(in srgb, var(--hig-accent) 4%, var(--hig-card));
}
.netset-table .nm {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  color: var(--hig-text);
  font-weight: 600;
}
.netset-table .sub {
  display: block;
  margin-top: 2px;
  color: var(--hig-text3);
  font-size: 10.5px;
}
.netset-table .dim {
  color: var(--hig-text3);
}
.netset-table .act {
  text-align: right;
  white-space: nowrap;
}
.netset-table .lnk {
  color: var(--hig-accent);
  font-size: 11.5px;
  font-weight: 500;
}
.netset-table .chip {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  height: 20px;
  padding: 0 7px;
  border-radius: 999px;
  font-size: 10.5px;
  white-space: nowrap;
}
.netset-table .chip[data-tone="prim"] {
  background: color-mix(in srgb, var(--hig-accent) 12%, transparent);
  color: var(--hig-accent);
}
.netset-table .chip[data-tone="mint"] {
  background: color-mix(in srgb, var(--hig-mint, #2bb673) 14%, transparent);
  color: var(--hig-mint, #2bb673);
}
.netset-table .chip[data-tone="gray"] {
  background: var(--hig-field);
  color: var(--hig-text3);
}
.netset-table .dot {
  width: 5px;
  height: 5px;
  border-radius: 50%;
  background: currentColor;
}
.netset-list__foot {
  display: flex;
  align-items: flex-start;
  gap: 7px;
  padding: 10px 14px;
  color: var(--hig-text3);
  font-size: 11px;
  line-height: 1.55;
}
.netset-list__foot .dot {
  width: 5px;
  height: 5px;
  margin-top: 6px;
  border-radius: 50%;
  background: var(--hig-text3);
}
.netset-empty {
  padding: 24px;
  color: var(--hig-text3);
  text-align: center;
  font-size: 12px;
}

.netset-detail {
  flex: 0 0 auto;
  border: 1px solid var(--hig-separator);
  border-radius: var(--hig-r-card);
  background: var(--hig-card);
  overflow: hidden;
}
.netset-detail__head {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 14px 20px;
  border-bottom: 1px solid var(--hig-separator);
}
.netset-detail__head strong {
  display: block;
  color: var(--hig-text);
  font-size: 15px;
  font-weight: 600;
}
.netset-detail__head .meta {
  display: block;
  margin-top: 3px;
  color: var(--hig-text3);
  font-size: 11.5px;
}
.netset-detail__head .chip {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  height: 22px;
  padding: 0 8px;
  border-radius: 999px;
  background: color-mix(in srgb, var(--hig-mint, #2bb673) 14%, transparent);
  color: var(--hig-mint, #2bb673);
  font-size: 11px;
}
.netset-detail__head .dot {
  width: 5px;
  height: 5px;
  border-radius: 50%;
  background: currentColor;
}
.netset-detail__body {
  padding: 12px 20px 20px;
}

.bridge-members {
  margin: 12px 20px 0;
  padding: 14px;
  border: 1px solid var(--hig-separator);
  border-radius: var(--hig-r-card);
  background: var(--hig-field);
}
.bridge-members__head {
  display: flex;
  align-items: baseline;
  gap: 8px;
}
.bridge-members__head b {
  color: var(--hig-text);
  font-size: 13px;
  font-weight: 600;
}
.bridge-members__head span {
  color: var(--hig-text3);
  font-size: 11px;
}
.member-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(190px, 1fr));
  gap: 8px;
  margin-top: 10px;
}
.member-port {
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
  padding: 8px 10px;
  border: 1px solid var(--hig-separator);
  border-radius: var(--hig-r-ctl);
  background: var(--hig-card);
  color: inherit;
  font: inherit;
  text-align: left;
  cursor: pointer;
}
.member-port.on {
  border-color: color-mix(in srgb, var(--hig-accent) 32%, var(--hig-separator));
  box-shadow: inset 3px 0 0 var(--hig-accent);
}
.member-port__id {
  display: flex;
  min-width: 0;
  flex: 1;
  flex-wrap: wrap;
  align-items: center;
  gap: 5px;
}
.member-port__id .mono {
  color: var(--hig-text);
  font-size: 12px;
  font-weight: 600;
}
.member-port__id .chip {
  padding: 1px 6px;
  border-radius: 999px;
  background: var(--hig-field);
  color: var(--hig-text3);
  font-size: 9.5px;
}
.member-port__parent {
  color: var(--hig-text3);
  font-size: 10px;
}
.peer-arrow {
  flex: none;
  color: var(--hig-accent);
  font-size: 10.5px;
}
.netset-safety {
  margin-top: 12px;
  border-top-style: solid;
  color: var(--hig-text3);
  font-size: 11px;
  font-weight: 400;
  line-height: 1.55;
}
.bridge-members__sub {
  margin-top: 14px;
  padding-top: 10px;
  border-top: 1px dashed var(--hig-separator);
  color: var(--hig-text2);
  font-size: 11.5px;
  font-weight: 600;
}
.bridge-empty {
  margin-top: 8px;
  padding: 9px 10px;
  border-radius: 8px;
  background: var(--hig-card);
  color: var(--hig-text3);
  font-size: 11.5px;
}

/* 详情面板复用拓扑页的「内联卡片」形态 */
.netset-detail__body :deep(.topology-detail-shell) {
  display: block;
  height: auto;
  border-radius: 0;
  background: transparent;
  box-shadow: none;
  overflow: visible;
}
.netset-detail__body :deep(.topology-detail) {
  width: 100%;
  height: auto;
  border-radius: 0;
  background: transparent;
  backdrop-filter: none;
  overflow: visible;
}
.netset-detail__body :deep(.topology-detail__content) {
  height: auto;
  max-height: none;
  overflow: visible;
}
.netset-detail__body :deep(.topology-detail__content-inner) {
  width: auto;
  padding: 0;
}
.netset-detail__body :deep(.topology-detail__header) {
  display: none;
}
.netset-detail__body :deep(.topology-detail__rail-shell) {
  display: flex;
  width: 100%;
  height: auto;
  margin-bottom: 12px;
  padding: 0;
  border-right: 0;
  background: transparent;
}
.netset-detail__body :deep(.topology-detail__rail) {
  width: 100%;
  height: auto;
  flex-direction: row;
  flex-wrap: wrap;
  gap: 8px;
}
.netset-detail__body :deep(.topology-detail__rail-caption) {
  display: block;
  width: 100%;
  padding-bottom: 8px;
  color: var(--hig-text2);
  font-size: 12px;
  font-weight: 600;
  text-align: left;
}
.netset-detail__body :deep(.topology-detail__rail-button) {
  width: auto;
  height: 32px;
  padding: 0 14px;
  border: 1px solid var(--hig-separator);
  border-radius: var(--hig-r-ctl);
  background: var(--hig-card);
  color: var(--hig-text2);
  font-size: 12px;
}
.netset-detail__body :deep(.service-list) {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 10px;
  padding: 0;
  border: 0;
}
.netset-detail__body :deep(.service-list h4) {
  grid-column: 1 / -1;
  margin: 0;
  color: var(--hig-text2);
  font-size: 12px;
  font-weight: 600;
}
.netset-detail__body :deep(.service-row) {
  height: auto;
  flex-direction: column;
  align-items: flex-start;
  gap: 6px;
  padding: 10px 12px;
  border: 1px solid var(--hig-separator);
  border-radius: var(--hig-r-ctl);
  background: var(--hig-card);
  text-align: start;
}
.netset-detail__body :deep(.service-row + .service-row) {
  border-top: 1px solid var(--hig-separator);
}
.netset-detail__body :deep(.service-row .n-icon) {
  display: none;
}

.add-desc {
  color: var(--hig-text3);
  font-size: 11.5px;
}
.add-types {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 10px;
  margin-top: 14px;
}
.add-type {
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding: 12px;
  border: 1px solid var(--hig-separator);
  border-radius: 11px;
  background: var(--hig-card);
  color: var(--hig-text3);
  font: inherit;
  text-align: left;
  cursor: pointer;
}
.add-type.on {
  border-color: var(--hig-accent);
  background: color-mix(in srgb, var(--hig-accent) 7%, var(--hig-card));
  box-shadow: inset 3px 0 0 var(--hig-accent);
}
.add-type.planned {
  opacity: 0.72;
}
.add-type__t {
  display: flex;
  align-items: center;
  gap: 6px;
}
.add-type__t b {
  color: var(--hig-text);
  font-size: 13px;
}
.add-type__t em {
  padding: 1px 6px;
  border-radius: 999px;
  background: var(--hig-field);
  color: var(--hig-text3);
  font-size: 9.5px;
  font-style: normal;
}
.add-type__d {
  font-size: 11px;
  line-height: 1.5;
}
.add-form {
  margin-top: 14px;
}
.add-row {
  display: grid;
  grid-template-columns: 116px minmax(0, 1fr);
  gap: 6px 14px;
  align-items: center;
  padding: 10px 0;
  border-top: 1px solid var(--hig-separator);
}
.add-row > span {
  color: var(--hig-text2);
  font-size: 12px;
}
.add-row--block {
  align-items: start;
}
.add-row--block .add-chips,
.add-row--block .add-hint {
  grid-column: 2;
}
.add-hint {
  color: var(--hig-text3);
  font-size: 11px;
  line-height: 1.5;
}
.add-chips {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  margin-top: 4px;
}
.add-chip {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  height: 28px;
  padding: 0 9px;
  border: 1px solid var(--hig-separator);
  border-radius: 8px;
  background: var(--hig-field);
  color: var(--hig-text2);
  font: inherit;
  font-size: 11.5px;
  cursor: pointer;
}
.add-chip.on {
  border-color: var(--hig-accent);
  background: color-mix(in srgb, var(--hig-accent) 9%, var(--hig-card));
  color: var(--hig-text);
  font-weight: 600;
}
.add-chip em {
  color: var(--hig-text3);
  font-size: 9.5px;
  font-style: normal;
  font-weight: 400;
}
.add-empty {
  color: var(--hig-text3);
  font-size: 11.5px;
}
.add-err {
  padding: 4px 0;
  color: var(--hig-danger, #d64545);
  font-size: 11.5px;
}
.planned-note {
  margin-top: 14px;
  padding: 10px 12px;
  border: 1px solid
    color-mix(in srgb, var(--hig-amber, #b8860b) 35%, var(--hig-separator));
  border-radius: 8px;
  background: color-mix(in srgb, var(--hig-amber, #b8860b) 8%, var(--hig-card));
  color: var(--hig-text2);
  font-size: 11.5px;
  line-height: 1.55;
}
.add-card {
  width: min(720px, calc(100vw - 32px));
}

@media (max-width: 900px) {
  .netset-list__head {
    flex-wrap: wrap;
  }
  .netset-list__sum {
    width: 100%;
  }
  .netset-detail__body :deep(.service-list) {
    grid-template-columns: 1fr;
  }
  .add-types {
    grid-template-columns: 1fr;
  }
}
</style>
