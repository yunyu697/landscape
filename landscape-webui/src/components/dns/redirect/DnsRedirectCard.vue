<script setup lang="ts">
import { computed, ref } from "vue";
import { delete_dns_redirect } from "@/api/dns_rule/redirect";
import type { DNSRedirectRule } from "@landscape-router/types/api/schemas";
import { useFrontEndStore } from "@/stores/front_end_config";
import { useI18n } from "vue-i18n";

const frontEndStore = useFrontEndStore();
const { t } = useI18n();
type Props = {
  rule: DNSRedirectRule;
};

const props = defineProps<Props>();
const emit = defineEmits(["refresh"]);

const show_edit_modal = ref(false);
const answerModeText = computed(() =>
  props.rule.answer_mode === "all_local_ips"
    ? t("dns.redirect_card.answer_mode_all_local_ips")
    : t("dns.redirect_card.answer_mode_static_ips"),
);
const blockMetadataQueriesText = computed(() =>
  props.rule.block_metadata_queries !== false
    ? t("dns.redirect_card.block_metadata_queries_on")
    : t("dns.redirect_card.block_metadata_queries_off"),
);
const title = computed(
  () => props.rule.name?.trim() || props.rule.remark || t("common.unnamed"),
);

async function del() {
  if (props.rule.id) {
    await delete_dns_redirect(props.rule.id);
    emit("refresh");
  }
}
</script>

<template>
  <n-card
    size="small"
    class="redirect-card"
    content-style="display: flex; flex-direction: column; gap: 14px; flex: 1; min-height: 0;"
  >
    <template #header>
      <StatusTitle :enable="rule.enable" :remark="title"></StatusTitle>
    </template>

    <div class="redirect-summary">
      <div class="summary-cell">
        <div class="cell-label">{{ t("dns.redirect_card.answer_mode") }}</div>
        <div class="cell-value">{{ answerModeText }}</div>
      </div>
      <div class="summary-cell">
        <div class="cell-label">
          {{ t("dns.redirect_card.block_metadata_queries") }}
        </div>
        <div class="cell-value">{{ blockMetadataQueriesText }}</div>
      </div>
    </div>

    <div class="redirect-field">
      <div class="field-label">{{ t("dns.redirect_card.apply_to") }}</div>
      <div class="tag-list">
        <span
          v-for="value in rule.apply_flows"
          :key="value"
          class="value-chip"
        >
          {{ value === 0 ? t("dns.redirect_card.default_flow") : value }}
        </span>
        <span v-if="rule.apply_flows.length === 0" class="field-value">
          {{ t("dns.redirect_card.all_flows") }}
        </span>
      </div>
    </div>

    <div class="redirect-field">
      <div class="field-label">{{ t("dns.redirect_card.response_info") }}</div>
      <div v-if="rule.answer_mode === 'all_local_ips'" class="field-value">
        {{ t("dns.redirect_card.response_all_local_ips") }}
      </div>
      <div v-else-if="rule.result_info.length > 0" class="tag-list">
        <span
          v-for="value in rule.result_info"
          :key="value"
          class="value-chip mono"
        >
          {{ frontEndStore.MASK_INFO(value) }}
        </span>
      </div>
      <div v-else class="field-value">
        {{ t("dns.redirect_card.response_block") }}
      </div>
    </div>

    <div class="redirect-field">
      <div class="field-label">{{ t("dns.rule_card.match_rules") }}</div>
      <div class="match-list">
        <RuleSourceExhibit
          v-for="(item, index) in rule.match_rules"
          :key="index"
          :source="item"
        >
        </RuleSourceExhibit>
      </div>
    </div>

    <div v-if="rule.name && rule.remark" class="redirect-remark">
      <div class="field-label">{{ t("common.remark") }}</div>
      <div class="field-value">{{ rule.remark }}</div>
    </div>

    <template #header-extra>
      <n-flex>
        <n-button
          size="small"
          type="warning"
          secondary
          @click="show_edit_modal = true"
        >
          {{ t("common.edit") }}
        </n-button>

        <n-popconfirm @positive-click="del()">
          <template #trigger>
            <n-button size="small" type="error" secondary @click="">
              {{ t("common.delete") }}
            </n-button>
          </template>
          {{ t("common.confirm_delete") }}
        </n-popconfirm>
      </n-flex>
    </template>
  </n-card>
  <DnsRedirectEditModal
    @refresh="emit('refresh')"
    :rule_id="rule.id"
    v-model:show="show_edit_modal"
  >
  </DnsRedirectEditModal>
</template>

<style scoped>
.redirect-card {
  flex: 1;
}

.redirect-summary {
  display: grid;
  grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
  gap: 12px;
}

.summary-cell {
  min-width: 0;
  padding: 10px 12px;
  border-radius: 12px;
  background: var(--m3-surface-container);
}

.cell-label,
.field-label {
  margin-bottom: 4px;
  color: var(--n-text-color-3);
  font-size: 12px;
}

.cell-value {
  font-size: 18px;
  font-weight: 500;
  line-height: 1.2;
}

.field-value {
  font-size: 14px;
  line-height: 1.5;
  overflow-wrap: anywhere;
}

.tag-list {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}

.value-chip {
  padding: 4px 10px;
  border-radius: 10px;
  background: var(--m3-surface-container);
  font-size: 13px;
}

.mono {
  font-family: var(--font-mono);
}

.match-list {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  max-height: 120px;
  overflow-y: auto;
}

.redirect-remark {
  margin-top: auto;
  padding-top: 2px;
}
</style>
