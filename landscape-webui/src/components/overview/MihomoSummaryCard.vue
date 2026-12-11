<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import { useRouter } from "vue-router";
import { useI18n } from "vue-i18n";

import { get_insight, type AppInsight } from "@/api/apps";

defineProps<{ compact?: boolean }>();

const { t } = useI18n({ useScope: "global" });
const router = useRouter();
const data = ref<AppInsight>();
let timer: ReturnType<typeof setInterval> | undefined;

const alive = computed(
  () => (data.value?.nodes ?? []).filter((n) => n.alive).length,
);
const total = computed(() => (data.value?.nodes ?? []).length);
const connections = computed(() => data.value?.totals?.connections ?? 0);

async function load() {
  try {
    data.value = await get_insight("mihomo");
  } catch {
    // 后端没有这个接口时保持空态，概览不该因此报错
  }
}

function go() {
  router.push({ name: "routes.app-mihomo", query: { tab: "insight" } });
}

onMounted(() => {
  load();
  timer = setInterval(load, 20000);
});
onBeforeUnmount(() => {
  if (timer) clearInterval(timer);
});
</script>

<template>
  <n-card>
    <template #header>
      <span>
        mihomo
        <span v-if="data" class="ov-note">
          {{
            data.active ? t("sysinfo.state_running") : t("sysinfo.exit_none")
          }}
        </span>
      </span>
    </template>

    <div v-if="data?.active" class="ov-kv">
      <div>
        <div class="k">{{ t("sysinfo.exit_node") }}</div>
        <div class="v">
          <n-ellipsis :tooltip="{ width: 420 }" class="mono">
            {{ data.selected || t("sysinfo.none_selected") }}
          </n-ellipsis>
        </div>
      </div>
      <div>
        <div class="k">{{ t("sysinfo.alive_nodes") }}</div>
        <div class="v mono">{{ alive }} / {{ total }}</div>
      </div>
      <div>
        <div class="k">{{ t("sysinfo.connections") }}</div>
        <div class="v mono">{{ connections }}</div>
      </div>
    </div>

    <p v-else class="mh-off">{{ data?.reason || t("sysinfo.exit_none") }}</p>

    <template #footer>
      <button class="mh-more" type="button" @click="go">
        {{ t("sysinfo.details") }}
      </button>
    </template>
  </n-card>
</template>

<style scoped>
.mh {
  display: flex;
  flex-direction: column;
  gap: 10px;
  flex: 1;
}
.mh-row {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: 10px;
  font-size: 13px;
  color: var(--m3-on-surface-variant);
}
.mh-row strong {
  font-size: 15px;
  font-weight: 600;
  color: var(--m3-on-surface);
  font-variant-numeric: tabular-nums;
}
.mh-strong {
  display: block;
  max-width: 62%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.mh-off {
  margin: 0;
  flex: 1;
  color: var(--m3-on-surface-variant);
  font-size: 13px;
  line-height: 1.6;
}
.mh-more {
  align-self: flex-start;
  margin-top: 10px;
  padding: 0;
  border: 0;
  background: transparent;
  color: var(--m3-primary);
  font-size: 13px;
  font-weight: 500;
  cursor: pointer;
}
</style>
