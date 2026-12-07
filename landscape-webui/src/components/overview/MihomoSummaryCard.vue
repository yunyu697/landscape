<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import { useRouter } from "vue-router";

import { get_insight, type AppInsight } from "@/api/apps";

defineProps<{ compact?: boolean }>();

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
  <n-card
    content-style="display: flex; flex-direction: column; height: 100%; padding-top: 22px;"
  >
    <template #header>
      <n-flex align="center" justify="space-between">
        <span>mihomo</span>
        <n-tag
          v-if="data"
          size="small"
          :bordered="false"
          :type="data.active ? 'success' : 'default'"
        >
          {{ data.active ? "运行中" : "未运行" }}
        </n-tag>
      </n-flex>
    </template>

    <div v-if="data?.active" class="mh">
      <div class="mh-row">
        <span>出口节点</span>
        <strong class="mh-strong" :title="data.selected ?? ''">
          {{ data.selected || "未选择" }}
        </strong>
      </div>
      <div class="mh-row">
        <span>可用节点</span>
        <strong>{{ alive }} / {{ total }}</strong>
      </div>
      <div class="mh-row">
        <span>活动连接</span>
        <strong>{{ connections }}</strong>
      </div>
    </div>

    <p v-else class="mh-off">{{ data?.reason || "mihomo 没在运行" }}</p>

    <button class="mh-more" type="button" @click="go">看详细信息</button>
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
