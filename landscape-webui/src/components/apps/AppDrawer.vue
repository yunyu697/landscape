<script setup lang="ts">
import { computed, reactive, ref, watch } from "vue";
import { NDrawer, NDrawerContent } from "naive-ui";
import {
  create_import,
  enable_app,
  get_catalog,
  get_config,
  get_import_origin,
  get_logs,
  get_profile,
  get_status,
  preview_profile,
  run_probes,
  save_profile,
  stop_app,
  type AppCatalog,
  type AppKind,
  type AppProbeResult,
  type AppRuntimeStatus,
  type CompileResult,
  type EnableStep,
  type TailscalePlanResult,
} from "@/api/apps";

const props = defineProps<{
  show: boolean;
  kind: AppKind;
  /** 嵌进应用页的分区时置 true：不渲染抽屉外壳，只出内容 */
  inline?: boolean;
  /** inline 时只显示这一段，其余 section 收起来 */
  only?: "settings" | "rules" | "config";
}>();
const emit = defineEmits<{ (e: "update:show", v: boolean): void; (e: "saved"): void }>();

const visible = computed({
  get: () => props.show,
  set: (v: boolean) => emit("update:show", v),
});

const catalog = ref<AppCatalog | null>(null);
const profile = reactive<any>({});
const loading = ref(false);
const busy = ref(false);
const tab = ref("basic");
const result = ref<CompileResult | null>(null);
const plan = ref<TailscalePlanResult | null>(null);

// 运行态：装没装、跑没跑、探得通不通
const status = ref<AppRuntimeStatus | null>(null);
const probes = ref<AppProbeResult[]>([]);
const steps = ref<EnableStep[]>([]);
const logsText = ref("");
const showLogs = ref(false);
const enabling = ref(false);
const probing = ref(false);

const isProxy = computed(() => props.kind !== "tailscale");

// 状态本身信息量大：版本串里只有版本号有用，其余塞进 title
const stateText = computed(() =>
  status.value?.active ? "运行中" : status.value?.installed ? "已安装·未运行" : "未安装",
);
const stateTone = computed(() =>
  status.value?.active ? "is-live" : status.value?.installed ? "is-idle" : "is-off",
);
const versionShort = computed(() => {
  const raw = status.value?.version ?? "";
  const hit = raw.match(/\bv?\d+\.\d+\.\d+\b/);
  return hit ? hit[0] : raw;
});

const targets = [
  { label: "自动选择", value: "auto" },
  { label: "代理", value: "proxy" },
  { label: "流媒体", value: "media" },
  { label: "AI 服务", value: "ai" },
  { label: "直连", value: "direct" },
  { label: "拦截", value: "reject" },
];

function targetLabel(v?: string | null) {
  return targets.find((t) => t.value === v)?.label ?? "自动选择";
}

const kindOptions = [
  { label: "域名后缀", value: "domain_suffix" },
  { label: "完整域名", value: "domain" },
  { label: "关键字", value: "domain_keyword" },
  { label: "IP 网段", value: "ip_cidr" },
  { label: "站点库", value: "geosite" },
  { label: "IP 库", value: "geoip" },
];

// 高级里的四件事各自独立成段，用同一排小标签切换。
// 顺序按「先选规则，再管配置」：规则集 → 修复 → 规则包 → 配置。
// 导入不是平级分区，它只是「配置」里的一种来源，跟保存、切换并列。
type SubId = "rules" | "fixes" | "packs" | "config";
const subs: { id: SubId; label: string }[] = [
  { id: "rules", label: "规则集" },
  { id: "fixes", label: "修复" },
  { id: "packs", label: "规则包" },
  { id: "config", label: "配置" },
];
const sub = ref<SubId>("rules");

// 应用页的分区比抽屉页签更细：一个分区可能要几段抽屉内容拼起来。
// 抽屉里仍按页签走，inline 时按 only 决定谁露面。
function showPane(id: "basic" | "scene" | "advanced"): boolean {
  if (!props.inline) return tab.value === id;
  if (props.only === "settings") return id === "basic" || id === "scene";
  if (props.only === "rules" || props.only === "config") return id === "advanced";
  return true;
}
function showSub(id: SubId): boolean {
  if (!props.inline) return sub.value === id;
  if (props.only === "rules") return id !== "config";
  if (props.only === "config") return id === "config";
  return true;
}

// 影响面只在抬头写一次，不再用一排 chip 占掉一整块
const impactSummary = computed(() => {
  if (!isProxy.value) return "登录后自动回读状态";
  const rs = (profile.rule_sets ?? []).length;
  const fx = (profile.fixes ?? []).length;
  return `${rs} 个规则集 · ${fx} 项修复 · ${ruleCount.value ? `${ruleCount.value} 条规则` : "条数待预览"}`;
});

/// 分段控件：左右键可切，不用鼠标也能走完
function stepSeg<T extends { id: string }>(list: T[], cur: string, delta: number): string {
  const i = list.findIndex((x) => x.id === cur);
  const next = (i + delta + list.length) % list.length;
  return list[next].id;
}
function onSegKey(e: KeyboardEvent) {
  if (e.key !== "ArrowRight" && e.key !== "ArrowLeft") return;
  e.preventDefault();
  const order = ["basic", ...(catalog.value?.spec.scenes.length ? ["scene"] : []), "advanced"];
  const next = stepSeg(order.map((id) => ({ id })), tab.value, e.key === "ArrowRight" ? 1 : -1);
  tab.value = next;
  (document.getElementById(`seg-${next}`) as HTMLElement | null)?.focus();
}
function onSubKey(e: KeyboardEvent) {
  if (e.key !== "ArrowRight" && e.key !== "ArrowLeft") return;
  e.preventDefault();
  const next = stepSeg(subs, sub.value, e.key === "ArrowRight" ? 1 : -1) as SubId;
  sub.value = next;
  (document.getElementById(`sub-${next}`) as HTMLElement | null)?.focus();
}

// 配置文件库：一个应用存多份，只有「当前」那份参与编译
const fileInput = ref<HTMLInputElement | null>(null);
const dragging = ref(false);
const pasteOpen = ref(false);
const pasteText = ref("");
const editingId = ref("");

function importList(): any[] {
  if (!Array.isArray(profile.imports)) profile.imports = [];
  return profile.imports;
}
function importLineCount(raw?: string) {
  return String(raw ?? "").trim() ? String(raw).split("\n").length : 0;
}
function importSize(raw?: string) {
  const n = new Blob([String(raw ?? "")]).size;
  if (!n) return "0 KB";
  return n >= 1024 * 1024 ? `${(n / 1024 / 1024).toFixed(1)} MB` : `${Math.max(1, Math.round(n / 1024))} KB`;
}
function importDate(ts?: number) {
  if (!ts) return "早前导入";
  const d = new Date(ts * 1000);
  const p = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())} ${p(d.getHours())}:${p(d.getMinutes())}`;
}
const activeImport = computed(() => importList().find((c) => c.id === profile.active_import) ?? null);

// 入库时先跑一次覆写（原件留档在服务端），库里存的直接是覆写件，
// 以后切换、保存都不再重算，也不会因为覆写规则变化而内容漂移。
async function addImport(name: string, raw: string, source: string, normalize = true) {
  const text = String(raw ?? "");
  if (!text.trim()) return;
  try {
    const r = await create_import(props.kind, {
      name: name || undefined,
      content: text,
      source,
      normalize,
    });
    const list = importList();
    list.push({
      id: r.id,
      source_name: r.source_name,
      raw: r.effective,
      imported_at: r.imported_at,
      source: r.source || source,
      schema: r.schema,
      overwrite_count: r.overrides?.length ?? 0,
      warnings: r.warnings ?? [],
    });
    if (!profile.active_import || !list.some((c) => c.id === profile.active_import)) {
      profile.active_import = list[list.length - 1].id;
    }
    if (r.overrides?.length) {
      window.$message?.success(`已导入并覆写 ${r.overrides.length} 项（原件已留档）`);
    } else {
      window.$message?.success("已导入（原件已留档）");
    }
  } catch (e: any) {
    window.$message?.error(e?.response?.data ?? e?.message ?? "导入失败");
  }
}
function setActiveImport(id: string) {
  profile.active_import = id;
}
/// 配置库的任何一次改动都要立刻落盘，不能只改界面
async function persistLibrary(okMsg: string, failMsg: string) {
  try {
    await save_profile(props.kind, buildPayload());
    window.$message?.success(okMsg);
    emit("saved");
  } catch (e: any) {
    const detail = typeof e?.response?.data === "string" ? e.response.data : e?.message;
    window.$message?.error(detail ?? failMsg);
    load();
  }
}

async function removeImport(id: string) {
  const list = importList();
  const hit = list.find((c) => c.id === id);
  const idx = list.findIndex((c) => c.id === id);
  if (idx < 0) return;
  if (profile.active_import === id) {
    window.$message?.warning("正在用的配置不能直接删，先切到别的再删");
    return;
  }
  list.splice(idx, 1);
  await persistLibrary(`已删除「${hit?.source_name || "配置"}」，原件一并删除`, "删除失败");
}

async function commitRename() {
  const id = editingId.value;
  if (!id) return;
  editingId.value = "";
  const hit = importList().find((c) => c.id === id);
  if (!hit) return;
  const name = String(hit.source_name ?? "").trim() || "未命名配置";
  hit.source_name = name;
  await persistLibrary(`已重命名为「${name}」`, "重命名失败");
}
function addPasted() {
  const text = pasteText.value.trim();
  if (!text) return;
  addImport("粘贴的配置", text, "paste");
  pasteText.value = "";
  pasteOpen.value = false;
}

// —— 原件：只读留档，看内容 / 下载 ——
const originOpen = ref(false);
const originName = ref("");
const originText = ref("");
const originLoading = ref(false);

async function openOrigin(c: any) {
  originName.value = c.source_name || "未命名配置";
  originText.value = "";
  originOpen.value = true;
  originLoading.value = true;
  try {
    const r = await get_import_origin(props.kind, c.id);
    originText.value = r?.exists ? r.content : "（这份还没有留下原件：它是更早版本导入的，或者是运行态导出的）";
  } catch (e: any) {
    originText.value = `取原件失败：${e?.message ?? ""}`;
  } finally {
    originLoading.value = false;
  }
}
function downloadOrigin() {
  if (!originText.value.trim()) return;
  const blob = new Blob([originText.value], { type: "text/plain;charset=utf-8" });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = `${originName.value.replace(/[\\/:*?"<>|]/g, "_")}.origin.yaml`;
  a.click();
  URL.revokeObjectURL(url);
}

// —— 配置：保存当前运行配置 / 切换 / 下载 ——
const saveOpen = ref(false);
const saveName = ref("");
const switching = ref("");

function defaultSaveName() {
  const d = new Date();
  const p = (n: number) => String(n).padStart(2, "0");
  return `运行配置 ${p(d.getMonth() + 1)}-${p(d.getDate())} ${p(d.getHours())}:${p(d.getMinutes())}`;
}
function openSave() {
  saveName.value = defaultSaveName();
  saveOpen.value = true;
}

/// 把磁盘上真正在跑的那份配置读回来，存进库里（不是拿界面表单重新拼一遍）
async function saveRunning() {
  const name = saveName.value.trim() || defaultSaveName();
  busy.value = true;
  try {
    const r = await get_config(props.kind);
    if (!r?.content?.trim()) {
      window.$message?.warning("还没有生成过配置文件，先保存并生效一次");
      return;
    }
    // 运行态配置本身就是成品，不再走一遍覆写
    await addImport(name, r.content, "runtime", false);
    saveOpen.value = false;
  } catch (e: any) {
    window.$message?.error(e?.response?.data ?? e?.message ?? "读取运行配置失败");
  } finally {
    busy.value = false;
  }
}

/// 切换 = 把它设成运行配置：写盘并重载，和「保存并生效」同一条链路
async function switchTo(c: any) {
  if (c.id === profile.active_import) return;
  switching.value = c.id;
  profile.active_import = c.id;
  try {
    await runEnable(c.source_name || "未命名配置");
  } finally {
    switching.value = "";
  }
}

function downloadImport(c: any) {
  const raw = String(c.raw ?? "");
  if (!raw.trim()) return;
  const ext = props.kind === "sing-box" ? "json" : "yaml";
  const safe = String(c.source_name || "config").replace(/[\\/:*?"<>|]/g, "_");
  const blob = new Blob([raw], { type: "text/plain;charset=utf-8" });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = `${safe}.${ext}`;
  a.click();
  URL.revokeObjectURL(url);
}

// 规则包：每个包的粘贴面板与未识别策略聚合
const packUi = reactive<Record<number, { paste: boolean; text: string; unknown: Record<string, number> }>>(
  {},
);

function packState(i: number) {
  if (!packUi[i]) packUi[i] = { paste: false, text: "", unknown: {} };
  return packUi[i];
}

// 策略别名表：用户粘进来的第三列千奇百怪，这里把能认的认下来
const TARGET_ALIAS: Record<string, string> = {
  DIRECT: "direct",
  直连: "direct",
  "🎯 全球直连": "direct",
  REJECT: "reject",
  "REJECT-DROP": "reject",
  拦截: "reject",
  "🛑 广告拦截": "reject",
  广告拦截: "reject",
  PROXY: "proxy",
  代理: "proxy",
  节点选择: "proxy",
  "🚀 节点选择": "proxy",
  "🚀 代理": "proxy",
  "LAND-PROXY": "proxy",
  SELECT: "proxy",
  AUTO: "auto",
  自动选择: "auto",
  "♻️ 自动选择": "auto",
  "LAND-MEDIA": "media",
  流媒体: "media",
  "📺 流媒体": "media",
  "LAND-AI": "ai",
  AI: "ai",
  "AI 服务": "ai",
  "🤖 AI服务": "ai",
};

const KIND_MAP: Record<string, string> = {
  DOMAIN: "domain",
  "DOMAIN-SUFFIX": "domain_suffix",
  "DOMAIN-KEYWORD": "domain_keyword",
  "IP-CIDR": "ip_cidr",
  GEOSITE: "geosite",
  GEOIP: "geoip",
};

function mapTarget(raw: string): string | null {
  const t = raw.trim();
  return TARGET_ALIAS[t] ?? TARGET_ALIAS[t.toUpperCase()] ?? null;
}

/// 解析多行规则：能认的直接成条目，认不出的策略名聚合成组，交给用户点一次
function parseRuleText(text: string) {
  const rules: any[] = [];
  const unknown: Record<string, number> = {};
  let unsupported = 0;
  for (const line of text.split("\n")) {
    const s = line.trim();
    if (!s || s.startsWith("#") || s.startsWith("//")) continue;
    const parts = s.split(",").map((x) => x.trim());
    const kind = KIND_MAP[parts[0]?.toUpperCase() ?? ""];
    if (!kind || parts.length < 2 || !parts[1]) {
      unsupported += 1;
      continue;
    }
    const rawTarget = parts[2] ?? "";
    const target = rawTarget ? mapTarget(rawTarget) : null;
    if (rawTarget && !target) unknown[rawTarget] = (unknown[rawTarget] ?? 0) + 1;
    rules.push({
      kind,
      value: parts[1],
      target,
      pending: target ? undefined : rawTarget || undefined,
      no_resolve: parts.slice(3).includes("no-resolve"),
    });
  }
  return { rules, unknown, unsupported };
}

function resetProxyProfile() {
  Object.assign(profile, {
    subscription: { kind: "provider", url: "", interval_hours: 12 },
    scene: "smart",
    rule_sets: [],
    fixes: [],
    custom_rule_sets: [],
    imports: [],
    active_import: "",
    imported: null,
  });
}

async function load() {
  loading.value = true;
  result.value = null;
  plan.value = null;
  try {
    const [cat, prof] = await Promise.all([
      get_catalog(props.kind),
      get_profile(props.kind),
    ]);
    catalog.value = cat;
    get_status(props.kind)
      .then((st) => (status.value = st))
      .catch(() => (status.value = null));
    const p = prof.profile ?? {};
    if (props.kind === "tailscale") {
      Object.assign(profile, {
        auth_key: "",
        accept_routes: false,
        advertise_subnets: [],
        exit_node: "",
        accept_dns: false,
        ssh: false,
        ...p,
      });
      if (Array.isArray(profile.advertise_subnets)) {
        profile.subnet_text = profile.advertise_subnets.join("\n");
      }
    } else {
      resetProxyProfile();
      Object.assign(profile, p);
      if (p.subscription?.kind === "provider") {
        profile.sub_mode = "provider";
      } else if (p.subscription?.kind === "nodes") {
        profile.sub_mode = "nodes";
        profile.node_text = (p.subscription.links ?? []).join("\n");
      } else {
        profile.sub_mode = "provider";
      }
      // 配置文件库：老版本只有单份 imported，读进来时补成一条，用户看到的还是同一份
      const legacy = p.imported?.raw?.trim()
        ? [{ id: "cfg-legacy", source_name: p.imported.source_name || "原来的配置", raw: p.imported.raw, imported_at: 0, source: "legacy" }]
        : [];
      profile.imports = (Array.isArray(p.imports) ? p.imports : []).map((c: any, i: number) => ({
        id: c.id || `cfg-${i + 1}`,
        source_name: c.source_name || `配置 ${i + 1}`,
        raw: String(c.raw ?? ""),
        imported_at: Number(c.imported_at ?? 0),
        source: c.source || "",
        // 这两项丢了会把覆写件当原件再覆写一次
        schema: Number(c.schema ?? 0),
        overwrite_count: Number(c.overwrite_count ?? 0),
      }));
      if (!profile.imports.length && legacy.length) profile.imports = legacy;
      profile.active_import =
        p.active_import && profile.imports.some((c: any) => c.id === p.active_import)
          ? p.active_import
          : profile.imports[0]?.id ?? "";
    }
  } catch (e: any) {
    window.$message?.error(e?.response?.data ?? e?.message ?? "加载应用信息失败");
  } finally {
    loading.value = false;
  }
}

watch(
  () => [props.show, props.kind] as const,
  ([v]) => {
    // 嵌在应用页里时不靠 show 驱动：挂载就得把配置读出来
    if (!v && !props.inline) return;
    tab.value = props.only === "rules" || props.only === "config" ? "advanced" : "basic";
    sub.value = props.only === "config" ? "config" : "rules";
    probes.value = [];
    steps.value = [];
    logsText.value = "";
    showLogs.value = false;
    load();
  },
  { immediate: true },
);

function syncSubscription() {
  if (!isProxy.value) return;
  if (profile.sub_mode === "nodes") {
    profile.subscription = {
      kind: "nodes",
      links: String(profile.node_text ?? "")
        .split("\n")
        .map((s) => s.trim())
        .filter(Boolean),
    };
  } else {
    profile.subscription = {
      kind: "provider",
      url: String(profile.subscription?.url ?? "").trim(),
      interval_hours: 12,
    };
  }
}

function buildPayload() {
  if (isProxy.value) {
    syncSubscription();
    // 配置文件库：只把有内容的条目写回，当前项必须指向库内存在的一条
    profile.imports = importList()
      .filter((c) => String(c.raw ?? "").trim())
      .map((c) => ({
        id: c.id,
        source_name: String(c.source_name ?? "").trim() || "未命名配置",
        raw: c.raw,
        imported_at: Number(c.imported_at ?? 0),
        source: c.source ?? "",
        // schema / 覆写条数必须原样带回去，否则服务端会把覆写件当成原件再覆写一次
        schema: Number(c.schema ?? 0),
        overwrite_count: Number(c.overwrite_count ?? 0),
      }));
    profile.active_import =
      profile.imports.find((c: any) => c.id === profile.active_import)?.id ??
      profile.imports[0]?.id ??
      null;
    profile.imported = null;
    // 规则包落盘：包级出口是持久字段；规则出口留空表示跟随本包
    profile.custom_rule_sets = (profile.custom_rule_sets ?? []).map((p: any) => ({
      name: String(p.name ?? "").trim() || "未命名规则包",
      enabled: p.enabled !== false,
      target: p.target ?? null,
      rules: (p.rules ?? [])
        .filter((r: any) => String(r.value ?? "").trim())
        .map((r: any) => ({
          kind: r.kind,
          value: String(r.value).trim(),
          target: r.target ?? null,
          no_resolve: !!r.no_resolve,
        })),
    }));
    return {
      subscription: profile.subscription,
      scene: profile.scene,
      rule_sets: profile.rule_sets,
      fixes: profile.fixes,
      custom_rule_sets: profile.custom_rule_sets,
      imports: profile.imports,
      active_import: profile.active_import,
    };
  }
  return {
    auth_key: profile.auth_key || null,
    accept_routes: profile.accept_routes,
    advertise_subnets: String(profile.subnet_text ?? "")
      .split("\n")
      .map((s) => s.trim())
      .filter(Boolean),
    exit_node: profile.exit_node || null,
    accept_dns: profile.accept_dns,
    ssh: profile.ssh,
  };
}

async function runPreview() {
  busy.value = true;
  try {
    const r = await preview_profile(props.kind, buildPayload());
    if (props.kind === "tailscale") {
      plan.value = r as TailscalePlanResult;
    } else {
      result.value = r as CompileResult;
    }
  } catch (e: any) {
    window.$message?.error(e?.response?.data ?? e?.message ?? "预览失败");
  } finally {
    busy.value = false;
  }
}

async function runSave() {
  busy.value = true;
  try {
    const r = await save_profile(props.kind, buildPayload());
    if (props.kind === "tailscale") {
      plan.value = r as TailscalePlanResult;
    } else {
      result.value = r as CompileResult;
    }
    window.$message?.success("已保存并生成配置");
    emit("saved");
  } catch (e: any) {
    // 后端的拒绝理由（比如"新配置没通过内核校验，已保留上一份可运行的"）在 response.data 里，
    // 只取 e.message 会退化成 "Request failed with status code 400"。
    const detail = typeof e?.response?.data === "string" ? e.response.data : e?.message;
    window.$message?.error(detail ?? "保存失败");
  } finally {
    busy.value = false;
  }
}

function applyCompile(r: any) {
  if (props.kind === "tailscale") plan.value = r as TailscalePlanResult;
  else result.value = r as CompileResult;
}

async function refreshStatus() {
  try {
    status.value = await get_status(props.kind);
  } catch {
    status.value = null;
  }
}

/// 启用：保存 → 安装 → 登记单元。**不启动**，启动是应用页自己顶部的事。
async function runEnable(switchLabel?: string) {
  enabling.value = true;
  steps.value = [];
  probes.value = [];
  showLogs.value = false;
  try {
    const r = await enable_app(props.kind, buildPayload());
    steps.value = r.steps ?? [];
    status.value = r.status ?? status.value;
    if (r.compile) applyCompile(r.compile);
    const bad = steps.value.filter((x) => !x.ok);
    if (bad.length) window.$message?.warning(`「${bad[0].name}」没通过，看下面的清单`);
    else
      window.$message?.success(
        switchLabel ? `已切换到「${switchLabel}」，还没启动` : "已启用，去它的页面点启动",
      );
    emit("saved");
  } catch (e: any) {
    const detail = typeof e?.response?.data === "string" ? e.response.data : e?.message;
    window.$message?.error(detail ?? "启用失败");
    refreshStatus();
  } finally {
    enabling.value = false;
  }
}

async function runProbe() {
  probing.value = true;
  try {
    probes.value = await run_probes(props.kind);
  } catch (e: any) {
    window.$message?.error(e?.response?.data ?? e?.message ?? "探测失败");
  } finally {
    probing.value = false;
  }
}

async function doStop() {
  try {
    await stop_app(props.kind);
    window.$message?.success("已停止");
    await refreshStatus();
  } catch (e: any) {
    window.$message?.error(e?.response?.data ?? e?.message ?? "停止失败");
  }
}

async function doLogs() {
  showLogs.value = !showLogs.value;
  if (!showLogs.value) return;
  try {
    logsText.value = (await get_logs(props.kind, 120)) || "（还没有日志）";
  } catch {
    logsText.value = "取日志失败";
  }
}

function toggleRuleSet(id: string, on: boolean) {
  const list: any[] = profile.rule_sets ?? [];
  if (on) {
    if (!list.some((x) => x.id === id)) list.push({ id, target: null });
  } else {
    profile.rule_sets = list.filter((x) => x.id !== id);
    return;
  }
  profile.rule_sets = list;
}

function ruleSetChecked(id: string) {
  return (profile.rule_sets ?? []).some((x: any) => x.id === id);
}

function ruleSetTarget(id: string) {
  return (profile.rule_sets ?? []).find((x: any) => x.id === id)?.target ?? null;
}

/// 预设推荐的出口，来自后端 catalog 的 default_target
function ruleSetPreset(id: string): string {
  const rs = (catalog.value?.rule_sets ?? []).find((x: any) => x.id === id);
  return rs?.default_target ?? "auto";
}

/// 下拉里显示生效值：用户没改过就显示预设，改过就显示改过的
function ruleSetEffective(id: string) {
  return ruleSetTarget(id) ?? ruleSetPreset(id);
}

function setRuleSetTarget(id: string, v: string | null) {
  const item = (profile.rule_sets ?? []).find((x: any) => x.id === id);
  if (!item) return;
  // 选回预设值就存 null，界面上继续带「推荐」标记
  item.target = !v || v === ruleSetPreset(id) ? null : v;
}

function resetRuleSetTarget(id: string) {
  const item = (profile.rule_sets ?? []).find((x: any) => x.id === id);
  if (item) item.target = null;
}

function toggleFix(id: string, on: boolean) {
  const list = new Set<string>(profile.fixes ?? []);
  if (on) list.add(id);
  else list.delete(id);
  profile.fixes = Array.from(list);
}

function fixChecked(id: string) {
  return (profile.fixes ?? []).includes(id);
}

// —— 规则包 ——
function packs(): any[] {
  if (!Array.isArray(profile.custom_rule_sets)) profile.custom_rule_sets = [];
  return profile.custom_rule_sets;
}

function addPack() {
  packs().push({ name: `规则包 ${packs().length + 1}`, enabled: true, rules: [] });
}

function removePack(index: number) {
  packs().splice(index, 1);
  delete packUi[index];
}

function addRuleToPack(index: number) {
  packs()[index].rules.push({
    kind: "domain_suffix",
    value: "",
    target: null,
    no_resolve: false,
  });
}

function removeRule(index: number, ri: number) {
  packs()[index].rules.splice(ri, 1);
}

/// 包级出口是持久字段，直接读 pack.target
function packTarget(pack: any): string | null {
  return pack?.target ?? null;
}

/// 改包级出口只写包，不动已经单独设过的规则
function setPackTarget(index: number, v: string | null) {
  packs()[index].target = v ?? null;
}

/// 被单独设过出口的规则条数，用来提示它们不吃包级出口
function overriddenCount(index: number) {
  return (packs()[index]?.rules ?? []).filter((r: any) => !!r.target).length;
}

function applyPaste(index: number) {
  const st = packState(index);
  const pack = packs()[index];
  const parsed = parseRuleText(st.text);
  if (!parsed.rules.length && !parsed.unsupported) {
    window.$message?.warning("没解析出规则，检查一下格式");
    return;
  }
  pack.rules.push(...parsed.rules);
  // 多次粘贴时把未识别项累加，别把上一次的丢了
  st.unknown = { ...st.unknown, ...parsed.unknown };
  st.text = "";
  st.paste = false;
  const names = Object.keys(parsed.unknown);
  if (parsed.unsupported) {
    window.$message?.warning(`有 ${parsed.unsupported} 行不是支持的规则类型，已跳过`);
  } else if (names.length) {
    window.$message?.warning(`有 ${names.length} 个策略名不认识，需要你点一次`);
  } else {
    window.$message?.success(`已加入 ${parsed.rules.length} 条规则`);
  }
}

/// 用户为某个未识别策略名选好出口，整组规则一次改完
function resolveUnknown(index: number, name: string, v: string) {
  const st = packState(index);
  for (const r of packs()[index].rules) {
    if (!r.target && r.pending === name) {
      r.target = v;
      r.pending = undefined;
    }
  }
  delete st.unknown[name];
}

function pendingCount() {
  return packs().reduce((n: number, p: any) => n + (p.rules ?? []).filter((r: any) => !r.target).length, 0);
}

// —— 配置文件库 ——
function pickFile() {
  fileInput.value?.click();
}

async function readFile(file: File) {
  const text = await file.text();
  if (!text.trim()) {
    window.$message?.warning(`${file.name} 是空文件`);
    return;
  }
  addImport(file.name, text, "upload");
}

async function onFilePick(e: Event) {
  const input = e.target as HTMLInputElement;
  const files = Array.from(input.files ?? []);
  for (const f of files) await readFile(f);
  input.value = "";
}

async function onDrop(e: DragEvent) {
  dragging.value = false;
  const files = Array.from(e.dataTransfer?.files ?? []);
  for (const f of files) await readFile(f);
}

const ruleCount = computed(() => {
  if (!isProxy.value) return 0;
  return result.value?.total_rules ?? 0;
});
</script>

<template>
  <!-- inline：只出内容，外壳交给应用页的分区；否则就是一整个抽屉 -->
  <component
    :is="inline ? 'div' : NDrawer"
    :class="{ 'app-inline': inline }"
    v-bind="
      inline
        ? {}
        : { show: visible, width: 'min(720px, 100vw)', placement: 'right' }
    "
    @update:show="(v: boolean) => emit('update:show', v)"
  >
    <component
      :is="inline ? 'div' : NDrawerContent"
      class="app-drawer-content"
      :native-scrollbar="false"
      :closable="!inline"
    >
      <template v-if="!inline" #header>
        <n-flex align="center" :size="10">
          <strong>{{ catalog?.spec.name ?? kind }}</strong>
          <span class="app-help">{{ result?.ready || plan?.ready ? "已配置" : "未配置" }}</span>
        </n-flex>
      </template>

      <n-spin :show="loading">
        <div class="app-drawer" v-if="catalog">
          <!-- 运行态与页签属于抽屉自己的壳；应用页有独立的状态条和分区 -->
          <div v-if="!inline" class="runtime-card" :class="stateTone">
            <div class="runtime-main">
              <div class="runtime-state">
                <strong>{{ stateText }}</strong>
                <span class="runtime-meta">
                  <span v-if="versionShort" :title="status?.version">{{ versionShort }}</span>
                  <span v-if="status?.listen">监听 {{ status.listen }}</span>
                </span>
              </div>
              <n-flex :size="6">
                <n-button size="small" :loading="probing" @click="runProbe">探测</n-button>
                <n-button size="small" @click="doLogs">日志</n-button>
                <n-button size="small" :disabled="!status?.active" @click="doStop">停止</n-button>
              </n-flex>
            </div>

            <div v-if="steps.length" class="status-grid">
              <div v-for="(s, i) in steps" :key="i" class="status-item" :class="s.ok ? 'ok' : 'bad'">
                <strong>{{ s.name }}</strong>
                <span>{{ s.detail }}</span>
              </div>
            </div>

            <div v-if="probes.length" class="status-grid">
              <div v-for="p in probes" :key="p.key" class="status-item" :class="p.ok ? 'ok' : 'bad'">
                <strong>{{ p.label }}</strong>
                <span>{{ p.detail }}</span>
              </div>
            </div>

            <pre v-if="showLogs" class="log-box">{{ logsText }}</pre>
          </div>

          <!-- 分段控件：容器一层填充，选中段自身成胶囊；与全站按钮同一套形状 -->
          <nav v-if="!inline" class="seg" role="tablist" aria-label="配置分区" @keydown="onSegKey">
            <button
              id="seg-basic"
              role="tab"
              class="seg__item"
              :aria-selected="tab === 'basic'"
              :tabindex="tab === 'basic' ? 0 : -1"
              @click="tab = 'basic'"
            >
              基础
            </button>
            <button
              v-if="catalog.spec.scenes.length"
              id="seg-scene"
              role="tab"
              class="seg__item"
              :aria-selected="tab === 'scene'"
              :tabindex="tab === 'scene' ? 0 : -1"
              @click="tab = 'scene'"
            >
              场景
            </button>
            <button
              id="seg-advanced"
              role="tab"
              class="seg__item"
              :aria-selected="tab === 'advanced'"
              :tabindex="tab === 'advanced' ? 0 : -1"
              @click="tab = 'advanced'"
            >
              高级
            </button>
          </nav>

          <section v-show="showPane('basic')" class="pane" role="tabpanel" aria-labelledby="seg-basic">
            <header class="pane-head">
              <h2>{{ isProxy ? "接入方式" : "接入" }}</h2>
              <span class="pane-meta">{{ isProxy ? "只需要一项" : "留空则首次启用时给登录链接" }}</span>
            </header>
            <p class="pane-desc">{{ catalog.spec.summary }}</p>

              <template v-if="isProxy">
                <div class="seg seg--inline app-mode" role="group" aria-label="接入来源">
                  <button
                    class="seg__item"
                    :aria-pressed="profile.sub_mode !== 'nodes'"
                    @click="profile.sub_mode = 'provider'"
                  >
                    订阅链接
                  </button>
                  <button
                    class="seg__item"
                    :aria-pressed="profile.sub_mode === 'nodes'"
                    @click="profile.sub_mode = 'nodes'"
                  >
                    节点链接
                  </button>
                </div>
                <n-input
                  v-if="profile.sub_mode !== 'nodes'"
                  v-model:value="profile.subscription.url"
                  placeholder="https://…/subscribe?token=…"
                  clearable
                />
                <n-input
                  v-else
                  v-model:value="profile.node_text"
                  type="textarea"
                  :autosize="{ minRows: 4, maxRows: 10 }"
                  placeholder="一行一个：ss://… / trojan://… / vless://… / hysteria2://…"
                />
                <p class="app-help">
                  只需要这一项。DNS、路由、TUN、防火墙都由 Landscape 负责，不需要在这里配置。
                </p>
              </template>

              <template v-else>
                <n-flex vertical :size="12">
                  <div>
                    <div class="app-label">授权 Key</div>
                    <n-input
                      v-model:value="profile.auth_key"
                      type="password"
                      show-password-on="click"
                      placeholder="tskey-auth-…（留空则首次启用时给登录链接）"
                      clearable
                    />
                  </div>
                  <n-flex align="center" justify="space-between" class="app-row">
                    <div>
                      <div class="app-label">接受对端子网路由</div>
                      <div class="app-help">
                        开启后对端网段会进入本机路由表，可能与现有局域网冲突。
                      </div>
                    </div>
                    <n-switch v-model:value="profile.accept_routes" />
                  </n-flex>
                </n-flex>
              </template>
          </section>

          <section
            v-if="catalog.spec.scenes.length"
            v-show="showPane('scene')"
            class="pane"
            role="tabpanel"
            aria-labelledby="seg-scene"
          >
            <header class="pane-head">
              <h2>分流场景</h2>
              <span class="pane-meta">选一个即可</span>
            </header>
            <p class="pane-desc">场景决定默认的分流倾向，选一个就行，不需要自己写规则。</p>
              <n-grid cols="1 560:2" :x-gap="12" :y-gap="12">
                <n-grid-item v-for="s in catalog.spec.scenes" :key="s.id">
                  <div
                    class="scene-card"
                    :class="{ active: profile.scene === s.id }"
                    @click="profile.scene = s.id"
                  >
                    <strong>{{ s.name }}</strong>
                    <span>{{ s.desc }}</span>
                  </div>
                </n-grid-item>
              </n-grid>
          </section>

          <section
            v-show="showPane('advanced')"
            class="pane"
            role="tabpanel"
            aria-labelledby="seg-advanced"
          >
              <div v-if="isProxy" class="stack">
                <p class="pane-desc">仅保存只入库；保存并生效会写盘并重载，运行中的会重启一次。</p>
                <nav
                  v-if="!inline"
                  class="seg seg--sub"
                  role="tablist"
                  aria-label="高级分区"
                  @keydown="onSubKey"
                >
                  <button
                    v-for="s in subs"
                    :id="`sub-${s.id}`"
                    :key="s.id"
                    role="tab"
                    class="seg__item"
                    :aria-selected="sub === s.id"
                    :tabindex="sub === s.id ? 0 : -1"
                    @click="sub = s.id"
                  >
                    {{ s.label }}
                  </button>
                </nav>

                <section v-show="showSub('rules')" class="pane-block" role="tabpanel">
                  <div class="block-line">
                    <p class="pane-desc">勾选需要的规则集；每一组都能单独选出口，不选就用推荐值。</p>
                    <span class="block-meta">
                      {{ (profile.rule_sets ?? []).length }} / {{ catalog.rule_sets.length }} 已启用
                    </span>
                  </div>
                  <div class="section-body">
                    <div class="option-grid">
                      <div
                        v-for="rs in catalog.rule_sets"
                        :key="rs.id"
                        class="option-card"
                        :class="{ 'is-on': ruleSetChecked(rs.id) }"
                        @click="toggleRuleSet(rs.id, !ruleSetChecked(rs.id))"
                      >
                        <div class="option-head">
                          <strong>{{ rs.name }}</strong>
                          <span v-if="ruleSetChecked(rs.id)" class="option-check">✓</span>
                        </div>
                        <span class="option-note">{{ rs.note }}</span>
                        <div v-if="ruleSetChecked(rs.id)" class="option-foot" @click.stop>
                          <n-tag v-if="ruleSetTarget(rs.id) === null" size="tiny" round>推荐</n-tag>
                          <n-select
                            size="small"
                            class="option-select"
                            :value="ruleSetEffective(rs.id)"
                            :options="targets"
                            @update:value="(v: string) => setRuleSetTarget(rs.id, v)"
                          />
                        </div>
                      </div>
                    </div>
                  </div>
                </section>

                <section v-show="showSub('fixes')" class="pane-block" role="tabpanel">
                  <div class="block-line">
                    <p class="pane-desc">症状对得上就勾上，不用管规则怎么写。</p>
                    <span class="block-meta">{{ (profile.fixes ?? []).length }} 项已启用</span>
                  </div>
                  <div class="section-body">
                    <div class="option-grid">
                      <div
                        v-for="f in catalog.fixes"
                        :key="f.id"
                        class="option-card"
                        :class="{ 'is-on': fixChecked(f.id) }"
                        @click="toggleFix(f.id, !fixChecked(f.id))"
                      >
                        <div class="option-head">
                          <strong>{{ f.name }}</strong>
                          <span v-if="fixChecked(f.id)" class="option-check">✓</span>
                        </div>
                        <span class="option-note">{{ f.symptom }}</span>
                      </div>
                    </div>
                  </div>
                </section>

                <section v-show="showSub('packs')" class="pane-block" role="tabpanel">
                  <div class="block-line">
                    <p class="pane-desc">
                      把一组规则存成一张卡片，比如几条 Mediafire 规则存成「Mediafire」，以后勾一下就用。
                    </p>
                    <span class="block-meta">{{ (profile.custom_rule_sets ?? []).length }} 个</span>
                  </div>
                  <div class="section-body">

                    <div
                      v-for="(pack, pi) in profile.custom_rule_sets ?? []"
                      :key="pi"
                      class="pack-card"
                    >
                      <div class="pack-head">
                        <n-input
                          v-model:value="pack.name"
                          size="small"
                          placeholder="规则包名称"
                          class="pack-name"
                        />
                        <n-switch v-model:value="pack.enabled" size="small" />
                        <n-button size="tiny" quaternary @click="removePack(pi)">删除</n-button>
                      </div>

                      <div class="pack-target">
                        <span class="row-hint">本包默认出口</span>
                        <n-select
                          size="small"
                          class="row-select"
                          :value="packTarget(pack)"
                          :options="targets"
                          clearable
                          placeholder="自动选择"
                          @update:value="(v: string | null) => setPackTarget(pi, v)"
                        />
                        <span class="row-hint">
                          没单独设出口的规则都用它<template v-if="overriddenCount(pi)">（{{ overriddenCount(pi) }} 条已单独指定，不受影响）</template>
                        </span>
                      </div>

                      <div
                        v-for="(count, name) in packState(pi).unknown"
                        :key="name"
                        class="unknown-row"
                      >
                        <div class="unknown-text">
                          <span>未识别策略</span>
                          <code>{{ name }}</code>
                          <span>· {{ count }} 条</span>
                        </div>
                        <n-select
                          size="small"
                          class="row-select"
                          :options="targets"
                          placeholder="选一个出口"
                          @update:value="(v: string) => resolveUnknown(pi, String(name), v)"
                        />
                      </div>

                      <div v-for="(r, ri) in pack.rules" :key="ri" class="rule-row">
                        <n-select
                          size="small"
                          class="rule-kind"
                          v-model:value="r.kind"
                          :options="kindOptions"
                        />
                        <n-input v-model:value="r.value" size="small" placeholder="example.com" />
                        <n-select
                          size="small"
                          class="rule-target"
                          v-model:value="r.target"
                          :options="targets"
                          clearable
                          placeholder="跟随本包"
                        />
                        <n-button size="tiny" quaternary @click="removeRule(pi, ri)">删</n-button>
                      </div>

                      <div class="pack-actions">
                        <n-button size="small" dashed @click="addRuleToPack(pi)">+ 一条规则</n-button>
                        <n-button
                          size="small"
                          dashed
                          @click="packState(pi).paste = !packState(pi).paste"
                        >
                          粘贴多条
                        </n-button>
                      </div>

                      <div v-if="packState(pi).paste" class="pack-paste">
                        <n-input
                          v-model:value="packState(pi).text"
                          type="textarea"
                          :autosize="{ minRows: 5, maxRows: 12 }"
                          placeholder="一行一条，例如 DOMAIN-SUFFIX,mediafire.com,DIRECT"
                        />
                        <n-flex justify="end" :size="8">
                          <n-button size="small" text @click="packState(pi).paste = false">
                            取消
                          </n-button>
                          <n-button size="small" type="primary" @click="applyPaste(pi)">
                            解析并加入
                          </n-button>
                        </n-flex>
                      </div>
                    </div>

                    <n-button size="small" dashed block @click="addPack">+ 新建规则包</n-button>
                    <p v-if="pendingCount()" class="row-warn">
                      还有 {{ pendingCount() }} 条规则没定出口：有包级出口就跟随包，否则按「代理」处理。
                    </p>
                  </div>
                </section>

                <section v-show="showSub('config')" class="pane-block pane-block--config" role="tabpanel">
                  <div class="block-line">
                    <p class="pane-desc">
                      这里管的是「哪个配置文件在跑」：保存当前运行配置，或者在已保存的几份之间切换。
                    </p>
                    <span class="block-meta">
                      {{ importList().length }} 份<template v-if="activeImport"> · 当前 {{ activeImport.source_name }}</template>
                    </span>
                  </div>

                  <div class="cfg-save">
                    <template v-if="saveOpen">
                      <n-input
                        v-model:value="saveName"
                        size="small"
                        class="cfg-save-name"
                        placeholder="给这份配置起个名字"
                        @keyup.enter="saveRunning"
                      />
                      <n-button size="small" text @click="saveOpen = false">取消</n-button>
                      <n-button size="small" type="primary" :loading="busy" @click="saveRunning">保存</n-button>
                    </template>
                    <template v-else>
                      <n-button size="small" secondary :loading="busy" @click="openSave">
                        保存当前运行配置
                      </n-button>
                      <span class="app-help">读回磁盘上正在生效的那份，存进下面的列表。</span>
                    </template>
                  </div>

                  <div v-if="importList().length" class="cfg-list">
                    <div
                      v-for="c in importList()"
                      :key="c.id"
                      class="cfg-card"
                      :class="{ 'is-active': c.id === profile.active_import }"
                    >
                      <div class="cfg-main">
                        <div class="cfg-head">
                          <n-input
                            v-if="editingId === c.id"
                            v-model:value="c.source_name"
                            size="tiny"
                            class="cfg-name-input"
                            @keyup.enter="commitRename"
                            @blur="commitRename"
                          />
                          <strong v-else>{{ c.source_name || "未命名配置" }}</strong>
                          <span v-if="c.id === profile.active_import" class="cfg-badge">当前</span>
                        </div>
                        <span class="cfg-meta">
                          {{ importLineCount(c.raw) }} 行 · {{ importSize(c.raw) }} · {{ importDate(c.imported_at) }}
                          <template v-if="c.overwrite_count"> · 已覆写 {{ c.overwrite_count }} 项</template>
                          <template v-else-if="c.source === 'runtime'"> · 运行态导出</template>
                        </span>
                      </div>
                      <div class="cfg-actions">
                        <n-button
                          size="tiny"
                          text
                          :disabled="c.id === profile.active_import || enabling"
                          :loading="switching === c.id"
                          @click.stop="switchTo(c)"
                        >
                          切换
                        </n-button>
                        <n-button size="tiny" text @click.stop="downloadImport(c)">下载</n-button>
                        <n-button size="tiny" text @click.stop="openOrigin(c)">原件</n-button>
                        <n-button size="tiny" text @click.stop="editingId = c.id">重命名</n-button>
                        <n-popconfirm @positive-click="removeImport(c.id)">
                          <template #trigger>
                            <n-button
                              size="tiny"
                              text
                              :disabled="c.id === profile.active_import"
                              @click.stop
                            >
                              删除
                            </n-button>
                          </template>
                          删除后原件一并删掉，不可恢复。确定删「{{ c.source_name || "未命名配置" }}」？
                        </n-popconfirm>
                      </div>
                    </div>
                  </div>
                  <p v-else class="app-help">还没有保存过配置。先保存当前运行配置，或者从下面导入一份。</p>

                  <div class="cfg-import">
                    <div class="cfg-subhead">导入</div>
                    <div
                      class="drop-zone"
                      :class="{ 'is-drag': dragging }"
                      @dragover.prevent="dragging = true"
                      @dragleave="dragging = false"
                      @drop.prevent="onDrop"
                      @click="pickFile"
                    >
                      <strong>拖入配置文件</strong>
                      <span class="app-help">可一次选多个（.yaml / .yml / .conf / .txt / .json）</span>
                    </div>
                    <input
                      ref="fileInput"
                      type="file"
                      multiple
                      accept=".yaml,.yml,.conf,.txt,.json"
                      class="hidden-input"
                      @change="onFilePick"
                    />
                    <n-button size="small" text @click="pasteOpen = !pasteOpen">
                      {{ pasteOpen ? "收起粘贴框" : "也可以直接粘贴内容" }}
                    </n-button>
                    <template v-if="pasteOpen">
                      <n-input
                        v-model:value="pasteText"
                        type="textarea"
                        :autosize="{ minRows: 5, maxRows: 12 }"
                        placeholder="粘贴 Clash / mihomo 配置文件内容"
                      />
                      <n-flex justify="end">
                        <n-button size="small" :disabled="!pasteText.trim()" @click="addPasted">
                          加入配置列表
                        </n-button>
                      </n-flex>
                    </template>
                  </div>
                </section>
              </div>

              <section v-else class="pane-block pane-block--flat">
                <div class="app-label">对外宣告的子网</div>
                <n-input
                  v-model:value="profile.subnet_text"
                  type="textarea"
                  :autosize="{ minRows: 2, maxRows: 6 }"
                  placeholder="一行一个，例如 192.168.10.0/24"
                />
                <div class="app-label" style="margin-top: 12px">出口节点</div>
                <n-input v-model:value="profile.exit_node" placeholder="留空表示不启用" clearable />
                <n-flex
                  justify="space-between"
                  align="center"
                  class="app-row"
                  style="margin-top: 12px"
                >
                  <div>
                    <div class="app-label">允许 Tailscale 接管 DNS</div>
                    <div class="app-help">会与 Landscape 的 DNS 抢 53 端口，默认关闭。</div>
                  </div>
                  <n-switch v-model:value="profile.accept_dns" />
                </n-flex>
                <n-flex justify="space-between" align="center" class="app-row">
                  <div class="app-label">允许通过 Tailscale 登录 SSH</div>
                  <n-switch v-model:value="profile.ssh" />
                </n-flex>
              </section>
          </section>

          <div v-if="result" class="result-block">
            <n-flex align="center" :size="8" class="result-head">
              <strong>编译结果</strong>
              <n-tag size="small">{{ result.total_rules }} 条规则</n-tag>
              <n-tag size="small" v-if="result.proxy_count">{{ result.proxy_count }} 个出口</n-tag>
            </n-flex>
            <n-flex :size="6" class="layer-list">
              <n-tag v-for="l in result.layers" :key="l.name" size="small" round>
                {{ l.name }} · {{ l.count }}
              </n-tag>
            </n-flex>
            <n-alert
              v-for="(w, i) in result.warnings"
              :key="i"
              type="warning"
              :show-icon="true"
              class="result-alert"
            >
              {{ w }}
            </n-alert>
            <div v-if="result.overrides?.length" class="override-list">
              <div class="app-label">被覆写的设置</div>
              <div v-for="(o, i) in result.overrides" :key="i" class="override-row">
                <code>{{ o.field }}</code>
                <n-tag size="tiny">{{ o.action }}</n-tag>
                <span>{{ o.reason }}</span>
              </div>
            </div>
            <div v-if="result.config_path" class="app-help">已写入 {{ result.config_path }}</div>
          </div>

          <div v-if="plan" class="result-block">
            <div class="result-head">
              <strong>将执行的命令</strong>
            </div>
            <div v-for="(c, i) in plan.commands" :key="i" class="cmd-row">
              <code>{{ c.program }} {{ c.args.join(" ") }}</code>
              <span class="app-help">{{ c.note }}</span>
            </div>
            <n-alert
              v-for="(w, i) in plan.warnings"
              :key="i"
              type="warning"
              :show-icon="true"
              class="result-alert"
            >
              {{ w }}
            </n-alert>
          </div>
        </div>
      </n-spin>

      <!-- 内嵌时没有 footer 插槽，操作条直接跟在内容后面 -->
      <n-flex
        v-if="inline"
        justify="space-between"
        align="center"
        class="drawer-foot drawer-foot--inline"
      >
        <span class="foot-hint">
          {{ sub === "config" ? "配置库的增删改会立刻写入，不用再点保存" : impactSummary }}
        </span>
        <n-flex v-if="sub !== 'config'" :size="8">
          <n-button size="small" quaternary :loading="busy" @click="runPreview">预览</n-button>
          <n-button size="small" :loading="busy" @click="runSave">仅保存</n-button>
          <n-button size="small" type="primary" :loading="enabling" @click="runEnable">
            保存并生效
          </n-button>
        </n-flex>
      </n-flex>

      <template v-if="!inline" #footer>
        <n-flex justify="space-between" align="center" class="drawer-foot">
          <span class="foot-hint">
            {{ sub === "config" ? "配置库的增删改会立刻写入，不用再点保存" : impactSummary }}
          </span>
          <n-flex v-if="sub !== 'config'" :size="8">
            <n-button quaternary :loading="busy" @click="runPreview">预览</n-button>
            <n-button :loading="busy" @click="runSave">仅保存</n-button>
            <n-button type="primary" :loading="enabling" @click="runEnable">
              保存并生效
            </n-button>
          </n-flex>
        </n-flex>
      </template>
    </component>
  </component>

  <n-modal
    v-model:show="originOpen"
    preset="card"
    :title="`原件 · ${originName}`"
    class="origin-modal"
    style="width: min(720px, 92vw)"
  >
    <div class="origin-body">
      <p class="app-help">
        导入当时的原始文件，只读。运行用的是覆写件，原件只用来核对与重新导入。
      </p>
      <n-input
        :value="originText"
        type="textarea"
        readonly
        :autosize="{ minRows: 12, maxRows: 22 }"
        :loading="originLoading"
        placeholder="加载中…"
      />
    </div>
    <template #footer>
      <n-flex justify="end" :size="8">
        <n-button size="small" @click="originOpen = false">关闭</n-button>
        <n-button size="small" :disabled="!originText.trim()" @click="downloadOrigin">
          下载原件
        </n-button>
      </n-flex>
    </template>
  </n-modal>
</template>

<style scoped>
/* 与 Sluice 同一套做法：页面 surface-low，卡片升到 surface-lowest；
   层高只靠色阶，不画描边、不加外发光；主色只出现在「选中」和「主行动」两处。
   间距只用 8 / 12 / 16 / 24 四档，圆角只用 12（小件）与 16（区块）。 */
.app-drawer {
  display: flex;
  flex-direction: column;
  gap: 16px;
}
/* 抽屉本身就是「页面表面」：亮暗都取 surface，卡片才往上抬一档。
   否则暗色下抽屉被抬成 container，卡片反而比底更暗，层高就反了。 */
.app-drawer-content {
  background: var(--m3-surface);
}

/* 状态块：整块一个色调，状态字不染彩色 */
.runtime-card {
  display: flex;
  flex-direction: column;
  gap: 12px;
  padding: 16px;
  border-radius: 16px;
  background: var(--m3-surface-container);
  transition: background-color 0.22s cubic-bezier(0.2, 0, 0, 1);
}
.runtime-card.is-live {
  background: color-mix(in srgb, var(--m3-success) 9%, var(--m3-card-bg));
}
.runtime-card.is-off {
  background: color-mix(in srgb, var(--m3-error) 7%, var(--m3-card-bg));
}
.runtime-main {
  display: flex;
  align-items: center;
  justify-content: space-between;
  flex-wrap: wrap;
  gap: 12px;
}
.runtime-state {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
}
.runtime-state strong {
  font-size: 19px;
  line-height: 26px;
  font-weight: 500;
  letter-spacing: -0.2px;
  color: var(--m3-on-surface);
}
.runtime-meta {
  display: flex;
  flex-wrap: wrap;
  gap: 10px;
  color: var(--m3-on-surface-variant);
  font-size: 12px;
  line-height: 16px;
}
.status-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(200px, 1fr));
  gap: 8px;
}
.status-item {
  display: flex;
  flex-direction: column;
  gap: 2px;
  padding: 8px 12px;
  border-radius: 12px;
  background: color-mix(in srgb, var(--m3-card-bg) 70%, transparent);
}
.status-item strong {
  font-size: 13px;
  line-height: 18px;
  font-weight: 500;
}
.status-item span {
  color: var(--m3-on-surface-variant);
  font-size: 12px;
  line-height: 16px;
}
.status-item.bad {
  background: color-mix(in srgb, var(--m3-error) 12%, var(--m3-card-bg));
}
.log-box {
  margin: 0;
  max-height: 220px;
  overflow: auto;
  padding: 10px 12px;
  border-radius: 12px;
  background: var(--m3-surface-high);
  color: var(--m3-on-surface);
  font-family: var(--m3-font-mono, ui-monospace, monospace);
  font-size: 11.5px;
  line-height: 1.6;
  white-space: pre-wrap;
  word-break: break-all;
}

/* ---- 分段控件：容器一层填充，选中段自身成胶囊；与全站按钮同一套形状 ---- */
.seg {
  display: flex;
  gap: 2px;
  height: 40px;
  padding: 2px;
  border-radius: 999px;
  background: var(--m3-surface-container);
  overflow-x: auto;
  scrollbar-width: none;
}
.seg::-webkit-scrollbar {
  display: none;
}
.seg__item {
  flex: 1 0 auto;
  min-width: 84px;
  height: 36px;
  padding: 0 16px;
  border: 0;
  border-radius: 999px;
  background: transparent;
  color: var(--m3-on-surface-variant);
  font: inherit;
  font-size: 13.5px;
  font-weight: 500;
  line-height: 1;
  white-space: nowrap;
  cursor: pointer;
  transition:
    background-color 0.22s cubic-bezier(0.2, 0, 0, 1),
    color 0.22s cubic-bezier(0.2, 0, 0, 1);
}
.seg__item:hover {
  background: color-mix(in srgb, var(--m3-on-surface) 6%, transparent);
}
.seg__item[aria-selected="true"],
.seg__item[aria-pressed="true"] {
  background: var(--m3-primary-container);
  color: var(--m3-on-primary-container);
  font-weight: 600;
}
.seg__item:focus-visible {
  outline: 2px solid var(--m3-primary);
  outline-offset: 2px;
}
/* 行内小分段：与主分段同族，只矮一档 */
.seg--inline {
  width: max-content;
  max-width: 100%;
  height: 36px;
}
.seg--inline .seg__item {
  min-width: 0;
  height: 32px;
  font-size: 13px;
}
/* 二级标签：等宽四段，间距统一 4px；不再按文字长短各自撑宽，
   否则选中块一宽一窄，看着像没对齐 */
.seg--sub {
  height: 32px;
  gap: 4px;
  padding: 0;
  background: none;
  border-radius: 0;
  margin-bottom: 8px;
}
.seg--sub .seg__item {
  flex: 1 1 0;
  min-width: 0;
  height: 32px;
  padding: 0 8px;
  border-radius: 999px;
  background: var(--m3-surface-container);
  font-size: 12.5px;
  text-align: center;
}
.seg--sub .seg__item[aria-selected="true"] {
  background: var(--m3-secondary-container);
  color: var(--m3-on-secondary-container);
  font-weight: 600;
}

/* ---- 分页：抬头一行字重、一行说明，再进内容 ---- */
.pane {
  display: flex;
  flex-direction: column;
  gap: 12px;
}
.pane-head {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: 12px;
}
.pane-head h2 {
  margin: 0;
  font-size: 16px;
  line-height: 24px;
  font-weight: 500;
  letter-spacing: 0.1px;
  color: var(--m3-on-surface);
}
.pane-meta {
  color: var(--m3-on-surface-variant);
  font-size: 12px;
  line-height: 16px;
  text-align: right;
  max-width: 60%;
}
.pane-desc {
  margin: -4px 0 0;
  color: var(--m3-on-surface-variant);
  font-size: 12.5px;
  line-height: 19px;
}
.pane-block {
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding: 14px;
  border-radius: 20px;
  background: var(--m3-surface-container);
}
.pane-block--flat {
  padding: 16px;
  border-radius: 16px;
  background: var(--m3-card-bg);
}
.block-head {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: 12px;
  margin-top: 2px;
}
/* 抬头已被二级标签接管，这里只剩「一句说明 + 右侧计数」 */
.block-line {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: 12px;
  margin-top: 2px;
}
.block-line .pane-desc {
  margin: 0;
}
.block-line .block-meta {
  flex: none;
  white-space: nowrap;
}
.block-head h3 {
  margin: 0;
  font-size: 13px;
  line-height: 20px;
  font-weight: 600;
  letter-spacing: 0.2px;
  color: var(--m3-on-surface);
}
.block-meta {
  color: var(--m3-on-surface-variant);
  font-size: 12px;
  line-height: 16px;
}

/* ---- 文本档位：只有三档，避免字号越加越多 ---- */
.app-hint {
  margin: 0 0 12px;
  color: var(--m3-on-surface-variant);
  font-size: 13px;
  line-height: 20px;
}
.app-help {
  color: var(--m3-on-surface-variant);
  font-size: 12px;
  line-height: 18px;
}
.app-label {
  margin-bottom: 6px;
  color: var(--m3-on-surface-variant);
  font-size: 12px;
  line-height: 16px;
  font-weight: 500;
  letter-spacing: 0.2px;
}
.app-row {
  padding: 10px 0;
  gap: 16px;
}
.app-mode {
  margin-bottom: 12px;
}

/* ---- 可选项：不画线，默认比所在底亮一档，悬停升一档，选中换填充 ---- */
.scene-card,
.option-card {
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding: 12px 14px;
  border-radius: 12px;
  background: var(--m3-card-bg);
  cursor: pointer;
  transition: background-color 0.22s cubic-bezier(0.2, 0, 0, 1);
  min-height: 84px;
}
.scene-card {
  min-height: 96px;
  gap: 6px;
}
.scene-card:hover,
.option-card:hover {
  background: var(--m3-surface-container);
}
.scene-card.active,
.option-card.is-on {
  background: var(--m3-secondary-container);
}
.scene-card strong,
.option-head strong {
  font-size: 13.5px;
  line-height: 20px;
  font-weight: 500;
  color: var(--m3-on-surface);
}
.scene-card.active strong,
.option-card.is-on .option-head strong {
  color: var(--m3-on-secondary-container);
  font-weight: 600;
}
.scene-card span,
.option-note {
  color: var(--m3-on-surface-variant);
  font-size: 12px;
  line-height: 18px;
}
.scene-card.active span,
.option-card.is-on .option-note {
  color: color-mix(in srgb, var(--m3-on-secondary-container) 80%, transparent);
}
.option-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(184px, 1fr));
  align-content: start;
  align-items: start;
  gap: 10px;
}
.option-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}
/* 选中不只靠底色：一枚实心勾，色弱也分得清 */
.option-check {
  display: grid;
  place-items: center;
  width: 16px;
  height: 16px;
  flex: none;
  border-radius: 50%;
  background: var(--m3-primary);
  color: var(--m3-on-primary);
  font-size: 10px;
  line-height: 1;
}
.option-foot {
  display: flex;
  align-items: center;
  gap: 6px;
  margin-top: 2px;
}
.option-select {
  flex: 1;
  min-width: 0;
}
.section-body {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

/* ---- 导入：虚线只作提示，仍是发丝级 ---- */
.drop-zone {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 4px;
  padding: 20px;
  border-radius: 12px;
  border: 1px dashed color-mix(in srgb, var(--m3-outline-variant) 70%, transparent);
  background: var(--m3-card-bg);
  cursor: pointer;
  text-align: center;
  transition: background-color 0.22s cubic-bezier(0.2, 0, 0, 1);
}
.drop-zone:hover,
.drop-zone.is-drag {
  background: var(--m3-surface-container);
}
.hidden-input {
  display: none;
}
.import-chip {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 12px 14px;
  border-radius: 12px;
  background: var(--m3-card-bg);
}
.import-chip strong {
  font-size: 13.5px;
  line-height: 20px;
  font-weight: 500;
}

/* 配置文件库：一份一行，当前那份换填充，其余保持中性 */
/* 配置页：说明单独占一行，份数与当前项另起一行，避免挤进句子里 */
.pane-block--config .block-line {
  flex-wrap: wrap;
  row-gap: 2px;
}
.pane-block--config .block-line .pane-desc {
  flex: 1 1 100%;
}
.cfg-list {
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.cfg-card {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 10px 12px;
  border-radius: 12px;
  background: var(--m3-card-bg);
  transition: background-color 0.2s cubic-bezier(0.2, 0, 0, 1);
}
.cfg-card:hover {
  background: var(--m3-surface-lowest);
}
.cfg-card.is-active {
  background: var(--m3-secondary-container);
}
.cfg-main {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 2px;
}
.cfg-head {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}
.cfg-head strong {
  flex: 1 1 auto;
  min-width: 0;
  font-size: 13.5px;
  line-height: 20px;
  font-weight: 500;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.cfg-badge {
  flex: none;
  padding: 1px 8px;
  border-radius: 999px;
  background: var(--m3-surface-lowest);
  color: var(--m3-on-secondary-container);
  font-size: 11.5px;
  line-height: 18px;
}
.cfg-meta {
  color: var(--m3-on-surface-variant);
  font-size: 12px;
  line-height: 16px;
}
.cfg-actions {
  flex: none;
  display: flex;
  align-items: center;
  gap: 10px;
}
.cfg-actions :deep(.n-button) {
  padding: 0;
}
.cfg-name-input {
  max-width: 220px;
}
/* 配置页：保存一排、列表一列、导入一块，三块之间统一 12px */
.pane-block--config {
  gap: 12px;
}
.cfg-save {
  display: flex;
  align-items: center;
  gap: 8px;
  min-height: 28px;
}
.cfg-save-name {
  flex: 1;
  max-width: 320px;
}
.cfg-import {
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding-top: 12px;
  border-top: 1px solid var(--m3-outline-variant);
}
.cfg-subhead {
  color: var(--m3-on-surface);
  font-size: 12.5px;
  line-height: 18px;
  font-weight: 600;
}
.cfg-add {
  display: flex;
  flex-direction: column;
  gap: 8px;
  margin-top: 2px;
}

/* ---- 规则包 ---- */
.pack-card {
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding: 12px;
  border-radius: 12px;
  background: var(--m3-card-bg);
}
.pack-head {
  display: flex;
  align-items: center;
  gap: 8px;
}
.pack-name {
  flex: 1;
}
.pack-target {
  display: flex;
  align-items: center;
  gap: 8px;
}
.rule-row {
  display: flex;
  align-items: center;
  gap: 6px;
}
.rule-kind {
  width: 104px;
  flex: none;
}
.rule-target {
  width: 96px;
  flex: none;
}
.pack-actions {
  display: flex;
  gap: 8px;
}
.pack-paste {
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.unknown-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 8px 10px;
  border-radius: 10px;
  background: var(--m3-surface-container);
}
.unknown-text {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 12px;
  min-width: 0;
}
.unknown-text code {
  padding: 1px 4px;
  border-radius: 4px;
  background: var(--m3-surface-low);
  font-family: var(--m3-font-mono, ui-monospace, monospace);
  font-size: 11px;
}
.row-select {
  width: 124px;
  flex: none;
}
.row-hint {
  color: var(--m3-on-surface-variant);
  font-size: 12px;
  line-height: 18px;
}
.row-warn {
  margin: 4px 0 0;
  color: var(--m3-error);
  font-size: 12px;
  line-height: 18px;
}

/* ---- 结果 ---- */
.result-block {
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding: 16px;
  border-radius: 16px;
  background: var(--m3-surface-container);
}
.result-head {
  align-items: center;
}
.layer-list {
  flex-wrap: wrap;
}
.result-alert {
  border-radius: 12px;
}
.override-row {
  display: flex;
  align-items: baseline;
  gap: 8px;
  padding: 4px 0;
  font-size: 12px;
}
.override-row span {
  color: var(--m3-on-surface-variant);
  line-height: 1.6;
}
.cmd-row {
  display: flex;
  flex-direction: column;
  gap: 2px;
  padding: 6px 0;
}
.cmd-row code {
  font-family: var(--m3-font-mono, ui-monospace, monospace);
  font-size: 12px;
  word-break: break-all;
}
.foot-hint {
  color: var(--m3-on-surface-variant);
  font-size: 12px;
  line-height: 16px;
}

/* ---- 窄屏：可选项单列，规则包控件换行 ---- */
@media (max-width: 560px) {
  .option-grid {
    grid-template-columns: 1fr;
  }
  .row-select {
    width: 132px;
  }
  .rule-kind {
    width: 88px;
  }
  .rule-target {
    width: 82px;
  }
  .app-mode {
    width: 100%;
  }
}
</style>
