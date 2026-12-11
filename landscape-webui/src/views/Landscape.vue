<script setup lang="ts">
import PageFresh from "@/components/layout/PageFresh.vue";
import { computed, onMounted, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { Add, ChevronDown, ChevronUp, Edit, Close } from "@vicons/carbon";

import CPUUsage from "@/components/sysinfo/CPUUsage.vue";
import MemUsage from "@/components/sysinfo/MemUsage.vue";
import DnsStatusCard from "@/components/dns/DnsStatusCard.vue";
import SystemInfo from "@/components/sysinfo/SystemInfo.vue";
import MihomoSummaryCard from "@/components/overview/MihomoSummaryCard.vue";
import OverviewStats from "@/components/overview/OverviewStats.vue";
import { get_overview_cards, save_overview_cards } from "@/api/prefs";
import { useMobileLayout } from "@/composables/useMobileLayout";

const { t } = useI18n();
const mobile = useMobileLayout();
const showDetails = ref(false);
const compact = computed(() => mobile.value && !showDetails.value);

/**
 * 概览只有一张卡片画布，卡可以增减——布局不是固定的四格。
 * 摆法以后端为准（换浏览器、换机器都一致），localStorage 只做首屏缓存，
 * 免得等接口那一下先闪一版默认布局。
 */
const CARDS = [
  { id: "system", label: "系统信息" },
  { id: "cpu", label: "CPU" },
  { id: "mem", label: "内存" },
  { id: "dns", label: "DNS" },
  { id: "mihomo", label: "mihomo" },
] as const;
type CardId = (typeof CARDS)[number]["id"];

const STORAGE_KEY = "landscape.overview.cards";
const DEFAULT_CARDS: CardId[] = ["system", "cpu", "mem", "dns", "mihomo"];

function loadCards(): CardId[] {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return [...DEFAULT_CARDS];
    const list = JSON.parse(raw);
    if (!Array.isArray(list)) return [...DEFAULT_CARDS];
    const ids = list.filter((id: string) =>
      CARDS.some((c) => c.id === id),
    ) as CardId[];
    return ids.length ? ids : [...DEFAULT_CARDS];
  } catch {
    return [...DEFAULT_CARDS];
  }
}

const cards = ref<CardId[]>(loadCards());
const editing = ref(false);

/** 只认画布里真实存在的卡；不认识的 id 一律丢掉。 */
function sanitize(list: string[]): CardId[] {
  return list.filter((id) => CARDS.some((c) => c.id === id)) as CardId[];
}

let pushTimer: number | undefined;
/// 改动频繁（连点增删）时合并成一次请求，250ms 内的操作只发最后一次。
function pushCards() {
  window.clearTimeout(pushTimer);
  pushTimer = window.setTimeout(() => {
    // 存后端失败不影响这一屏：本地缓存还在，只是换设备拿不到新摆法。不打扰用户。
    save_overview_cards(cards.value).catch(() => {});
  }, 250);
}

watch(
  cards,
  (v) => {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(v));
    pushCards();
  },
  { deep: true },
);

onMounted(async () => {
  try {
    const r = await get_overview_cards();
    const remote = r?.cards ? sanitize(r.cards) : [];
    if (remote.length) {
      // 后端有记录就以它为准；watch 会把同一份再推回去，值相同，幂等。
      cards.value = remote;
      return;
    }
    // 后端还没有记录：把这台机器现在的摆法迁上去，之后别的浏览器也能拿到。
    await save_overview_cards(cards.value);
  } catch {
    // 接口不可用就退化成纯本地，不影响使用。
  }
});

const addOptions = computed(() =>
  CARDS.filter((c) => !cards.value.includes(c.id)).map((c) => ({
    key: c.id,
    label: c.label,
  })),
);

function addCard(id: CardId) {
  if (!cards.value.includes(id)) cards.value = [...cards.value, id];
}
function removeCard(id: CardId) {
  cards.value = cards.value.filter((x) => x !== id);
}
</script>

<template>
  <n-flex vertical :wrap="false" class="pg-page">
    <div class="pg-head">
      <div>
        <div class="pg-title">{{ t("routes.dashboard") }}</div>
        <div class="pg-lede">{{ t("sysinfo.overview_lede") }}</div>
      </div>
      <PageFresh />
      <span class="pg-sp" />
      <div class="pg-actions">
        <n-dropdown
          v-if="editing"
          trigger="click"
          placement="bottom-end"
          :options="addOptions"
          :disabled="!addOptions.length"
          @select="addCard"
        >
          <n-button size="small" quaternary :disabled="!addOptions.length">
            <template #icon><n-icon :component="Add" /></template>
            添加卡片
          </n-button>
        </n-dropdown>
        <n-button
          size="small"
          quaternary
          :aria-pressed="editing"
          :type="editing ? 'primary' : 'default'"
          @click="editing = !editing"
        >
          <template #icon
            ><n-icon :component="editing ? Close : Edit"
          /></template>
          {{ editing ? "完成" : "编辑卡片" }}
        </n-button>
        <n-button
          v-if="mobile"
          size="small"
          quaternary
          :aria-expanded="showDetails"
          aria-controls="overview-cards"
          @click="showDetails = !showDetails"
        >
          {{
            showDetails ? t("common.hide_details") : t("common.show_details")
          }}
          <template #icon>
            <n-icon :component="showDetails ? ChevronUp : ChevronDown" />
          </template>
        </n-button>
      </div>
    </div>

    <OverviewStats />

    <div id="overview-cards" class="ov-stack">
      <div v-for="id in cards" :key="id" class="ov-slot">
        <SystemInfo v-if="id === 'system'" :compact="compact" />
        <CPUUsage v-else-if="id === 'cpu'" :compact="compact" />
        <MemUsage v-else-if="id === 'mem'" :compact="compact" />
        <DnsStatusCard v-else-if="id === 'dns'" :compact="compact" />
        <MihomoSummaryCard v-else :compact="compact" />

        <button
          v-if="editing"
          class="card-remove"
          type="button"
          :aria-label="`移除 ${CARDS.find((c) => c.id === id)?.label}`"
          @click="removeCard(id)"
        >
          ✕
        </button>
      </div>

      <div v-if="editing && !cards.length" class="overview-empty">
        还没有卡片，点右上角「添加卡片」开始。
      </div>
    </div>
  </n-flex>
</template>

<style scoped>
/* 版面骨架（phead / stats / 竖排卡片 / kv / bar）在 hig.css 的「概览页构图」段，
 * 数值全部取自 d 档原型；这里只留这张画布自己的东西（编辑态与空态）。 */
.card-remove {
  position: absolute;
  top: 8px;
  right: 8px;
  width: 24px;
  height: 24px;
  border: 0;
  border-radius: 999px;
  background: var(--hig-subtle);
  color: var(--hig-text2);
  font-size: 12px;
  line-height: 1;
  cursor: pointer;
}
.card-remove:hover {
  background: color-mix(in srgb, var(--hig-err) 16%, var(--hig-card));
  color: var(--hig-err);
}
.overview-empty {
  padding: 40px 0;
  text-align: center;
  color: var(--hig-text3);
}
</style>
