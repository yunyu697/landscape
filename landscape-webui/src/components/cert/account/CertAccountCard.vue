<script setup lang="ts">
import { ref } from "vue";
import type { CertAccountConfig } from "@landscape-router/types/api/schemas";
import {
  delete_cert_account,
  register_cert_account,
  verify_cert_account,
  deactivate_cert_account_api,
} from "@/api/cert/account";
import { useFrontEndStore } from "@/stores/front_end_config";
import { useI18n } from "vue-i18n";

type Props = {
  rule: CertAccountConfig;
};

const props = defineProps<Props>();
const emit = defineEmits(["refresh"]);
const { t } = useI18n();
const frontEndStore = useFrontEndStore();

const show_edit_modal = ref(false);
const register_spin = ref(false);
const verify_spin = ref(false);
const deactivate_spin = ref(false);

function provider_label(config?: CertAccountConfig["provider_config"]) {
  if (!config) return "-";
  if (typeof config === "string") {
    if (config === "lets_encrypt") return t("cert.provider_lets_encrypt");
    return config;
  }
  if (typeof config === "object") {
    if ("zero_ssl" in config) return t("cert.provider_zero_ssl");
    const keys = Object.keys(config);
    if (keys.length > 0) return keys[0];
  }
  return "-";
}

function status_type(status?: string) {
  switch (status) {
    case "registered":
      return "success";
    case "registering":
      return "warning";
    case "error":
      return "error";
    default:
      return "default";
  }
}

function status_label(status?: string) {
  switch (status) {
    case "unregistered":
      return t("cert.status_unregistered");
    case "registering":
      return t("cert.status_registering");
    case "registered":
      return t("cert.status_registered");
    case "error":
      return t("cert.status_error");
    default:
      return status ?? "-";
  }
}

async function del() {
  if (props.rule.id) {
    await delete_cert_account(props.rule.id);
    emit("refresh");
  }
}

async function register() {
  if (!props.rule.id) return;
  try {
    register_spin.value = true;
    await register_cert_account(props.rule.id);
    emit("refresh");
  } finally {
    register_spin.value = false;
  }
}

async function verify() {
  if (!props.rule.id) return;
  try {
    verify_spin.value = true;
    await verify_cert_account(props.rule.id);
    emit("refresh");
  } finally {
    verify_spin.value = false;
  }
}

async function deactivate() {
  if (!props.rule.id) return;
  try {
    deactivate_spin.value = true;
    await deactivate_cert_account_api(props.rule.id);
    emit("refresh");
  } finally {
    deactivate_spin.value = false;
  }
}
</script>

<template>
  <n-card
    size="small"
    class="m3-detail-card"
    content-style="display: flex; flex-direction: column; gap: 14px; flex: 1; min-height: 0;"
  >
    <template #header>
      <n-ellipsis>{{ frontEndStore.MASK_INFO(rule.name) }}</n-ellipsis>
    </template>

    <div
      class="m3-detail-summary"
      style="grid-template-columns: repeat(2, minmax(0, 1fr))"
    >
      <div class="m3-detail-cell">
        <div class="m3-detail-label">{{ t("cert.account_status") }}</div>
        <n-tag size="small" :bordered="false" :type="status_type(rule.status)">
          {{ status_label(rule.status) }}
        </n-tag>
      </div>
      <div class="m3-detail-cell">
        <div class="m3-detail-label">{{ t("cert.account_staging") }}</div>
        <n-tag
          size="small"
          :bordered="false"
          :type="rule.use_staging ? 'warning' : 'default'"
        >
          {{ rule.use_staging ? t("common.enable") : t("common.disable") }}
        </n-tag>
      </div>
    </div>

    <div class="m3-detail-row">
      <div class="m3-detail-label">{{ t("cert.account_provider") }}</div>
      <div class="m3-detail-value">
        {{ provider_label(rule.provider_config) }}
      </div>
    </div>

    <div class="m3-detail-row">
      <div class="m3-detail-label">{{ t("cert.account_email") }}</div>
      <div class="m3-detail-value m3-detail-mono">
        {{ frontEndStore.MASK_INFO(rule.email) }}
      </div>
    </div>

    <template #header-extra>
      <n-flex>
        <n-button
          v-if="rule.status === 'unregistered' || rule.status === 'error'"
          size="small"
          type="success"
          secondary
          :loading="register_spin"
          @click="register()"
        >
          {{ t("cert.action_register") }}
        </n-button>
        <n-button
          v-if="rule.status === 'registered'"
          size="small"
          type="info"
          secondary
          :loading="verify_spin"
          @click="verify()"
        >
          {{ t("cert.action_verify") }}
        </n-button>
        <n-popconfirm
          v-if="rule.status === 'registered'"
          @positive-click="deactivate()"
        >
          <template #trigger>
            <n-button
              size="small"
              type="warning"
              secondary
              :loading="deactivate_spin"
            >
              {{ t("cert.action_deactivate") }}
            </n-button>
          </template>
          {{ t("cert.confirm_deactivate") }}
        </n-popconfirm>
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
            <n-button size="small" type="error" secondary>
              {{ t("common.delete") }}
            </n-button>
          </template>
          {{ t("common.confirm_delete") }}
        </n-popconfirm>
      </n-flex>
    </template>
  </n-card>

  <CertAccountEditModal
    @refresh="emit('refresh')"
    :rule_id="rule.id ?? null"
    v-model:show="show_edit_modal"
  />
</template>

<style scoped>
@media (max-width: 600px) {
  :deep(.n-card-header) {
    flex-wrap: wrap;
    row-gap: 8px;
  }

  :deep(.n-card-header__main) {
    flex: 1 0 100%;
    width: 100%;
    min-width: 0;
  }

  :deep(.n-card-header__extra) {
    width: 100%;
    margin-left: 0;
  }

  :deep(.n-card-header__extra .n-flex) {
    flex-wrap: wrap;
    justify-content: flex-start;
  }
}
</style>
