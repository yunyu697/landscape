<script setup lang="ts">
import type { LandscapeSystemInfo } from "@landscape-router/types/api/schemas";
import { get_sysinfo } from "@/api/sys";

import { onMounted, onUnmounted, ref, computed } from "vue";
import { useThemeVars } from "naive-ui";
import { useI18n } from "vue-i18n";
import { InformationFilled, Router, WarningAltFilled } from "@vicons/carbon";

import { usePreferenceStore } from "@/stores/preference";
defineProps<{ compact?: boolean }>();
const { t } = useI18n({ useScope: "global" });
const themeVars = useThemeVars();
const prefStore = usePreferenceStore();

const sysinfo = ref<LandscapeSystemInfo>({
  host_name: undefined,
  system_name: undefined,
  kernel_version: undefined,
  os_version: undefined,
  landscape_version: "",
  cpu_arch: "",
  start_at: 0,
});

const now = ref<number>(new Date().getTime());

const uptimeTimer = setInterval(() => {
  now.value = new Date().getTime();
}, 1000);
onUnmounted(() => clearInterval(uptimeTimer));

onMounted(async () => {
  sysinfo.value = await get_sysinfo();
});

const ui_version = __APP_VERSION__;

const isVersionMismatch = computed(() => {
  if (!sysinfo.value.landscape_version || !ui_version) {
    return false;
  }
  return sysinfo.value.landscape_version !== ui_version;
});

// Calculate uptime in a readable format
const uptime = computed(() => {
  if (!sysinfo.value.start_at) return "";
  const seconds = Math.floor(
    (now.value - sysinfo.value.start_at * 1000) / 1000,
  );
  const days = Math.floor(seconds / 86400);
  const hours = Math.floor((seconds % 86400) / 3600);
  const minutes = Math.floor((seconds % 3600) / 60);

  if (days > 0) {
    return `${days}d ${hours}h ${minutes}m`;
  } else if (hours > 0) {
    return `${hours}h ${minutes}m`;
  } else {
    return `${minutes}m`;
  }
});
</script>

<template>
  <div v-if="compact" class="host-summary">
    <span class="host-icon"><n-icon :component="Router" /></span>
    <div class="host-identity">
      <strong>{{ sysinfo.host_name || t("sysinfo.system") }}</strong>
      <small v-if="uptime">{{ t("sysinfo.uptime") }} · {{ uptime }}</small>
    </div>
    <slot name="details" />
  </div>
  <n-card>
    <template #header>
      <span>
        {{ t("sysinfo.system_card") }}
        <span class="ov-note">{{ t("sysinfo.system_card_note") }}</span>
      </span>
    </template>

    <div class="ov-kv">
      <div>
        <div class="k">{{ t("sysinfo.hostname") }}</div>
        <div class="v">{{ sysinfo.host_name || "--" }}</div>
      </div>
      <div>
        <div class="k">{{ t("sysinfo.system") }}</div>
        <div class="v">{{ sysinfo.system_name || "--" }}</div>
      </div>
      <div>
        <div class="k">{{ t("sysinfo.kernel") }}</div>
        <div class="v">
          <n-ellipsis :tooltip="{ width: 420 }" class="mono">
            {{ sysinfo.kernel_version || "--" }}
          </n-ellipsis>
        </div>
      </div>
      <div>
        <div class="k">{{ t("sysinfo.arch") }}</div>
        <div class="v mono">{{ sysinfo.cpu_arch || "--" }}</div>
      </div>
      <div>
        <div class="k">{{ t("sysinfo.version") }}</div>
        <div class="v">
          <n-tooltip v-if="isVersionMismatch" trigger="hover" placement="top">
            <template #trigger>
              <n-tag size="small" type="error" :bordered="false">
                {{ sysinfo.landscape_version }}
                <n-icon size="12" style="margin-left: 4px">
                  <WarningAltFilled />
                </n-icon>
              </n-tag>
            </template>
            <div style="font-weight: 600; margin-bottom: 4px">
              {{ t("sysinfo.version_mismatch") }}
            </div>
            <div>
              {{ t("sysinfo.backend") }}: {{ sysinfo.landscape_version }}
            </div>
            <div>{{ t("sysinfo.frontend") }}: {{ ui_version }}</div>
            <div style="margin-top: 8px; opacity: 0.8; font-size: 12px">
              {{ t("sysinfo.check_browser_cache") }}
            </div>
          </n-tooltip>
          <span v-else class="mono">{{
            sysinfo.landscape_version || "--"
          }}</span>
        </div>
      </div>
      <div>
        <div class="k">{{ t("sysinfo.started_at") }}</div>
        <div class="v">
          <n-time
            v-if="sysinfo.start_at"
            :time="sysinfo.start_at"
            format="yyyy-MM-dd HH:mm"
            unix
            :time-zone="prefStore.timezone"
            class="mono"
          />
          <span v-else class="mono">--</span>
          <span class="u">{{ uptime }}</span>
        </div>
      </div>
    </div>
  </n-card>
</template>

<style scoped>
.host-summary {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 16px 14px;
  border-bottom: 1px solid v-bind("themeVars.dividerColor");
}
.host-icon {
  display: grid;
  place-items: center;
  flex-shrink: 0;
  width: 42px;
  height: 42px;
  border-radius: 11px;
  color: v-bind("themeVars.primaryColor");
  background: color-mix(in srgb, currentColor 12%, transparent);
  font-size: 25px;
}
.host-identity {
  display: grid;
  gap: 1px;
  flex: 1;
  min-width: 0;
}
.host-identity strong {
  font-size: 20px;
  line-height: 1.3;
  overflow-wrap: anywhere;
}
.host-identity small {
  font-size: 12px;
  color: v-bind("themeVars.textColor2");
}

@media (max-width: 380px) {
  .host-summary {
    gap: 8px;
    padding: 12px 10px;
  }
  .host-icon {
    width: 34px;
    height: 34px;
    font-size: 21px;
  }
  .host-identity strong {
    font-size: 18px;
  }
}
.info-label {
  font-size: 12px;
  line-height: 1.2;
}

.info-value {
  font-size: 14px;
  font-weight: 500;
  line-height: 1.4;
  word-break: break-all;
}

.info-value.large {
  font-size: 18px;
  font-weight: 600;
}

.info-value.uptime {
  font-family: var(--font-mono);
  font-size: 14px;
}
</style>
