<script setup lang="ts">
import { useI18n } from "vue-i18n";

const { t } = useI18n();

const apps = [
  {
    id: "mihomo",
    name: "mihomo",
    initial: "M",
    color: "#6750A4",
    category: "apps.category_proxy",
    description: "apps.mihomo_desc",
    runtime: "apps.runtime_native",
  },
  {
    id: "sing-box",
    name: "sing-box",
    initial: "S",
    color: "#386A20",
    category: "apps.category_proxy",
    description: "apps.singbox_desc",
    runtime: "apps.runtime_native",
  },
  {
    id: "tailscale",
    name: "Tailscale",
    initial: "T",
    color: "#0061A4",
    category: "apps.category_mesh",
    description: "apps.tailscale_desc",
    runtime: "apps.runtime_native",
  },
];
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
          <strong>0</strong>
        </div>
        <div class="apps-metric">
          <span>{{ t("apps.running") }}</span>
          <strong>0</strong>
        </div>
        <div class="apps-metric apps-metric--wide">
          <span>{{ t("apps.default_policy") }}</span>
          <strong>{{ t("apps.all_disabled") }}</strong>
        </div>
      </div>
    </div>

    <n-alert type="warning" :show-icon="true" class="apps-note">
      {{ t("apps.runtime_note") }}
    </n-alert>

    <n-grid x-gap="12" y-gap="12" cols="1 700:2 1200:3">
      <n-grid-item
        v-for="app in apps"
        :key="app.id"
        style="display: flex"
      >
        <n-card
          class="m3-detail-card app-card"
          content-style="display: flex; flex-direction: column; gap: 14px; flex: 1;"
        >
          <template #header>
            <n-flex align="center" :size="12">
              <n-avatar
                round
                :size="38"
                :color="app.color"
                class="app-avatar"
              >
                {{ app.initial }}
              </n-avatar>
              <div class="app-title">
                <strong>{{ app.name }}</strong>
                <span>{{ t(app.category) }}</span>
              </div>
            </n-flex>
          </template>
          <template #header-extra>
            <n-tag round size="small">{{ t("apps.not_installed") }}</n-tag>
          </template>

          <p class="app-description">{{ t(app.description) }}</p>

          <div class="m3-detail-summary app-meta">
            <div class="m3-detail-cell">
              <div class="m3-detail-label">{{ t("apps.runtime") }}</div>
              <div class="m3-detail-value">{{ t(app.runtime) }}</div>
            </div>
            <div class="m3-detail-cell">
              <div class="m3-detail-label">{{ t("apps.default_policy") }}</div>
              <div class="m3-detail-value">{{ t("apps.default_off") }}</div>
            </div>
          </div>

          <div class="app-foot">{{ t("apps.planned") }}</div>
        </n-card>
      </n-grid-item>
    </n-grid>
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
.apps-note {
  border-radius: 16px;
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
.app-meta {
  grid-template-columns: repeat(2, minmax(0, 1fr));
}
.app-foot {
  color: var(--m3-on-surface-variant);
  font-size: 12px;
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
