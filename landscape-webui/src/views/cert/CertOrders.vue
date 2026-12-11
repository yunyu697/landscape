<script lang="ts" setup>
import {
  get_certs,
  get_cert_tasks,
  delete_cert,
  issue_cert,
  cancel_cert,
  revoke_cert,
  renew_cert,
} from "@/api/cert/order";
import type {
  CertConfig,
  CertTaskProgress,
} from "@landscape-router/types/api/schemas";
import { h, ref, onMounted, onUnmounted, computed, watch } from "vue";
import { useI18n } from "vue-i18n";
import {
  NButton,
  NTag,
  NFlex,
  NInput,
  NPopconfirm,
  type DataTableColumns,
} from "naive-ui";
import CertOrderEditModal from "@/components/cert/order/CertOrderEditModal.vue";
import CertInfoModal from "@/components/cert/order/CertInfoModal.vue";
import { useFrontEndStore } from "@/stores/front_end_config";

const items = ref<CertConfig[]>([]);
const task_progress = ref<Map<string, CertTaskProgress>>(new Map());
const now_ms = ref(Date.now());
const { t } = useI18n();
const frontEndStore = useFrontEndStore();
const show_edit_modal = ref(false);
const edit_id = ref<string | null>(null);
const show_info_modal = ref(false);
const current_info_cert = ref<CertConfig | null>(null);
const loading_ids = ref<Set<string>>(new Set());
const loading = ref(true);
const load_error = ref(false);
let poll_timer: ReturnType<typeof setInterval> | null = null;
let refresh_promise: Promise<void> | null = null;
let refresh_queued = false;

const has_processing = computed(() =>
  items.value.some((item) => item.status === "processing"),
);

async function refresh() {
  loading.value = true;
  if (refresh_promise) {
    refresh_queued = true;
    await refresh_promise;
    return;
  }

  load_error.value = false;
  refresh_promise = (async () => {
    do {
      refresh_queued = false;
      const [certs, tasks] = await Promise.all([get_certs(), get_cert_tasks()]);
      items.value = certs;
      task_progress.value = new Map(tasks.map((task) => [task.cert_id, task]));
      now_ms.value = Date.now();
    } while (refresh_queued);
  })();

  try {
    await refresh_promise;
  } catch {
    items.value = [];
    load_error.value = true;
  } finally {
    refresh_promise = null;
    loading.value = false;
  }
}

function start_polling() {
  if (poll_timer) return;
  poll_timer = setInterval(refresh, 5000);
}

function stop_polling() {
  if (poll_timer) {
    clearInterval(poll_timer);
    poll_timer = null;
  }
}

watch(has_processing, (val) => {
  if (val) {
    start_polling();
  } else {
    stop_polling();
  }
});

onMounted(async () => {
  await refresh();
});

onUnmounted(() => {
  stop_polling();
});

function status_type(status?: string) {
  switch (status) {
    case "valid":
      return "success";
    case "pending":
    case "ready":
    case "processing":
      return "warning";
    case "cancelled":
      return "default";
    case "invalid":
    case "expired":
    case "revoked":
      return "error";
    default:
      return "default";
  }
}

function phase_remaining(progress: CertTaskProgress): number | null {
  if (progress.phase_deadline == null) return null;
  return Math.max(
    0,
    Math.floor((progress.phase_deadline - now_ms.value) / 1000),
  );
}

function phase_label(progress: CertTaskProgress): string {
  const parts = [t(`cert.phase_${progress.phase}`)];
  if (progress.phase_detail) {
    parts.push(frontEndStore.MASK_INFO(progress.phase_detail));
  }
  const remaining = phase_remaining(progress);
  if (remaining != null && remaining > 0) {
    parts.push(`~${remaining}s`);
  }
  return parts.join(" · ");
}

function cert_type_label(ct?: CertConfig["cert_type"]) {
  if (!ct) return "-";
  if (ct.t === "acme") return t("cert.type_acme");
  if (ct.t === "generated") return t("cert.type_generated");
  if (ct.t === "manual") return t("cert.type_manual");
  return "-";
}

function cert_type_tag_type(ct?: CertConfig["cert_type"]) {
  if (!ct) return "default";
  if (ct.t === "acme") return "info";
  if (ct.t === "generated") return "warning";
  return "success";
}

function bool_label(v?: boolean) {
  return v ? t("common.enable") : t("common.disable");
}

function is_acme(row: CertConfig) {
  return row.cert_type?.t === "acme";
}

// 后端这个字段实测是秒（157766400 → 2019-12-30），这里兼容秒/毫秒两种单位，
// 避免哪天上游改成毫秒整列失效。
function to_ms(ts?: number | null) {
  if (!ts || !Number.isFinite(ts) || ts <= 0) return 0;
  return ts > 1e12 ? ts : ts * 1000;
}

function format_ts(ts?: number | null) {
  const ms = to_ms(ts);
  if (!ms) return t("cert.cert_time_unknown");
  const date = new Date(ms);
  const year = date.getFullYear();
  if (!Number.isFinite(year)) return t("cert.cert_time_unknown");
  // 自动兜底的 rcgen 自签证书：notBefore 是 rcgen 默认的 1975-01-01、notAfter 落在 2126，
  // 都是证书里真实写的值（不是我们编的占位），照实标成「自签默认 / 长期有效」更好读。
  if (year < 2000) return t("cert.cert_time_default");
  if (year > 2100) return t("cert.cert_time_long");
  return date.toLocaleDateString();
}

function setLoading(id: string, val: boolean) {
  if (val) {
    loading_ids.value.add(id);
  } else {
    loading_ids.value.delete(id);
  }
  loading_ids.value = new Set(loading_ids.value);
}

async function do_issue(id: string) {
  setLoading(id, true);
  try {
    await issue_cert(id);
    await refresh();
  } finally {
    setLoading(id, false);
  }
}

async function do_renew(id: string) {
  setLoading(id, true);
  try {
    await renew_cert(id);
    await refresh();
  } finally {
    setLoading(id, false);
  }
}

async function do_cancel(id: string) {
  setLoading(id, true);
  try {
    await cancel_cert(id);
    await refresh();
  } finally {
    setLoading(id, false);
  }
}

async function do_revoke(id: string) {
  setLoading(id, true);
  try {
    await revoke_cert(id);
    await refresh();
  } finally {
    setLoading(id, false);
  }
}

async function do_delete(id: string) {
  await delete_cert(id);
  await refresh();
}

function open_edit(id: string | null) {
  edit_id.value = id;
  show_edit_modal.value = true;
}

function open_info(cert: CertConfig) {
  current_info_cert.value = cert;
  show_info_modal.value = true;
}

// 页头四张 stat 卡的数据：证书总数 / 最近到期 / 有效 / 需处理。
// 只取真实字段（status、expires_at），不算占比以外的推断值。
const stats = computed(() => {
  const list = items.value;
  const total = list.length;
  const valid = list.filter((row) => row.status === "valid").length;
  const pending = list.filter((row) =>
    ["pending", "ready", "processing"].includes(row.status ?? ""),
  ).length;
  const bad = list.filter((row) =>
    ["expired", "invalid", "revoked", "cancelled"].includes(row.status ?? ""),
  ).length;
  let next: { days: number; domain: string } | null = null;
  for (const row of list) {
    if (row.status !== "valid" || !row.expires_at) continue;
    const days = Math.max(
      0,
      Math.ceil((to_ms(row.expires_at) - now_ms.value) / 86400000),
    );
    // 自签兜底证书的有效期就是 100 年（notAfter 2126），不当作「最近到期」。
    if (days > 36500) continue;
    if (!next || days < next.days) {
      next = { days, domain: row.domains?.[0] ?? row.name ?? "" };
    }
  }
  return { total, valid, pending, bad, next, need: pending + bad };
});

const query = ref("");
const filtered = computed(() => {
  const q = query.value.trim().toLowerCase();
  if (!q) return items.value;
  return items.value.filter((row) =>
    [row.name, ...(row.domains ?? [])]
      .filter(Boolean)
      .join(" ")
      .toLowerCase()
      .includes(q),
  );
});

const columns = computed<DataTableColumns<CertConfig>>(() => [
  {
    title: t("cert.cert_name"),
    key: "name",
    minWidth: 110,
    ellipsis: { tooltip: true },
    render(row) {
      return frontEndStore.MASK_INFO(row.name);
    },
  },
  {
    title: t("cert.cert_type"),
    key: "cert_type",
    width: 76,
    render(row) {
      return h(
        NTag,
        { size: "small", type: cert_type_tag_type(row.cert_type) },
        () => cert_type_label(row.cert_type),
      );
    },
  },
  {
    title: t("cert.cert_domains"),
    key: "domains",
    minWidth: 120,
    // 行高按合同固定 32：多域名不再换行堆标签（会把行撑到 45），改成单行顿号分隔 + 省略号，
    // 完整值由 ellipsis 的 tooltip 提供，和 name 列一致。
    ellipsis: { tooltip: true },
    render(row) {
      return (row.domains ?? [])
        .map((d: string) => frontEndStore.MASK_INFO(d))
        .join("、");
    },
  },
  {
    title: t("cert.for_api"),
    key: "for_api",
    width: 84,
    render(row) {
      return h(
        NTag,
        { size: "small", type: row.for_api ? "success" : "default" },
        () => bool_label(row.for_api),
      );
    },
  },
  {
    title: t("cert.for_gateway"),
    key: "for_gateway",
    width: 84,
    render(row) {
      return h(
        NTag,
        { size: "small", type: row.for_gateway ? "success" : "default" },
        () => bool_label(row.for_gateway),
      );
    },
  },
  {
    title: t("cert.cert_status"),
    key: "status",
    width: 96,
    render(row) {
      const tag = h(
        NTag,
        { size: "small", type: status_type(row.status) },
        () => t(`cert.status_${row.status}`),
      );
      const progress = task_progress.value.get(row.id!);
      if (row.status !== "processing" || !progress) {
        return tag;
      }
      return h(NFlex, { vertical: true, size: 2 }, () => [
        tag,
        h(
          "span",
          { style: "font-size: 12px; color: var(--n-text-color-disabled);" },
          () => phase_label(progress),
        ),
      ]);
    },
  },
  {
    title: t("cert.cert_issued_at"),
    key: "issued_at",
    width: 100,
    render(row) {
      return format_ts(row.issued_at);
    },
  },
  {
    title: t("cert.cert_expires"),
    key: "expires_at",
    width: 100,
    render(row) {
      return format_ts(row.expires_at);
    },
  },
  {
    title: t("common.actions"),
    key: "actions",
    width: 250,
    align: "right",
    fixed: "right",
    render(row) {
      const id = row.id!;
      const is_loading = loading_ids.value.has(id);
      const btns: any[] = [];

      btns.push(
        h(
          NButton,
          {
            size: "small",
            secondary: true,
            onClick: () => open_info(row),
          },
          () => t("cert.action_view"),
        ),
      );

      // Edit: always
      btns.push(
        h(
          NButton,
          {
            size: "small",
            secondary: true,
            onClick: () => open_edit(id),
          },
          () => t("common.edit"),
        ),
      );

      // Issue: pending | invalid | expired | revoked (ACME only)
      if (
        is_acme(row) &&
        (row.status === "pending" ||
          row.status === "invalid" ||
          row.status === "expired" ||
          row.status === "revoked" ||
          row.status === "cancelled")
      ) {
        btns.push(
          h(
            NButton,
            {
              size: "small",
              type: "success",
              secondary: true,
              loading: is_loading,
              onClick: () => do_issue(id),
            },
            () => t("cert.action_issue"),
          ),
        );
      }

      // Renew: valid | expired (ACME only)
      if (
        is_acme(row) &&
        (row.status === "valid" || row.status === "expired")
      ) {
        btns.push(
          h(
            NButton,
            {
              size: "small",
              type: "info",
              secondary: true,
              loading: is_loading,
              onClick: () => do_renew(id),
            },
            () => t("cert.action_renew"),
          ),
        );
      }

      if (is_acme(row) && row.status === "processing") {
        btns.push(
          h(
            NPopconfirm,
            { onPositiveClick: () => do_cancel(id) },
            {
              trigger: () =>
                h(
                  NButton,
                  {
                    size: "small",
                    type: "warning",
                    secondary: true,
                    loading: is_loading,
                  },
                  () => t("cert.action_cancel"),
                ),
              default: () => t("cert.confirm_cancel"),
            },
          ),
        );
      }

      // Revoke: valid (ACME only, with confirmation)
      if (is_acme(row) && row.status === "valid") {
        btns.push(
          h(
            NPopconfirm,
            { onPositiveClick: () => do_revoke(id) },
            {
              trigger: () =>
                h(
                  NButton,
                  {
                    size: "small",
                    type: "warning",
                    secondary: true,
                    loading: is_loading,
                  },
                  () => t("cert.action_revoke"),
                ),
              default: () => t("cert.confirm_revoke"),
            },
          ),
        );
      }

      // Delete: always (with confirmation)
      btns.push(
        h(
          NPopconfirm,
          { onPositiveClick: () => do_delete(id) },
          {
            trigger: () =>
              h(
                NButton,
                { size: "small", type: "error", secondary: true },
                () => t("common.delete"),
              ),
            default: () => t("common.confirm_delete"),
          },
        ),
      );

      return h(NFlex, { size: "small", wrap: false }, () => btns);
    },
  },
]);
</script>

<template>
  <div class="pg-page">
    <div class="pg-head">
      <div>
        <div class="pg-title">{{ t("cert.cert_title") }}</div>
        <div class="pg-lede">{{ t("cert.page_lede") }}</div>
      </div>
      <PageFresh />
      <span class="pg-sp" />
      <div class="pg-actions">
        <n-button size="small" secondary @click="refresh">
          {{ t("common.refresh") }}
        </n-button>
        <n-button size="small" type="primary" @click="open_edit(null)">
          {{ t("common.create") }}
        </n-button>
      </div>
    </div>

    <div class="pg-stats">
      <div class="pg-stat">
        <div class="tp">
          <span
            class="ico"
            style="
              background: color-mix(
                in srgb,
                var(--hig-accent) 12%,
                transparent
              );
              color: var(--hig-accent);
            "
          >
            <svg viewBox="0 0 24 24">
              <path d="M12 3 4 6v6c0 4.4 3.4 7.9 8 9 4.6-1.1 8-4.6 8-9V6z" />
            </svg>
          </span>
          <span class="k">{{ t("cert.stat_total") }}</span>
        </div>
        <div class="v">{{ stats.total }}</div>
        <div class="f">{{ t("cert.stat_total_note", { v: stats.valid }) }}</div>
      </div>

      <div class="pg-stat">
        <div class="tp">
          <span
            class="ico"
            style="
              background: color-mix(in srgb, var(--hig-text3) 12%, transparent);
              color: var(--hig-text2);
            "
          >
            <svg viewBox="0 0 24 24">
              <circle cx="12" cy="12" r="8" />
              <path d="M12 8v4l3 2" />
            </svg>
          </span>
          <span class="k">{{ t("cert.stat_next") }}</span>
        </div>
        <div class="v">
          {{ stats.next ? stats.next.days : "—"
          }}<span v-if="stats.next" class="u">{{ t("cert.unit_day") }}</span>
        </div>
        <div class="f mono">
          {{ stats.next?.domain || t("cert.stat_next_empty") }}
        </div>
      </div>

      <div class="pg-stat">
        <div class="tp">
          <span
            class="ico"
            style="
              background: color-mix(in srgb, var(--hig-ok) 12%, transparent);
              color: var(--hig-ok);
            "
          >
            <svg viewBox="0 0 24 24">
              <path d="M20 6 9 17l-5-5" />
            </svg>
          </span>
          <span class="k">{{ t("cert.stat_valid") }}</span>
        </div>
        <div class="v">{{ stats.valid }}</div>
        <div class="f">
          {{
            t("cert.stat_valid_note", {
              p: stats.total
                ? Math.round((stats.valid / stats.total) * 100)
                : 0,
            })
          }}
        </div>
      </div>

      <div class="pg-stat">
        <div class="tp">
          <span
            class="ico"
            :style="
              stats.need
                ? 'background:color-mix(in srgb, var(--hig-warn) 12%, transparent);color:var(--hig-warn)'
                : 'background:color-mix(in srgb, var(--hig-text3) 12%, transparent);color:var(--hig-text2)'
            "
          >
            <svg viewBox="0 0 24 24">
              <path d="M12 4 2 20h20z" />
              <path d="M12 10v4M12 17h.01" />
            </svg>
          </span>
          <span class="k">{{ t("cert.stat_need") }}</span>
        </div>
        <div class="v">{{ stats.need }}</div>
        <div class="f">
          {{ t("cert.stat_need_note", { p: stats.pending, b: stats.bad }) }}
        </div>
      </div>
    </div>

    <n-card class="pg-card">
      <template #header>
        <span>
          {{ t("cert.section_certs") }}
          <span class="pg-note">{{
            t("cert.count_note", { n: filtered.length })
          }}</span>
        </span>
      </template>
      <template #header-extra>
        <n-input
          v-model:value="query"
          size="small"
          clearable
          class="pg-search"
          :placeholder="t('cert.search_ph')"
        />
      </template>

      <div class="table-scroll">
        <n-spin :show="loading" :description="t('common.loading')">
          <div v-if="load_error" class="list-loading-placeholder">
            <n-empty :description="t('common.load_error')" />
          </div>
          <n-data-table
            v-else-if="!loading || filtered.length > 0"
            :columns="columns"
            :data="filtered"
            :bordered="false"
            :single-line="true"
            size="small"
            :scroll-x="1000"
          />
          <div v-else class="list-loading-placeholder" />
        </n-spin>
      </div>
    </n-card>

    <CertOrderEditModal
      :rule_id="edit_id"
      @refresh="refresh"
      v-model:show="show_edit_modal"
    />
    <CertInfoModal :cert="current_info_cert" v-model:show="show_info_modal" />
  </div>
</template>
