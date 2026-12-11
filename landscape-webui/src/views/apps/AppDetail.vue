<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { useDialog, useMessage } from "naive-ui";
import { useRoute, useRouter } from "vue-router";

import {
  get_kernel,
  get_kernel_upgrade,
  get_logs,
  get_status,
  reconcile_kernel,
  start_app,
  start_kernel_rollback,
  start_kernel_upgrade,
  stop_app,
  upload_kernel,
  type AppKind,
  type AppRuntimeStatus,
  type KernelBackup,
  type KernelChannel,
  type KernelInfo,
  type KernelJob,
} from "@/api/apps";
import { useAppsCatalog } from "@/stores/apps_catalog";
import AppDrawer from "@/components/apps/AppDrawer.vue";
import MihomoInsight from "@/views/apps/MihomoInsight.vue";
import { capabilitiesOf } from "@/apps/capabilities";

const props = defineProps<{ kind: AppKind }>();
/** 页签与观测是否有内容，由能力表决定，不在模板里散落 kind 判断。 */
const caps = computed(() => capabilitiesOf(props.kind));

const { t, locale } = useI18n();
const route = useRoute();
const router = useRouter();
const message = useMessage();
const dialog = useDialog();
const catalog = useAppsCatalog();

const status = ref<AppRuntimeStatus | null>(null);
const busy = ref(false);

const summary = computed(() => catalog.apps.find((a) => a.kind === props.kind));

/** 五态：跑没跑 → 装没装（没装再看有没有残留配置）→ 启用没 */
const installed = computed(
  () => status.value?.installed ?? summary.value?.installed ?? false,
);
const phase = computed(() => {
  if (status.value?.active) return "running";
  if (!installed.value)
    return summary.value?.configured ? "residual" : "absent";
  if (summary.value?.enabled) return "enabled";
  return "stopped";
});
const running = computed(() => phase.value === "running");

const TABS = ["insight", "settings", "rules", "config", "log"] as const;
type TabId = (typeof TABS)[number];
const tabs = computed(() =>
  TABS.map((id) => ({ id, label: t(`apps.sec_${id}`) })),
);
// 信息面只在跑起来之后才有内容，未运行时直接置灰，默认落到设置
const tabOff = (id: TabId) => id === "insight" && !running.value;

const tab = ref<TabId>((route.query.tab as TabId) || "insight");

watch(
  () => route.query.tab,
  (v) => {
    if (typeof v === "string" && (TABS as readonly string[]).includes(v))
      tab.value = v as TabId;
  },
);

function pick(id: TabId) {
  if (tabOff(id)) return;
  tab.value = id;
  router.replace({ query: { ...route.query, tab: id } });
}

// 掉线之后停在信息面会很空，自动退到设置
watch(running, (on) => {
  if (!on && tab.value === "insight") pick("settings");
});

async function refresh() {
  try {
    status.value = await get_status(props.kind);
  } catch {
    status.value = null;
  }
  await catalog.LOAD(true);
}

/** 页面常驻时状态会过期：「更新于」不刷新、内核挂了页面仍显示运行中。 */
let statusTimer: ReturnType<typeof setInterval> | undefined;
async function pollStatus() {
  if (busy.value) return;
  try {
    status.value = await get_status(props.kind);
  } catch {
    // 瞬时失败保留上一次读数，不把「运行中」误判成已停
  }
}

async function toggle() {
  busy.value = true;
  try {
    if (running.value) {
      await stop_app(props.kind);
      message.success(t("apps.stop_ok"));
    } else {
      const r: any = await start_app(props.kind);
      if (r?.login && r.login.ok === false)
        message.warning(String(r.login.detail ?? ""));
      else message.success(t("apps.start_ok"));
      // 停用时置灰的引用只有等这一刻才放回去：启动失败时后端会留下 pending。
      const restored = r?.impact_restore?.restored ?? 0;
      if (restored > 0)
        message.info(t("apps.impact_restored", { n: restored }));
      const waiting = r?.impact_pending ?? 0;
      if (waiting > 0)
        message.warning(t("apps.impact_pending", { n: waiting }));
    }
  } catch (e: any) {
    const msg = e?.response?.data ?? e?.message ?? String(e);
    message.error(typeof msg === "string" ? msg : JSON.stringify(msg));
  } finally {
    busy.value = false;
    await refresh();
  }
}

// ---------------------------------------------------------------- 内核版本

const kernelOpen = ref(false);
const kernelInfo = ref<KernelInfo | null>(null);
const kernelBusy = ref(false);
/** 联网查上游的那一段：界面只挂「检查中」，不复用 loading 骨架。 */
const kernelChecking = ref(false);
const kernelChannel = ref<KernelChannel>("stable");
const kernelJob = ref<KernelJob | null>(null);
let kernelTimer: ReturnType<typeof setInterval> | undefined;
let kernelNotified = 0;

const kernelRunning = computed(() => kernelJob.value?.running ?? false);
const kernelProgress = computed(() =>
  Math.max(0, Math.min(100, kernelJob.value?.progress ?? 0)),
);
const kernelSupported = computed(() => kernelInfo.value?.supported !== false);
const kernelBackups = computed<KernelBackup[]>(
  () => kernelInfo.value?.backups ?? [],
);
/** 装的是预发布版：界面上要给一条「切回稳定版」的正路，不能只靠用户自己想。 */
const kernelIsPreview = computed(() =>
  /(alpha|beta|rc|dev|preview|nightly)/i.test(
    kernelInfo.value?.installed.version ?? "",
  ),
);

const channels = computed(() => [
  { id: "stable" as KernelChannel, rel: kernelInfo.value?.stable },
  { id: "preview" as KernelChannel, rel: kernelInfo.value?.preview },
]);

const stageText = computed(() => {
  const j = kernelJob.value;
  if (!j) return "";
  return t(`apps.kernel.stage_${j.stage || "queued"}`);
});

/** 后端给的版本是整行 banner（`Mihomo Meta v1.19.34 linux amd64…`），界面只留号。
 *  统一去掉前导 `v`：否则 `v1.19.34` 与清单里的 `1.19.34` 判等失败，
 *  同版本重装会被说成「升级到」。
 *  预发布版没有数字版本（只有 `alpha-<短哈希>`），也要认出来——
 *  否则整行 banner 会被当成版本号塞进「已从 … 升级到 …」。 */
function shortVersion(s?: string | null) {
  if (!s) return "";
  const num = s.match(/\bv?(\d+\.\d+\.\d+[-\w.]*)/);
  if (num) return num[1];
  const pre = s.match(/\b(?:alpha|beta|rc)[-.]?[0-9a-f]{6,}/i);
  if (pre) return pre[0].toLowerCase();
  if (/prerelease-alpha/i.test(s)) return "alpha";
  return s;
}

/** 当前装的那份加 `v` 前缀（v1.19.34），预发布版本身就是字符串，不加。 */
function vLabel(s?: string | null) {
  const v = shortVersion(s);
  if (!v) return "";
  return /^\d/.test(v) ? `v${v}` : v;
}

function fmtBytes(n?: number | null) {
  if (n == null || n <= 0) return "—";
  const mb = n / 1048576;
  return mb >= 1 ? `${mb.toFixed(1)} MB` : `${Math.round(n / 1024)} KB`;
}

function fmtBps(n?: number | null) {
  if (!n || n <= 0) return "—";
  return `${(n / 1048576).toFixed(1)} MB/s`;
}

function fmtDate(s?: string) {
  if (!s) return "";
  const d = new Date(s);
  return Number.isNaN(d.getTime()) ? "" : d.toLocaleDateString();
}

/** 后端给的是 epoch 秒。 */
function fmtSecs(n?: number | null) {
  if (!n) return "";
  return new Date(n * 1000).toLocaleDateString();
}

/** 「上次数据 · 3 小时前」里的那段。缓存数据到底多旧决定了它还值不值得信，
 *  只写「上次数据」用户没法判断。用 Intl 走当前语言，别自己拼中文。 */
function fmtAge(n?: number | null) {
  if (!n) return "";
  const diff = Math.max(0, Math.floor(Date.now() / 1000 - n));
  if (diff < 60) return t("apps.kernel.age_now");
  const rtf = new Intl.RelativeTimeFormat(
    locale.value.startsWith("en") ? "en" : "zh-CN",
    {
      numeric: "auto",
    },
  );
  if (diff < 3600) return rtf.format(-Math.floor(diff / 60), "minute");
  if (diff < 86400) return rtf.format(-Math.floor(diff / 3600), "hour");
  return rtf.format(-Math.floor(diff / 86400), "day");
}

/** 作业收尾时间要带时分，不然分不清「刚才失败」还是「上次失败」。 */
function fmtClock(n?: number | null) {
  if (!n) return "";
  const d = new Date(n * 1000);
  const p = (x: number) => String(x).padStart(2, "0");
  return `${p(d.getMonth() + 1)}-${p(d.getDate())} ${p(d.getHours())}:${p(d.getMinutes())}`;
}

/** 上游失败原文里是整条镜像 URL + curl 退出码，直接铺在弹窗里会折成一团。
 *  网络类失败收成一句人话，原文留给 title，别丢证据。 */
function errText(msg: string) {
  if (/curl|请求 https?:|timed out|Could not connect|连接/i.test(msg)) {
    return t("apps.kernel.refresh_error_net");
  }
  return msg.length > 80 ? `${msg.slice(0, 80)}…` : msg;
}

const egressBeforeText = computed(() => {
  const v = kernelJob.value?.egress_before;
  return v == null
    ? "—"
    : v
      ? t("apps.kernel.egress_ok")
      : t("apps.kernel.egress_fail");
});
const egressAfterText = computed(() => {
  const v = kernelJob.value?.egress_after;
  return v == null
    ? "—"
    : v
      ? t("apps.kernel.egress_ok")
      : t("apps.kernel.egress_fail");
});

function stopKernelPoll() {
  if (kernelTimer) {
    clearInterval(kernelTimer);
    kernelTimer = undefined;
  }
}

function startKernelPoll() {
  stopKernelPoll();
  kernelTimer = setInterval(async () => {
    try {
      const job = await get_kernel_upgrade(props.kind);
      kernelJob.value = job;
      if (
        !job.running &&
        job.finished_at &&
        job.finished_at !== kernelNotified
      ) {
        kernelNotified = job.finished_at;
        stopKernelPoll();
        if (job.ok) {
          message.success(
            t("apps.kernel.toast_ok", { v: shortVersion(job.to) || "—" }),
          );
          await refresh();
          // 装完必须重查：装的是哪一版会改变「有更新」的判定，缓存的旧值不能沿用
          void loadKernel(true);
        } else {
          message.error(t("apps.kernel.toast_fail"));
        }
      }
    } catch {
      // 轮询失败不打扰用户，下一次再来
    }
  }, 800);
}

/** 首屏只用盘上的缓存（毫秒级，不联网）；缓存缺或过期才补一次联网刷新。
 *  以前一进弹窗就同步等上游，4.5 秒里界面写着「未安装 / 查询失败」——
 *  一个自己会变错的结论。宁可能先看旧值 + 「检查中」，不要先给一句假话。 */
async function loadKernel(refreshUpstream = false) {
  if (refreshUpstream) kernelChecking.value = true;
  else kernelBusy.value = true;
  try {
    const info = await get_kernel(props.kind, refreshUpstream);
    kernelInfo.value = info;
    if (!info.preview || info.preview.error) {
      if (kernelChannel.value === "preview") kernelChannel.value = "stable";
    }
  } catch (e: any) {
    // 已经有数据时刷新失败不弹错：旧值还在，报错只会盖住它
    if (!kernelInfo.value)
      message.error(String(e?.response?.data ?? e?.message ?? e));
  } finally {
    kernelBusy.value = false;
    kernelChecking.value = false;
  }
}

/** 通道数据需要补一次联网：盘上没缓存，或缓存已过期。 */
function kernelNeedsRefresh(info: KernelInfo | null) {
  if (!info) return false;
  if (info.checking) return true;
  return [info.stable, info.preview].some(
    (r) => r && !r.error && (r.pending || r.stale),
  );
}

async function openKernel() {
  kernelOpen.value = true;
  await loadKernel(false);
  // 不 await：弹窗先用缓存/骨架画出来，「检查中」自己会结束
  if (kernelNeedsRefresh(kernelInfo.value)) void loadKernel(true);
  try {
    kernelJob.value = await get_kernel_upgrade(props.kind);
    if (kernelJob.value.running) startKernelPoll();
  } catch {
    kernelJob.value = null;
  }
}

async function doUpgrade(force = false) {
  kernelBusy.value = true;
  try {
    kernelJob.value = await start_kernel_upgrade(
      props.kind,
      kernelChannel.value,
      force,
    );
    kernelNotified = 0;
    startKernelPoll();
  } catch (e: any) {
    const msg = e?.response?.data ?? e?.message ?? String(e);
    message.error(typeof msg === "string" ? msg : JSON.stringify(msg));
  } finally {
    kernelBusy.value = false;
  }
}

async function doReconcile() {
  kernelBusy.value = true;
  try {
    kernelJob.value = await reconcile_kernel(props.kind);
    kernelNotified = 0;
    if (kernelJob.value.running) startKernelPoll();
    if (kernelJob.value.ok === true)
      message.success(t("apps.kernel.reconcile_ok"));
    else message.warning(t("apps.kernel.reconcile_fail"));
    await loadKernel(true);
  } catch (e: any) {
    const msg = e?.response?.data ?? e?.message ?? String(e);
    message.error(typeof msg === "string" ? msg : JSON.stringify(msg));
  } finally {
    kernelBusy.value = false;
  }
}

/** 回滚：后端会先把当前这份再备份一份，所以来回都能走。 */
function doRollback(b: KernelBackup) {
  dialog.warning({
    title: t("apps.kernel.rollback_confirm_title"),
    content: t("apps.kernel.rollback_confirm", {
      v: vLabel(b.version) || b.file,
    }),
    positiveText: t("apps.kernel.rollback_btn"),
    negativeText: t("common.cancel"),
    onPositiveClick: async () => {
      kernelBusy.value = true;
      try {
        kernelJob.value = await start_kernel_rollback(props.kind);
        kernelNotified = 0;
        startKernelPoll();
      } catch (e: any) {
        const msg = e?.response?.data ?? e?.message ?? String(e);
        message.error(typeof msg === "string" ? msg : JSON.stringify(msg));
      } finally {
        kernelBusy.value = false;
      }
    },
  });
}

/** 预发布版装上去后想回稳定版，走这条路，而不是让用户自己猜「重装」是不是回到稳定。 */
function doSwitchStable() {
  dialog.warning({
    title: t("apps.kernel.switch_stable"),
    content: t("apps.kernel.switch_stable_confirm"),
    positiveText: t("apps.kernel.start"),
    negativeText: t("common.cancel"),
    onPositiveClick: () => {
      kernelChannel.value = "stable";
      return doUpgrade(true);
    },
  });
}

/** 本地算 sha256：让后端能逐字节核对，传坏了当场报错而不是装上去。 */
async function sha256OfFile(f: File): Promise<string> {
  const buf = await f.arrayBuffer();
  const digest = await crypto.subtle.digest("SHA-256", buf);
  return Array.from(new Uint8Array(digest))
    .map((b) => b.toString(16).padStart(2, "0"))
    .join("");
}

/** 离线安装：外网全挂时把内核包传上来，走同一套校验 + 备份 + 出口闸门。 */
async function doUpload({ file, onFinish, onError }: any) {
  const raw: File | undefined = file?.file;
  if (!raw) {
    onError?.();
    return;
  }
  kernelBusy.value = true;
  try {
    const sha = await sha256OfFile(raw);
    kernelJob.value = await upload_kernel(props.kind, raw, { sha256: sha });
    kernelNotified = 0;
    startKernelPoll();
    onFinish?.();
  } catch (e: any) {
    onError?.();
    const msg = e?.response?.data ?? e?.message ?? String(e);
    message.error(typeof msg === "string" ? msg : JSON.stringify(msg));
  } finally {
    kernelBusy.value = false;
  }
}

watch(kernelOpen, (on) => {
  if (!on) stopKernelPoll();
});

// ---------------------------------------------------------------- 日志
const logText = ref("");
const follow = ref(true);
let logTimer: ReturnType<typeof setInterval> | undefined;

async function loadLogs() {
  if (!follow.value) return;
  try {
    logText.value = await get_logs(props.kind, 200);
  } catch {
    // 日志拿不到不该打扰用户，面板里留空即可
  }
}

watch(
  () => tab.value === "log",
  (on) => {
    if (on) {
      loadLogs();
      logTimer = setInterval(loadLogs, 3000);
    } else if (logTimer) {
      clearInterval(logTimer);
      logTimer = undefined;
    }
  },
  // 深链 `?tab=log` 时 tab 在初始化阶段就已经是 log，非 immediate 的 watch 永远不会触发
  { immediate: true },
);

onBeforeUnmount(() => {
  if (logTimer) clearInterval(logTimer);
  if (statusTimer) clearInterval(statusTimer);
});

refresh();
statusTimer = setInterval(pollStatus, 5000);
</script>

<template>
  <div class="app-page">
    <header class="app-head">
      <div class="app-head__id">
        <h2>{{ t(`routes.app-${kind === "sing-box" ? "singbox" : kind}`) }}</h2>
        <span class="app-head__chip" :class="`is-${phase}`">{{
          t(`apps.state_${phase}`)
        }}</span>
        <span
          v-if="status?.version"
          class="app-head__meta"
          :title="status.version"
        >
          {{
            (status.version.match(/\bv?\d+\.\d+\.\d+\b/) ?? [status.version])[0]
          }}
        </span>
        <span v-if="status?.listen" class="app-head__meta">{{
          t("apps.drawer.listening", { addr: status.listen })
        }}</span>
      </div>
      <div class="app-head__act">
        <n-button
          v-if="kind !== 'tailscale'"
          size="small"
          quaternary
          class="app-act"
          @click="openKernel"
        >
          {{ t("apps.kernel.entry") }}
        </n-button>
        <n-button
          size="small"
          class="app-act"
          :type="running ? 'default' : 'primary'"
          :disabled="phase === 'absent' || phase === 'residual'"
          :loading="busy"
          @click="toggle"
        >
          {{ running ? t("apps.stop") : t("apps.start") }}
        </n-button>
      </div>
    </header>

    <!-- 分区：M3 一级页签，下面挂的全部是这个应用自己的事 -->
    <nav class="tabs" role="tablist" :aria-label="t('apps.sec_settings')">
      <button
        v-for="item in tabs"
        :key="item.id"
        role="tab"
        class="tabs__item"
        :class="{ 'is-on': tab === item.id }"
        :aria-selected="tab === item.id"
        :disabled="tabOff(item.id)"
        :tabindex="tab === item.id ? 0 : -1"
        @click="pick(item.id)"
      >
        {{ item.label }}
      </button>
    </nav>

    <div class="panels">
      <section v-if="tab === 'insight'" class="panel" role="tabpanel">
        <MihomoInsight v-if="caps.insight && running" :kind="kind" />
        <p v-else-if="!caps.insight" class="panel-empty">
          {{ t("apps.sec_insight_na") }}
        </p>
        <p v-else class="panel-empty">{{ t("apps.sec_insight_off") }}</p>
      </section>

      <section v-else-if="tab === 'settings'" class="panel" role="tabpanel">
        <AppDrawer
          inline
          only="settings"
          :show="true"
          :kind="kind"
          @saved="refresh"
        />
      </section>

      <section v-else-if="tab === 'rules'" class="panel" role="tabpanel">
        <AppDrawer
          inline
          only="rules"
          :show="true"
          :kind="kind"
          @saved="refresh"
        />
      </section>

      <section v-else-if="tab === 'config'" class="panel" role="tabpanel">
        <AppDrawer
          inline
          only="config"
          :show="true"
          :kind="kind"
          @saved="refresh"
        />
      </section>

      <section v-else class="panel" role="tabpanel">
        <div class="log-tools">
          <n-checkbox v-model:checked="follow">{{
            t("apps.log_follow")
          }}</n-checkbox>
          <n-button size="tiny" quaternary @click="logText = ''">{{
            t("apps.log_clear")
          }}</n-button>
        </div>
        <pre v-if="logText.trim()" class="log-box">{{ logText }}</pre>
        <p v-else class="panel-empty">{{ t("apps.log_empty") }}</p>
      </section>
    </div>

    <!-- 内核版本：查上游 → 选通道 → 下载校验 → 换内核 -->
    <n-modal
      v-model:show="kernelOpen"
      preset="card"
      class="kh-modal"
      :title="t('apps.kernel.title')"
      :bordered="false"
      :style="{ width: '560px', maxWidth: '94vw' }"
    >
      <p v-if="kernelInfo && !kernelSupported" class="kh-empty">
        {{ kernelInfo.reason }}
      </p>

      <template v-else>
        <p v-if="kernelChecking" class="kh-checking">
          <i class="kh-spin" />{{ t("apps.kernel.checking") }}
        </p>
        <div class="kh-rows">
          <div class="kh-row">
            <span class="kh-k">{{ t("apps.kernel.current") }}</span>
            <span class="kh-v">
              <!-- 还没拿到首次数据：挂骨架，别先写「未安装」——那是个还没成立的结论 -->
              <i v-if="!kernelInfo" class="kh-skel" />
              <template v-else-if="vLabel(kernelInfo.installed.version)">
                {{ vLabel(kernelInfo.installed.version) }}
              </template>
              <span v-else class="kh-dim">{{ t("apps.kernel.none") }}</span>
            </span>
          </div>
          <div v-for="c in channels" :key="c.id" class="kh-row">
            <span class="kh-k">{{ t(`apps.kernel.ch_${c.id}`) }}</span>
            <span class="kh-v">
              <i
                v-if="!kernelInfo || !c.rel || c.rel.pending"
                class="kh-skel"
              />
              <template v-else-if="!c.rel.error">
                <span>{{ c.rel.version || "—" }}</span>
                <em v-if="c.rel.newer" class="kh-badge">{{
                  t("apps.kernel.newer")
                }}</em>
                <span class="kh-dim">
                  {{ fmtDate(c.rel.published_at) }}
                  <template v-if="c.rel.size">
                    · {{ fmtBytes(c.rel.size) }}</template
                  >
                </span>
                <span v-if="c.rel.stale" class="kh-dim">
                  {{ t("apps.kernel.stale_hint") }}
                  <template v-if="fmtAge(c.rel.fetched_at)">
                    · {{ fmtAge(c.rel.fetched_at) }}</template
                  >
                </span>
                <!-- 刷新失败但旧值还在：说出原因，别让「重新检查」看起来毫无反应 -->
                <span
                  v-if="c.rel.refresh_error"
                  class="kh-dim kh-warn"
                  :title="c.rel.refresh_error"
                >
                  {{
                    t("apps.kernel.refresh_error", {
                      msg: errText(c.rel.refresh_error),
                    })
                  }}
                </span>
              </template>
              <span v-else class="kh-dim">{{
                t("apps.kernel.query_failed")
              }}</span>
            </span>
          </div>
        </div>

        <div class="kh-pick">
          <n-radio-group
            v-model:value="kernelChannel"
            size="small"
            :disabled="kernelRunning"
          >
            <n-radio value="stable">{{ t("apps.kernel.ch_stable") }}</n-radio>
            <n-radio
              value="preview"
              :disabled="
                !kernelInfo?.preview ||
                !!kernelInfo.preview.error ||
                !!kernelInfo.preview.pending
              "
            >
              {{ t("apps.kernel.ch_preview") }}
            </n-radio>
          </n-radio-group>
          <span class="kh-dim">{{ t("apps.kernel.hint") }}</span>
          <!-- 预览版查不到时把原因说出来：只灰掉一个单选框，用户会以为是「不支持」 -->
          <span v-if="kernelInfo?.preview?.error" class="kh-dim">
            {{
              t("apps.kernel.preview_error", { msg: kernelInfo.preview.error })
            }}
          </span>
        </div>

        <div
          v-if="kernelJob && (kernelJob.running || kernelJob.finished_at)"
          class="kh-job"
        >
          <n-progress
            type="line"
            :percentage="kernelProgress"
            :height="6"
            :show-indicator="false"
            :status="kernelJob.ok === false ? 'error' : 'default'"
          />
          <div class="kh-job__line">
            <span>{{ stageText }}</span>
            <span v-if="kernelRunning && kernelJob.mirror" class="kh-dim">{{
              kernelJob.mirror
            }}</span>
            <span v-if="kernelRunning && kernelJob.bytes" class="kh-dim">
              {{ fmtBytes(kernelJob.bytes) }}
            </span>
            <span v-if="!kernelRunning && kernelJob.finished_at" class="kh-dim">
              {{ fmtClock(kernelJob.finished_at) }}
            </span>
          </div>

          <p v-if="!kernelJob.running && kernelJob.ok === true" class="kh-ok">
            <!-- 回滚 / 重装 / 上传都不是「升级」，文案不能跟着走升级那套，不然就是说谎 -->
            <template v-if="kernelJob.skipped">
              {{
                t("apps.kernel.same_bytes", {
                  v: shortVersion(kernelJob.to) || "—",
                })
              }}
            </template>
            <template v-else-if="!kernelJob.from">
              {{
                t("apps.kernel.done_install", {
                  v: shortVersion(kernelJob.to) || "—",
                })
              }}
            </template>
            <template v-else-if="kernelJob.job_kind === 'rollback'">
              {{
                t("apps.kernel.done_rollback", {
                  v: shortVersion(kernelJob.to) || "—",
                  ms: kernelJob.downtime_ms ?? 0,
                })
              }}
            </template>
            <template v-else-if="kernelJob.job_kind === 'upload'">
              {{
                t("apps.kernel.done_upload", {
                  v: shortVersion(kernelJob.to) || "—",
                  ms: kernelJob.downtime_ms ?? 0,
                })
              }}
            </template>
            <template
              v-else-if="
                shortVersion(kernelJob.from) === shortVersion(kernelJob.to)
              "
            >
              {{
                t("apps.kernel.done_reinstall", {
                  v: shortVersion(kernelJob.to) || "—",
                  ms: kernelJob.downtime_ms ?? 0,
                })
              }}
            </template>
            <template v-else>
              {{
                t("apps.kernel.done", {
                  from: shortVersion(kernelJob.from) || "—",
                  to: shortVersion(kernelJob.to) || "—",
                  ms: kernelJob.downtime_ms ?? 0,
                })
              }}
            </template>
          </p>
          <!-- 起来了 ≠ 能用：把出口闸门的实测结果摊开，不用用户自己去试能不能上网。
               没测过就别摆两条横杠：skipped 没换内核、服务本来没跑也没有基线。 -->
          <p
            v-if="
              !kernelJob.running &&
              kernelJob.ok === true &&
              !kernelJob.skipped &&
              (kernelJob.egress_before != null ||
                kernelJob.egress_after != null)
            "
            class="kh-dim"
          >
            {{
              t("apps.kernel.egress", {
                before: egressBeforeText,
                after: egressAfterText,
              })
            }}
          </p>
          <pre v-if="kernelJob.error" class="kh-err">{{ kernelJob.error }}</pre>
          <p v-if="kernelJob.stage === 'reconciling'" class="kh-dim">
            {{ t("apps.kernel.reconcile_hint") }}
          </p>

          <details
            v-if="kernelJob.mirrors && kernelJob.mirrors.length"
            class="kh-mirrors"
          >
            <summary>
              {{
                t("apps.kernel.mirrors", {
                  ok: kernelJob.mirrors.filter((m) => m.ok).length,
                  n: kernelJob.mirrors.length,
                })
              }}
            </summary>
            <ul>
              <li v-for="m in kernelJob.mirrors" :key="m.name">
                <span class="kh-m" :class="{ 'is-bad': !m.ok }">{{
                  m.name
                }}</span>
                <span class="kh-dim">
                  {{ m.ok ? fmtBps(m.bps) : t("apps.kernel.mirror_down") }}
                </span>
              </li>
            </ul>
          </details>
        </div>

        <!-- 退路：旧内核备份 + 外网全挂时的本地上传 -->
        <div class="kh-sec">
          <div class="kh-sec__head">
            <span class="kh-k">{{ t("apps.kernel.backups") }}</span>
            <n-upload
              :show-file-list="false"
              :custom-request="doUpload"
              :disabled="kernelRunning"
              accept=".gz,.tgz,application/gzip"
            >
              <n-button size="tiny" quaternary :disabled="kernelRunning">
                {{ t("apps.kernel.upload") }}
              </n-button>
            </n-upload>
          </div>
          <p class="kh-dim">{{ t("apps.kernel.upload_hint") }}</p>
          <div v-if="kernelBackups.length" class="kh-mirrors kh-bk">
            <ul>
              <li v-for="b in kernelBackups" :key="b.file">
                <span class="kh-m">{{ vLabel(b.version) || b.file }}</span>
                <span class="kh-dim"
                  >{{ fmtBytes(b.size) }} · {{ fmtSecs(b.time) }}</span
                >
                <n-button
                  size="tiny"
                  tertiary
                  :disabled="kernelRunning"
                  @click="doRollback(b)"
                >
                  {{ t("apps.kernel.rollback_btn") }}
                </n-button>
              </li>
            </ul>
          </div>
          <p v-else class="kh-dim">{{ t("apps.kernel.rollback_none") }}</p>
        </div>

        <div class="kh-acts">
          <n-button
            v-if="kernelJob?.stage === 'reconciling'"
            size="small"
            type="primary"
            :loading="kernelBusy"
            @click="doReconcile"
          >
            {{ t("apps.kernel.reconcile_btn") }}
          </n-button>
          <n-button
            size="small"
            quaternary
            :loading="kernelBusy || kernelChecking"
            :disabled="kernelRunning"
            @click="loadKernel(true)"
          >
            {{ t("apps.kernel.recheck") }}
          </n-button>
          <n-button
            v-if="kernelIsPreview"
            size="small"
            :disabled="kernelRunning"
            @click="doSwitchStable"
          >
            {{ t("apps.kernel.switch_stable") }}
          </n-button>
          <n-button
            size="small"
            :disabled="kernelRunning || !kernelInfo?.installed.version"
            @click="doUpgrade(true)"
          >
            {{ t("apps.kernel.reinstall") }}
          </n-button>
          <n-button
            size="small"
            type="primary"
            :loading="kernelBusy || kernelRunning"
            :disabled="!kernelSupported"
            @click="doUpgrade(false)"
          >
            {{
              kernelRunning ? t("apps.kernel.working") : t("apps.kernel.start")
            }}
          </n-button>
        </div>
      </template>
    </n-modal>
  </div>
</template>

<style scoped>
.app-page {
  flex: 1;
  display: flex;
  flex-direction: column;
  gap: 16px;
  /* 合同 spacing.page = 20（定稿 .page padding: var(--pad)） */
  padding: 20px;
  min-width: 0;
  min-height: 0;
  overflow-y: auto;
}
.app-head {
  flex: 0 0 auto;
  display: flex;
  align-items: flex-end;
  justify-content: space-between;
  gap: 16px;
  flex-wrap: wrap;
}
.app-head__id {
  display: flex;
  align-items: baseline;
  gap: 10px;
  flex-wrap: wrap;
}
.app-head__id h2 {
  margin: 0;
  font-size: var(--hig-ts-17);
  line-height: 22px;
  font-weight: 600;
}
.app-head__chip {
  display: inline-flex;
  align-items: center;
  height: 22px;
  padding: 0 9px;
  border-radius: 999px;
  font-size: 11px;
  font-weight: 500;
  line-height: 14px;
  background: var(--hig-subtle);
  color: var(--hig-text2);
}
.app-head__chip.is-running {
  background: color-mix(in srgb, var(--hig-ok) 14%, var(--hig-card));
  color: color-mix(in srgb, var(--hig-ok) 78%, #000);
}
.app-head__chip.is-enabled {
  background: color-mix(in srgb, var(--hig-warn) 14%, var(--hig-card));
  color: var(--hig-warn);
}
/* 只剩一份配置：与列表页同一个记号，加一圈细边 */
.app-head__chip.is-residual {
  box-shadow: inset 0 0 0 1px var(--hig-border);
}
.app-head__meta {
  color: var(--m3-on-surface-variant);
  font-size: 12px;
}
.app-act {
  border-radius: 5px;
}

/* ---- 内核版本弹窗 ---- */
.kh-rows {
  display: grid;
  gap: 8px;
  margin-bottom: 14px;
}
.kh-row {
  display: flex;
  align-items: baseline;
  gap: 12px;
  font-size: 13px;
}
.kh-k {
  flex: 0 0 72px;
  color: var(--m3-on-surface-variant);
}
.kh-v {
  display: flex;
  align-items: baseline;
  gap: 8px;
  flex-wrap: wrap;
  font-variant-numeric: tabular-nums;
}
.kh-dim {
  color: var(--m3-on-surface-variant);
  font-size: 12px;
}
/* 检查中：只表达「还在查」，不占位、不改其它行的高度 */
.kh-checking {
  display: flex;
  align-items: center;
  gap: 6px;
  margin: -4px 0 10px;
  font-size: 12px;
  color: var(--m3-on-surface-variant);
}
.kh-spin {
  width: 10px;
  height: 10px;
  border-radius: 50%;
  border: 1.5px solid currentColor;
  border-top-color: transparent;
  animation: kh-spin 0.8s linear infinite;
}
@keyframes kh-spin {
  to {
    transform: rotate(360deg);
  }
}
/* 骨架：首屏还没有数据时用它占位，避免先画一句会变错的结论 */
.kh-skel {
  display: inline-block;
  width: 84px;
  height: 12px;
  border-radius: 4px;
  background: color-mix(in srgb, var(--m3-on-surface-variant) 18%, transparent);
  animation: kh-pulse 1.2s ease-in-out infinite;
}
.kh-warn {
  color: var(--m3-error, #b3261e);
}
@keyframes kh-pulse {
  50% {
    opacity: 0.45;
  }
}
.kh-badge {
  padding: 1px 8px;
  border-radius: 999px;
  font-size: 11px;
  font-style: normal;
  background: color-mix(
    in srgb,
    var(--m3-primary) 14%,
    var(--m3-surface-lowest)
  );
  color: var(--m3-primary);
}
.kh-pick {
  display: flex;
  align-items: center;
  gap: 14px;
  flex-wrap: wrap;
  padding: 10px 0 12px;
  border-top: 1px solid var(--m3-outline-variant);
}
.kh-job {
  display: grid;
  gap: 8px;
  padding: 12px;
  border-radius: var(--m3-radius-control);
  background: var(--m3-surface-high);
}
.kh-job__line {
  display: flex;
  justify-content: space-between;
  gap: 12px;
  font-size: 12px;
}
.kh-ok {
  margin: 0;
  font-size: 12px;
  color: color-mix(in srgb, var(--m3-success, #2f9e44) 80%, #000);
}
.kh-err {
  margin: 0;
  max-height: 168px;
  overflow: auto;
  padding: 8px 10px;
  border-radius: 8px;
  background: color-mix(in srgb, #b3261e 8%, var(--m3-surface-lowest));
  color: #b3261e;
  font-size: 12px;
  line-height: 1.5;
  white-space: pre-wrap;
  word-break: break-word;
}
.kh-mirrors {
  font-size: 12px;
}
.kh-mirrors summary {
  cursor: pointer;
  color: var(--m3-on-surface-variant);
}
.kh-mirrors ul {
  margin: 8px 0 0;
  padding: 0;
  list-style: none;
  display: grid;
  gap: 4px;
}
.kh-mirrors li {
  display: flex;
  justify-content: space-between;
  gap: 12px;
}
.kh-m.is-bad {
  text-decoration: line-through;
  color: var(--m3-on-surface-variant);
}
/* 备份行：版本 / 体积时间 / 回滚 三段靠左成列，按钮顶到最右。
   沿用 .kh-mirrors li 的 space-between 会把中间那段推到 154px 开外，看着像缺列。 */
.kh-bk li {
  justify-content: flex-start;
  gap: 10px;
}
.kh-bk li > :last-child {
  margin-left: auto;
}
.kh-acts {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
  padding-top: 16px;
}
.kh-sec {
  margin-top: 16px;
  padding-top: 12px;
  border-top: 1px solid var(--m3-outline-variant);
  display: grid;
  gap: 6px;
}
.kh-sec__head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
}
/* naive 的 upload 触发器默认撑满可用宽度（实测 428px），space-between 照样把按钮留在左边，
   右侧空一大片，「上传内核包」还会黏在「旧内核备份」后面。 */
.kh-sec__head :deep(.n-upload),
.kh-sec__head :deep(.n-upload-trigger) {
  flex: 0 0 auto;
  width: auto;
}
.kh-empty {
  margin: 0;
  padding: 24px 0;
  text-align: center;
  color: var(--m3-on-surface-variant);
  font-size: 13px;
}
/* M3 primary tabs：下划线指示条，不用胶囊——胶囊留给抽屉里的分段控件 */
/* HIG 分段控件：24 高、外框 6 圆角、选中块 5 圆角 */
.tabs {
  display: inline-flex;
  gap: 2px;
  flex: 0 0 auto;
  padding: 2px;
  height: 28px;
  width: fit-content;
  max-width: 100%;
  border-radius: 6px;
  background: var(--hig-subtle);
  box-shadow: inset 0 0 0 0.5px var(--hig-separator);
  overflow-x: auto;
  scrollbar-width: none;
}
.tabs::-webkit-scrollbar {
  display: none;
}
.tabs__item {
  position: relative;
  flex: 0 0 auto;
  height: 24px;
  padding: 0 10px;
  border: 0;
  border-radius: 5px !important;
  background: transparent;
  color: var(--hig-text2);
  font-size: 13px;
  font-weight: 500;
  cursor: pointer;
  border-radius: 3px 3px 0 0;
}
.tabs__item:hover:not(:disabled) {
  background: var(--hig-hover);
  color: var(--hig-text);
}
.tabs__item.is-on {
  background: var(--hig-card);
  color: var(--hig-text);
  font-weight: 600;
  box-shadow:
    0 0 0 0.5px var(--hig-separator),
    0 1px 1px rgba(0, 0, 0, 0.04);
}
.tabs__item.is-on::after {
  content: none;
  position: absolute;
  left: 0;
  right: 0;
  bottom: -1px;
  height: 0;
  border-radius: 0;
  background: transparent;
}
.tabs__item:disabled {
  opacity: 0.38;
  cursor: not-allowed;
}
.panels {
  flex: 1 0 auto;
  min-width: 0;
}
.panel {
  min-width: 0;
}
.panel-empty {
  margin: 0;
  padding: 40px 0;
  text-align: center;
  color: var(--m3-on-surface-variant);
}
.log-tools {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  margin-bottom: 10px;
}
.log-box {
  margin: 0;
  padding: 12px 14px;
  max-height: 60vh;
  overflow: auto;
  border-radius: 12px;
  background: var(--m3-surface-container);
  font-size: 12px;
  line-height: 1.6;
  white-space: pre-wrap;
  word-break: break-all;
}
@media (max-width: 700px) {
  .app-page {
    padding: 16px;
  }
  .tabs {
    margin-inline: -16px;
    padding-inline: 16px;
  }
}
</style>
