<script setup lang="ts">
import { onMounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import { list_apps, type AppSummary, type AppKind } from "@/api/apps";
import AppDrawer from "@/components/apps/AppDrawer.vue";

const { t } = useI18n();

const fallback: AppSummary[] = [
  {
    kind: "mihomo",
    name: "mihomo",
    summary: "接管需要走代理的流量。Landscape 负责把流量送进来，你只需要给它一个出口。",
    configured: false,
    ready: false,
    running: false,
    minimal: [],
    probes: [],
  },
  {
    kind: "sing-box",
    name: "sing-box",
    summary: "接管需要走代理的流量。Landscape 负责把流量送进来，你只需要给它一个出口。",
    configured: false,
    ready: false,
    running: false,
    minimal: [],
    probes: [],
  },
  {
    kind: "tailscale",
    name: "Tailscale",
    summary: "把设备连成一张私有网，不需要公网 IP，也不需要配端口映射。",
    configured: false,
    ready: false,
    running: false,
    minimal: [],
    probes: [],
  },
];

const apps = ref<AppSummary[]>(fallback);
// 版本串里只有版本号有用，整串塞进 title
const shortVersion = (v?: string | null) => {
  const hit = (v ?? "").match(/\bv?\d+\.\d+\.\d+\b/);
  return hit ? hit[0] : (v ?? "");
};
const loading = ref(false);
const open = ref(false);
const current = ref<AppKind>("mihomo");

const accents: Record<string, { initial: string; color: string }> = {
  mihomo: { initial: "M", color: "#316483" },
  "sing-box": { initial: "S", color: "#386A20" },
  tailscale: { initial: "T", color: "#0061A4" },
};

async function reload() {
  loading.value = true;
  try {
    const list = await list_apps();
    if (list?.length) apps.value = list;
  } catch {
    // 后端还没部署时保持兜底列表，界面不报错
  } finally {
    loading.value = false;
  }
}

function configure(kind: string) {
  current.value = kind as AppKind;
  open.value = true;
}

onMounted(reload);
</script>

<template>
  <n-flex vertical class="apps-page">
    <div class="apps-hero">
      <div class="apps-intro">
        <h2>{{ t("apps.title") }}</h2>
        <p>{{ t("apps.subtitle") }}</p>
      </div>
      <div class="apps-summary">
        <div class="apps-metric">
          <span>{{ t("apps.installed") }}</span>
          <strong>{{ apps.filter((a) => a.configured).length }}</strong>
        </div>
        <div class="apps-metric">
          <span>{{ t("apps.running") }}</span>
          <strong>{{ apps.filter((a) => a.running).length }}</strong>
        </div>
        <div class="apps-metric apps-metric--wide">
          <span>{{ t("apps.default_policy") }}</span>
          <strong>{{ t("apps.all_disabled") }}</strong>
        </div>
      </div>
    </div>

    <n-grid x-gap="12" y-gap="12" cols="1 700:2 1200:3">
      <n-grid-item v-for="app in apps" :key="app.kind" style="display: flex">
        <n-card
          class="m3-detail-card app-card"
          content-style="display: flex; flex-direction: column; gap: 14px; flex: 1;"
        >
          <template #header>
            <n-flex align="center" :size="12">
              <n-avatar round :size="38" :color="accents[app.kind]?.color" class="app-avatar">
                {{ accents[app.kind]?.initial }}
              </n-avatar>
              <div class="app-title">
                <strong>{{ app.name }}</strong>
                <span>应用</span>
              </div>
            </n-flex>
          </template>
          <template #header-extra>
            <!-- 状态自己是一块色，不靠描边小标签 -->
            <span
              class="app-state-chip"
              :class="
                app.running ? 'is-live' : app.ready ? 'is-ready' : app.configured ? 'is-partial' : 'is-off'
              "
            >
              {{
                app.running
                  ? "运行中"
                  : app.ready
                    ? "已配置·未启动"
                    : app.configured
                      ? "待补齐"
                      : "未配置"
              }}
            </span>
          </template>

          <p class="app-description">{{ app.summary }}</p>

          <div class="app-meta">
            <span class="app-meta-label">版本</span>
            <span class="app-meta-value" :title="app.version ?? ''">
              {{ app.version ? shortVersion(app.version) : t("apps.default_off") }}
            </span>
          </div>

          <n-flex :size="6" class="app-probes" v-if="app.probes?.length">
            <span v-for="p in app.probes" :key="p.key" class="app-chip">{{ p.label }}</span>
          </n-flex>

          <div class="app-foot">
            <n-button
              size="small"
              class="app-btn"
              :class="{ 'is-tonal': app.running }"
              :type="app.running ? 'tertiary' : 'primary'"
              @click="configure(app.kind)"
            >
              {{ app.configured ? "配置" : "配置并启用" }}
            </n-button>
          </div>
        </n-card>
      </n-grid-item>
    </n-grid>

    <AppDrawer v-model:show="open" :kind="current" @saved="reload" />
  </n-flex>
</template>

<style scoped>
.apps-page {
  flex: 1;
  padding: 24px;
  gap: 16px;
}
.apps-hero {
  display: flex;
  align-items: flex-end;
  justify-content: space-between;
  gap: 24px;
  flex-wrap: wrap;
}
.apps-intro {
  max-width: 720px;
}
.apps-intro h2 {
  margin: 0 0 6px;
  font-size: 24px;
  font-weight: 600;
}
.apps-intro p {
  margin: 0;
  color: var(--m3-on-surface-variant);
  line-height: 1.6;
}
.apps-summary {
  display: grid;
  grid-template-columns: repeat(2, minmax(92px, auto)) minmax(150px, auto);
  gap: 8px;
}
.apps-metric {
  display: flex;
  flex-direction: column;
  gap: 2px;
  padding: 10px 14px;
  border-radius: 14px;
  background: var(--m3-surface-container);
}
.apps-metric span {
  color: var(--m3-on-surface-variant);
  font-size: 12px;
}
.apps-metric strong {
  font-size: 20px;
  font-weight: 500;
}
.apps-metric--wide strong {
  font-size: 14px;
  line-height: 1.5;
}
.app-card {
  min-height: 268px;
}
.app-avatar {
  font-size: 18px;
  font-weight: 600;
}
.app-title {
  display: flex;
  flex-direction: column;
  gap: 2px;
}
.app-title strong {
  font-size: 16px;
  font-weight: 600;
}
.app-title span {
  color: var(--m3-on-surface-variant);
  font-size: 12px;
}
.app-description {
  margin: 0;
  min-height: 48px;
  color: var(--m3-on-surface-variant);
  line-height: 1.6;
}
/* 状态容器：颜色只说明状态，不加描边、不做小圆点 */
.app-state-chip {
  padding: 5px 12px;
  border-radius: 999px;
  font-size: 12px;
  font-weight: 500;
  line-height: 1.2;
  background: var(--m3-surface-high);
  color: var(--m3-on-surface-variant);
}
.app-state-chip.is-live {
  background: color-mix(in srgb, var(--m3-success, #2f9e44) 16%, var(--m3-surface-lowest));
  color: color-mix(in srgb, var(--m3-success, #2f9e44) 72%, #000);
}
.app-state-chip.is-ready {
  background: color-mix(in srgb, #b26a00 16%, var(--m3-surface-lowest));
  color: #7a4a00;
}
.app-state-chip.is-partial {
  background: var(--m3-surface-highest);
}
.app-meta {
  display: flex;
  align-items: baseline;
  gap: 8px;
}
.app-meta-label {
  color: var(--m3-on-surface-variant);
  font-size: 12px;
}
.app-meta-value {
  font-size: 13px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.app-chip {
  padding: 4px 11px;
  border-radius: 999px;
  background: var(--m3-surface-container);
  color: var(--m3-on-surface-variant);
  font-size: 12px;
  line-height: 1.2;
}
.app-probes {
  flex-wrap: wrap;
}
.app-foot {
  margin-top: auto;
}
/* 运行中的应用是「进去看」，用色调按钮；未运行才是主操作 */
.app-btn {
  border-radius: 12px;
}
.app-btn.is-tonal {
  background: var(--m3-secondary-container);
  color: var(--m3-on-surface);
}
@media (max-width: 700px) {
  .apps-page {
    padding: 16px;
  }
  .apps-summary {
    grid-template-columns: repeat(2, minmax(0, 1fr));
    width: 100%;
  }
  .apps-metric--wide {
    grid-column: 1 / -1;
  }
}
</style>
