<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { useThemeVars } from "naive-ui";
import { Add, ChevronDown, ChevronUp, Edit, Close } from "@vicons/carbon";

import CPUUsage from "@/components/sysinfo/CPUUsage.vue";
import MemUsage from "@/components/sysinfo/MemUsage.vue";
import DnsStatusCard from "@/components/dns/DnsStatusCard.vue";
import SystemInfo from "@/components/sysinfo/SystemInfo.vue";
import MihomoSummaryCard from "@/components/overview/MihomoSummaryCard.vue";
import { get_overview_cards, save_overview_cards } from "@/api/prefs";
import { useMobileLayout } from "@/composables/useMobileLayout";

const { t } = useI18n();
const theme = useThemeVars();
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
  <n-flex vertical :wrap="false" class="dashboard">
    <div class="section-heading">
      <h2>{{ t("routes.dashboard") }}</h2>
      <div class="head-actions">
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

    <div id="overview-cards" class="overview" :class="{ compact }">
      <div v-for="id in cards" :key="id" class="overview-slot">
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
.dashboard {
  width: 100%;
  min-width: 0;
  container-type: inline-size;
  padding: 20px;
  /* n-flex 会把 gap 写成行内样式（8px 12px），必须用 !important 才压得回定稿的 16 */
  gap: 16px !important;
}
.head-actions {
  display: flex;
  align-items: center;
  gap: 6px;
}
.section-heading {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}
.section-heading h2 {
  margin: 0;
  font-size: 24px;
  font-weight: 700;
  line-height: 1.2;
  letter-spacing: -0.2px;
}
.overview {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 16px;
}
.overview-slot {
  position: relative;
  min-width: 0;
  min-height: 280px;
  display: flex;
}
.overview-slot > * {
  flex: 1;
  min-width: 0;
}
.card-remove {
  position: absolute;
  top: 8px;
  right: 8px;
  width: 24px;
  height: 24px;
  border: 0;
  border-radius: 999px;
  background: var(--m3-surface-highest);
  color: var(--m3-on-surface-variant);
  font-size: 12px;
  line-height: 1;
  cursor: pointer;
}
.card-remove:hover {
  background: color-mix(
    in srgb,
    var(--m3-error, #b3261e) 16%,
    var(--m3-surface-lowest)
  );
  color: var(--m3-error, #b3261e);
}
.overview-empty {
  grid-column: 1 / -1;
  padding: 40px 0;
  text-align: center;
  color: var(--m3-on-surface-variant);
}
@container (min-width: 1200px) {
  .overview {
    grid-template-columns: repeat(4, minmax(0, 1fr));
  }
}
@container (max-width: 599px) {
  .overview {
    grid-template-columns: minmax(0, 1fr);
  }
}
.overview.compact {
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 0;
  border: 1px solid v-bind("theme.dividerColor");
  border-radius: 12px;
  background: v-bind("theme.cardColor");
  overflow: hidden;
}
.compact .overview-slot {
  min-height: 0;
}
.compact .overview-slot:first-child {
  grid-column: 1 / -1;
}
.compact :deep(.n-card) {
  border: none;
  border-radius: 0;
}
.compact :deep(.n-card + .n-card) {
  border-inline-start: 1px solid v-bind("theme.dividerColor");
}
.compact :deep(.n-card-header) {
  padding: 12px 12px 4px;
}
.compact :deep(.n-card-header__main) {
  font-size: 13px;
}
.compact :deep(.n-card-content) {
  padding: 0 12px 14px !important;
}
.compact :deep(.overview-value) {
  display: block;
  font-size: clamp(18px, 5.4vw, 24px);
  font-weight: 600;
  font-variant-numeric: tabular-nums;
  overflow-wrap: anywhere;
}
.compact :deep(.overview-meter) {
  height: 4px;
  margin-top: 8px;
  background: v-bind("theme.dividerColor");
  border-radius: 2px;
  overflow: hidden;
}
.compact :deep(.overview-meter span) {
  display: block;
  height: 100%;
  border-radius: inherit;
}
/* compact 是固定三列骨架，窄屏每列不到 120px：标签会逐字竖排、节点名被截成
   「vless-t...」。必须写在这条 .overview.compact 之后，靠顺序而不是特异性取胜。 */
@container (max-width: 899px) {
  .overview.compact {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
  /* 2×2 刚好装下「系统信息 + CPU + 内存 + DNS」，不再让系统信息独占一行 */
  .overview.compact > .overview-slot:first-child {
    grid-column: auto;
  }
  /* 第 5 张起是列表型应用卡，跨满整行，免得右边空出半屏 */
  .overview.compact > .overview-slot:nth-child(n + 5) {
    grid-column: 1 / -1;
  }
}
@container (max-width: 599px) {
  .overview.compact {
    grid-template-columns: minmax(0, 1fr);
  }
  .compact :deep(.n-card + .n-card) {
    border-inline-start: 0;
    border-top: 1px solid v-bind("theme.dividerColor");
  }
}
@media (max-width: 700px) {
  .dashboard {
    padding: 16px;
  }
}
</style>
