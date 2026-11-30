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
      ? { source_name: "pasted", raw: profile.import_raw }
      : null;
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

function setRuleSetTarget(id: string, v: string | null) {
  const item = (profile.rule_sets ?? []).find((x: any) => x.id === id);
  if (item) item.target = v;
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

function addCustomRule() {
  if (!profile.custom_rule_sets?.length) {
    profile.custom_rule_sets = [{ name: "我的规则", enabled: true, rules: [] }];
  }
  profile.custom_rule_sets[0].rules.push({
    kind: "domain_suffix",
    value: "",
    target: "direct",
    no_resolve: false,
  });
}

function removeCustomRule(index: number) {
  profile.custom_rule_sets[0].rules.splice(index, 1);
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
              <n-collapse :default-expanded-names="isProxy ? ['modules'] : ['network']">
                <template v-if="isProxy">
                  <n-collapse-item title="规则集" name="modules">
                    <div v-for="rs in catalog.rule_sets" :key="rs.id" class="adv-row">
                      <n-checkbox
                        :checked="ruleSetChecked(rs.id)"
                        @update:checked="(v: boolean) => toggleRuleSet(rs.id, v)"
                      >
                        {{ rs.name }}
                      </n-checkbox>
                      <n-select
                        v-if="ruleSetChecked(rs.id)"
                        size="small"
                        style="width: 132px"
                        :value="ruleSetTarget(rs.id)"
                        :options="targets"
                        placeholder="默认"
                        clearable
                        @update:value="(v: string | null) => setRuleSetTarget(rs.id, v)"
                      />
                    </div>
                  </n-collapse-item>

                  <n-collapse-item title="问题修复" name="fixes">
                    <div v-for="f in catalog.fixes" :key="f.id" class="adv-row adv-row--stack">
                      <n-checkbox
                        :checked="fixChecked(f.id)"
                        @update:checked="(v: boolean) => toggleFix(f.id, v)"
                      >
                        {{ f.name }}
                      </n-checkbox>
                      <span class="app-help">{{ f.symptom }}</span>
                    </div>
                  </n-collapse-item>

                  <n-collapse-item title="导入配置" name="import">
                    <p class="app-help">
                      只抽取节点与规则。TUN、DNS、端口、策略组会被自动覆写，并在结果里逐条列出。
                    </p>
                    <n-input
                      v-model:value="profile.import_raw"
                      type="textarea"
                      :autosize="{ minRows: 5, maxRows: 12 }"
                      placeholder="粘贴配置文件内容"
                    />
                  </n-collapse-item>

                  <n-collapse-item title="自定义规则" name="custom">
                    <div
                      v-for="(set, si) in profile.custom_rule_sets ?? []"
                      :key="si"
                      class="custom-set"
                    >
                      <n-flex align="center" justify="space-between">
                        <strong>{{ set.name }}</strong>
                        <n-switch v-model:value="set.enabled" size="small" />
                      </n-flex>
                      <div v-for="(r, ri) in set.rules" :key="ri" class="custom-rule">
                        <n-select
                          size="small"
                          style="width: 108px"
                          v-model:value="r.kind"
                          :options="[
                            { label: '域名后缀', value: 'domain_suffix' },
                            { label: '完整域名', value: 'domain' },
                            { label: '关键字', value: 'domain_keyword' },
                            { label: 'IP 网段', value: 'ip_cidr' },
                            { label: '站点库', value: 'geosite' },
                            { label: 'IP 库', value: 'geoip' },
                          ]"
                        />
                        <n-input size="small" v-model:value="r.value" placeholder="example.com" />
                        <n-select
                          size="small"
                          style="width: 104px"
                          v-model:value="r.target"
                          :options="targets"
                        />
                        <n-button size="tiny" quaternary @click="removeCustomRule(ri)">
                          删除
                        </n-button>
                      </div>
                      <n-button size="small" dashed block @click="addCustomRule">
                        + 添加规则
                      </n-button>
                    </div>
                    <n-button
                      v-if="!profile.custom_rule_sets?.length"
                      size="small"
                      dashed
                      block
                      @click="addCustomRule"
                    >
                      + 新建「我的规则」
                    </n-button>
                  </n-collapse-item>
                </template>

                <n-collapse-item v-else title="网络参数" name="network">
                  <div class="app-label">对外宣告的子网</div>
                  <n-input
                    v-model:value="profile.subnet_text"
                    type="textarea"
                    :autosize="{ minRows: 2, maxRows: 6 }"
                    placeholder="一行一个，例如 192.168.10.0/24"
                  />
                  <div class="app-label" style="margin-top: 12px">出口节点</div>
                  <n-input v-model:value="profile.exit_node" placeholder="留空表示不启用" clearable />
                  <n-flex justify="space-between" align="center" class="app-row" style="margin-top: 12px">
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
                </n-collapse-item>
              </n-collapse>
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
  background: var(--m3-surface-container);
  cursor: pointer;
  transition: background 0.15s ease, outline-color 0.15s ease;
  outline: 2px solid transparent;
  min-height: 96px;
}
.scene-card.active {
  outline-color: var(--m3-primary);
  background: var(--m3-surface-container-high);
}
.scene-card strong {
  font-size: 14px;
}
.scene-card span {
  color: var(--m3-on-surface-variant);
  font-size: 12px;
  line-height: 1.6;
}
.adv-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 6px 0;
}
.adv-row--stack {
  align-items: flex-start;
  flex-direction: column;
  gap: 2px;
}
.custom-set {
  display: flex;
  flex-direction: column;
  gap: 8px;
  margin-bottom: 12px;
}
.custom-rule {
  display: flex;
  align-items: center;
  gap: 6px;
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
