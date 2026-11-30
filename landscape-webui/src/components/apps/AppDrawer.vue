<script setup lang="ts">
import { computed, reactive, ref, watch } from "vue";
import {
  enable_app,
  get_catalog,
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

const props = defineProps<{ show: boolean; kind: AppKind }>();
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

// 卡片展开状态：默认只展开规则集，其余按需打开，避免一进高级页就是一屏折叠头
const sections = reactive({ rules: true, fixes: false, import: false, packs: false });

// 导入配置：文件入口 + 粘贴入口
const fileInput = ref<HTMLInputElement | null>(null);
const dragging = ref(false);
const pasteOpen = ref(false);
const importName = ref("");
const importLines = ref(0);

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
      profile.import_raw = p.imported?.raw ?? "";
    }
  } catch (e: any) {
    window.$message?.error(e?.message ?? "加载应用信息失败");
  } finally {
    loading.value = false;
  }
}

watch(
  () => props.show,
  (v) => {
    if (v) {
      tab.value = "basic";
      probes.value = [];
      steps.value = [];
      logsText.value = "";
      showLogs.value = false;
      load();
    }
  },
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
    profile.imported = profile.import_raw?.trim()
      ? { source_name: importName.value || "pasted", raw: profile.import_raw }
      : null;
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
      imported: profile.imported,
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
    window.$message?.error(e?.message ?? "预览失败");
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
    window.$message?.error(e?.message ?? "保存失败");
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

/// 一键启用：保存 → 安装 → 起服务 → 探测，结果一条条摆出来
async function runEnable() {
  enabling.value = true;
  steps.value = [];
  probes.value = [];
  showLogs.value = false;
  try {
    const r = await enable_app(props.kind, buildPayload());
    steps.value = r.steps ?? [];
    probes.value = r.probes ?? [];
    status.value = r.status ?? status.value;
    if (r.compile) applyCompile(r.compile);
    const bad = steps.value.filter((x) => !x.ok);
    if (bad.length) window.$message?.warning(`「${bad[0].name}」没通过，看下面的清单`);
    else window.$message?.success("已启用");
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
    window.$message?.error(e?.message ?? "探测失败");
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
    window.$message?.error(e?.message ?? "停止失败");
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

// —— 导入配置 ——
function pickFile() {
  fileInput.value?.click();
}

async function readFile(file: File) {
  const text = await file.text();
  profile.import_raw = text;
  importName.value = file.name;
  importLines.value = text.split("\n").length;
  window.$message?.success(`已读取 ${file.name}`);
}

async function onFilePick(e: Event) {
  const f = (e.target as HTMLInputElement).files?.[0];
  if (f) await readFile(f);
  (e.target as HTMLInputElement).value = "";
}

async function onDrop(e: DragEvent) {
  dragging.value = false;
  const f = e.dataTransfer?.files?.[0];
  if (f) await readFile(f);
}

function clearImport() {
  profile.import_raw = "";
  importName.value = "";
  importLines.value = 0;
}

const ruleCount = computed(() => {
  if (!isProxy.value) return 0;
  return result.value?.total_rules ?? 0;
});
</script>

<template>
  <n-drawer v-model:show="visible" :width="'min(720px, 100vw)'" placement="right">
    <n-drawer-content :native-scrollbar="false" closable>
      <template #header>
        <n-flex align="center" :size="10">
          <strong>{{ catalog?.spec.name ?? kind }}</strong>
          <n-tag v-if="result?.ready || plan?.ready" round size="small" type="success">
            已就绪
          </n-tag>
          <n-tag v-else round size="small">未配置</n-tag>
        </n-flex>
      </template>

      <n-spin :show="loading">
        <div class="app-drawer" v-if="catalog">
          <div class="runtime-card">
            <n-flex justify="space-between" align="center" :size="8">
              <n-flex align="center" :size="8">
                <n-tag
                  round
                  size="small"
                  :type="status?.active ? 'success' : status?.installed ? 'default' : 'warning'"
                >
                  {{ status?.active ? "运行中" : status?.installed ? "已安装·未运行" : "未安装" }}
                </n-tag>
                <span class="app-help" v-if="status?.version">{{ status.version }}</span>
                <span class="app-help" v-if="status?.listen">监听 {{ status.listen }}</span>
              </n-flex>
              <n-flex :size="6">
                <n-button size="small" :loading="probing" @click="runProbe">探测</n-button>
                <n-button size="small" @click="doLogs">日志</n-button>
                <n-button size="small" :disabled="!status?.active" @click="doStop">停止</n-button>
              </n-flex>
            </n-flex>

            <div v-if="steps.length" class="step-list">
              <div v-for="(s, i) in steps" :key="i" class="step-row">
                <n-tag size="tiny" :type="s.ok ? 'success' : 'error'">{{ s.name }}</n-tag>
                <span class="app-help">{{ s.detail }}</span>
              </div>
            </div>

            <div v-if="probes.length" class="probe-list">
              <div v-for="p in probes" :key="p.key" class="probe-row">
                <span class="probe-dot" :class="p.ok ? 'ok' : 'bad'"></span>
                <span class="probe-label">{{ p.label }}</span>
                <span class="app-help">{{ p.detail }}</span>
              </div>
            </div>

            <pre v-if="showLogs" class="log-box">{{ logsText }}</pre>
          </div>

          <n-tabs v-model:value="tab" type="segment" animated>
            <n-tab-pane name="basic" tab="基础">
              <p class="app-hint">{{ catalog.spec.summary }}</p>

              <template v-if="isProxy">
                <n-radio-group v-model:value="profile.sub_mode" class="app-mode">
                  <n-radio-button value="provider">订阅链接</n-radio-button>
                  <n-radio-button value="nodes">节点链接</n-radio-button>
                </n-radio-group>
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
            </n-tab-pane>

            <n-tab-pane v-if="catalog.spec.scenes.length" name="scene" tab="场景">
              <p class="app-hint">选一个即可，不需要自己写规则。</p>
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
            </n-tab-pane>

            <n-tab-pane name="advanced" tab="高级">
              <div v-if="isProxy" class="stack">
                <section class="section-card">
                  <header class="section-head" @click="sections.rules = !sections.rules">
                    <div class="section-title">
                      <strong>规则集</strong>
                      <span class="section-meta">
                        {{ (profile.rule_sets ?? []).length }} / {{ catalog.rule_sets.length }}
                      </span>
                    </div>
                    <span class="section-chev" :class="{ open: sections.rules }">›</span>
                  </header>
                  <div v-show="sections.rules" class="section-body">
                    <div v-for="rs in catalog.rule_sets" :key="rs.id" class="row">
                      <div class="row-main">
                        <n-checkbox
                          :checked="ruleSetChecked(rs.id)"
                          @update:checked="(v: boolean) => toggleRuleSet(rs.id, v)"
                        >
                          {{ rs.name }}
                        </n-checkbox>
                        <span class="row-hint">{{ rs.note }}</span>
                      </div>
                      <div v-if="ruleSetChecked(rs.id)" class="row-ctl">
                        <n-tag v-if="ruleSetTarget(rs.id) === null" size="tiny" round>推荐</n-tag>
                        <n-select
                          size="small"
                          class="row-select"
                          :value="ruleSetEffective(rs.id)"
                          :options="targets"
                          @update:value="(v: string) => setRuleSetTarget(rs.id, v)"
                        />
                      </div>
                    </div>
                  </div>
                </section>

                <section class="section-card">
                  <header class="section-head" @click="sections.fixes = !sections.fixes">
                    <div class="section-title">
                      <strong>问题修复</strong>
                      <span class="section-meta">{{ (profile.fixes ?? []).length }} 项已启用</span>
                    </div>
                    <span class="section-chev" :class="{ open: sections.fixes }">›</span>
                  </header>
                  <div v-show="sections.fixes" class="section-body">
                    <p class="app-help">症状对得上就勾上，不用管规则怎么写。</p>
                    <div v-for="f in catalog.fixes" :key="f.id" class="row">
                      <div class="row-main">
                        <n-checkbox
                          :checked="fixChecked(f.id)"
                          @update:checked="(v: boolean) => toggleFix(f.id, v)"
                        >
                          {{ f.name }}
                        </n-checkbox>
                        <span class="row-hint">{{ f.symptom }}</span>
                      </div>
                    </div>
                  </div>
                </section>

                <section class="section-card">
                  <header class="section-head" @click="sections.import = !sections.import">
                    <div class="section-title">
                      <strong>导入配置</strong>
                      <span class="section-meta">
                        {{ profile.import_raw?.trim() ? importName || "已粘贴" : "未导入" }}
                      </span>
                    </div>
                    <span class="section-chev" :class="{ open: sections.import }">›</span>
                  </header>
                  <div v-show="sections.import" class="section-body">
                    <p class="app-help">
                      只抽取节点与规则。TUN、DNS、端口、策略组会被自动覆写，并在结果里逐条列出。
                    </p>
                    <div v-if="profile.import_raw?.trim()" class="import-chip">
                      <div>
                        <strong>{{ importName || "粘贴的内容" }}</strong>
                        <span class="row-hint">
                          {{ profile.import_raw.split("\n").length }} 行 · 保存时一并写入
                        </span>
                      </div>
                      <n-button size="tiny" quaternary @click="clearImport">移除</n-button>
                    </div>
                    <template v-else>
                      <div
                        class="drop-zone"
                        :class="{ 'is-drag': dragging }"
                        @dragover.prevent="dragging = true"
                        @dragleave="dragging = false"
                        @drop.prevent="onDrop"
                        @click="pickFile"
                      >
                        <strong>拖入配置文件</strong>
                        <span class="app-help">或点这里选择文件（.yaml / .yml / .conf / .txt）</span>
                      </div>
                      <input
                        ref="fileInput"
                        type="file"
                        accept=".yaml,.yml,.conf,.txt,.json"
                        class="hidden-input"
                        @change="onFilePick"
                      />
                      <n-button size="small" text @click="pasteOpen = !pasteOpen">
                        {{ pasteOpen ? "收起粘贴框" : "也可以直接粘贴内容" }}
                      </n-button>
                      <n-input
                        v-if="pasteOpen"
                        v-model:value="profile.import_raw"
                        type="textarea"
                        :autosize="{ minRows: 5, maxRows: 12 }"
                        placeholder="粘贴 Clash / mihomo 配置文件内容"
                      />
                    </template>
                  </div>
                </section>

                <section class="section-card">
                  <header class="section-head" @click="sections.packs = !sections.packs">
                    <div class="section-title">
                      <strong>自定义规则包</strong>
                      <span class="section-meta">{{ (profile.custom_rule_sets ?? []).length }} 个</span>
                    </div>
                    <span class="section-chev" :class="{ open: sections.packs }">›</span>
                  </header>
                  <div v-show="sections.packs" class="section-body">
                    <p class="app-help">
                      把一组规则存成一张卡片，比如几条 Mediafire 规则存成「Mediafire」，以后勾一下就用。
                    </p>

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
              </div>

              <section v-else class="section-card section-card--flat">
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
            </n-tab-pane>
          </n-tabs>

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

      <template #footer>
        <n-flex justify="space-between" align="center">
          <span class="app-help">
            {{ isProxy ? `${ruleCount} 条规则` : "登录后自动回读状态" }}
          </span>
          <n-flex :size="8">
            <n-button :loading="busy" @click="runPreview">预览</n-button>
            <n-button :loading="busy" @click="runSave">仅保存</n-button>
            <n-button type="primary" :loading="enabling" @click="runEnable">
              保存并启用
            </n-button>
          </n-flex>
        </n-flex>
      </template>
    </n-drawer-content>
  </n-drawer>
</template>

<style scoped>
.app-drawer {
  display: flex;
  flex-direction: column;
  gap: 16px;
}
.runtime-card {
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding: 14px 16px;
  border-radius: 16px;
  background: var(--m3-surface-container);
}
.step-list,
.probe-list {
  display: flex;
  flex-direction: column;
  gap: 6px;
}
.step-row {
  display: flex;
  align-items: baseline;
  gap: 8px;
}
.probe-row {
  display: flex;
  align-items: baseline;
  gap: 8px;
  font-size: 13px;
}
.probe-label {
  min-width: 84px;
}
.probe-dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: var(--m3-outline);
  flex: none;
  transform: translateY(-1px);
}
.probe-dot.ok {
  background: var(--m3-success, #2f9e44);
}
.probe-dot.bad {
  background: var(--m3-error);
}
.log-box {
  margin: 0;
  max-height: 220px;
  overflow: auto;
  padding: 10px 12px;
  border-radius: 12px;
  background: var(--m3-surface-container-high);
  font-family: var(--m3-font-mono, monospace);
  font-size: 11px;
  line-height: 1.55;
  white-space: pre-wrap;
  word-break: break-all;
}
.app-hint {
  margin: 0 0 12px;
  color: var(--m3-on-surface-variant);
  line-height: 1.6;
}
.app-help {
  color: var(--m3-on-surface-variant);
  font-size: 12px;
  line-height: 1.6;
}
.app-label {
  font-size: 13px;
  color: var(--m3-on-surface-variant);
  margin-bottom: 6px;
}
.app-row {
  padding: 10px 0;
  gap: 16px;
}
.app-mode {
  margin-bottom: 12px;
}
.scene-card {
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding: 14px 16px;
  border-radius: 16px;
  background: var(--m3-card-bg, var(--m3-surface-container));
  cursor: pointer;
  transition: background 0.15s ease, box-shadow 0.15s ease;
  /* 选中态画在盒子内部：outline 画在盒外，会被滚动容器裁掉并压住相邻卡片 */
  box-shadow: inset 0 0 0 0 var(--m3-primary);
  min-height: 96px;
}
.scene-card.active {
  box-shadow: inset 0 0 0 2px var(--m3-primary);
  background: var(--m3-surface-container-high);
}

/* 高级页统一卡片骨架 */
.stack {
  display: flex;
  flex-direction: column;
  gap: 12px;
}
.section-card {
  border-radius: 16px;
  background: var(--m3-card-bg, var(--m3-surface-container));
  padding: 4px 16px 8px;
}
.section-card--flat {
  padding: 16px;
}
.section-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 14px 0 10px;
  cursor: pointer;
  user-select: none;
}
.section-title {
  display: flex;
  align-items: baseline;
  gap: 8px;
  min-width: 0;
}
.section-title strong {
  font-size: 14px;
}
.section-meta {
  color: var(--m3-on-surface-variant);
  font-size: 12px;
}
.section-chev {
  color: var(--m3-on-surface-variant);
  font-size: 18px;
  line-height: 1;
  transition: transform 0.15s ease;
}
.section-chev.open {
  transform: rotate(90deg);
}
.section-body {
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding-bottom: 8px;
}
.row {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
}
.row-main {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
}
/* 窄屏：控件换到下一行，避免挤掉规则集名称 */
@media (max-width: 560px) {
  .row {
    flex-direction: column;
    align-items: stretch;
    gap: 6px;
  }
  .row-ctl {
    justify-content: flex-end;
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
  .section-card {
    padding: 2px 12px 6px;
  }
}
.row-ctl {
  display: flex;
  align-items: center;
  gap: 6px;
  flex: none;
  margin-top: 1px;
}
.row-select {
  width: 124px;
  flex: none;
}
.row-hint {
  color: var(--m3-on-surface-variant);
  font-size: 12px;
  line-height: 1.5;
}
.row-warn {
  margin: 4px 0 0;
  color: var(--m3-error);
  font-size: 12px;
}
/* 导入配置 */
.drop-zone {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 4px;
  padding: 20px;
  border-radius: 12px;
  border: 1px dashed var(--m3-outline-variant, var(--m3-outline));
  background: var(--m3-surface-container-high);
  cursor: pointer;
  text-align: center;
}
.drop-zone.is-drag {
  border-color: var(--m3-primary);
  background: var(--m3-surface-container-highest, var(--m3-surface-container-high));
}
.hidden-input {
  display: none;
}
.import-chip {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 10px 12px;
  border-radius: 12px;
  background: var(--m3-surface-container-high);
}
.import-chip strong {
  font-size: 13px;
}
/* 规则包 */
.pack-card {
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding: 12px;
  border-radius: 12px;
  background: var(--m3-surface-high, var(--m3-surface-container-high));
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
  background: var(--m3-surface-container-highest, #fff);
}
.unknown-text {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 12px;
  min-width: 0;
}
.unknown-text code {
  font-family: var(--m3-font-mono, monospace);
  font-size: 11px;
  padding: 1px 4px;
  border-radius: 4px;
  background: var(--m3-surface-container);
}
.scene-card strong {
  font-size: 14px;
}
.scene-card span {
  color: var(--m3-on-surface-variant);
  font-size: 12px;
  line-height: 1.6;
}
.result-block {
  border-radius: 16px;
  background: var(--m3-surface-container);
  padding: 14px 16px;
  display: flex;
  flex-direction: column;
  gap: 10px;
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
  font-family: var(--m3-font-mono, monospace);
  font-size: 12px;
  word-break: break-all;
}
</style>
