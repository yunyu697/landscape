<script setup lang="ts">
import { computed, ref, watch } from "vue";
import type { CertConfig } from "@landscape-router/types/api/schemas";
import type { CertParsedInfo } from "@landscape-router/types/api/schemas";
import { get_cert_info } from "@/api/cert/order";
import { useI18n } from "vue-i18n";
import { useFrontEndStore } from "@/stores/front_end_config";

const show = defineModel<boolean>("show", { required: true });

const props = defineProps<{
  cert: CertConfig | null;
}>();

const { t } = useI18n();
const frontEndStore = useFrontEndStore();
const parsed_info = ref<CertParsedInfo | null>(null);
const parsed_loading = ref(false);
const parsed_error = ref("");
const collapse_names = ref<string[]>([]);

function format_ts(ts?: number | null) {
  if (!ts || !Number.isFinite(ts) || ts <= 0) return "-";
  const date = new Date(ts * 1000);
  const year = date.getFullYear();
  if (!Number.isFinite(year) || year < 2000 || year > 2100) {
    return t("cert.cert_time_unknown");
  }
  return date.toLocaleString();
}

function mask_display(value?: string | null) {
  if (!value || value === "-") return "-";
  return frontEndStore.MASK_INFO(value);
}

function download_text_file(filename: string, content: string) {
  const blob = new Blob([content], { type: "text/plain;charset=utf-8" });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = filename;
  document.body.appendChild(a);
  a.click();
  document.body.removeChild(a);
  URL.revokeObjectURL(url);
}

function download_cert() {
  if (!props.cert) return;
  const cert = props.cert.certificate ?? "";
  const chain = props.cert.certificate_chain ?? "";
  const content = [cert.trim(), chain.trim()].filter(Boolean).join("\n\n");
  if (!content) return;
  const name = `${props.cert.name || "certificate"}.pem`;
  download_text_file(name, content);
}

function download_key() {
  if (!props.cert?.private_key) return;
  const name = `${props.cert.name || "private-key"}.key.pem`;
  download_text_file(name, props.cert.private_key);
}

const status_key = computed(() => {
  if (!props.cert?.status) return "-";
  return t(`cert.status_${props.cert.status}`);
});

const cert_type_key = computed(() => {
  const ct = props.cert?.cert_type;
  if (!ct) return "-";
  if (ct.t === "acme") return t("cert.type_acme");
  if (ct.t === "generated") return t("cert.type_generated");
  return t("cert.type_manual");
});

async function fetch_parsed_info() {
  if (!props.cert?.id) {
    parsed_info.value = null;
    parsed_error.value = "";
    return;
  }
  // Certificate not issued yet: skip fetching to avoid a misleading
  // "issuance failed: No certificate content" error. The empty state
  // (cert.no_cert_content) is shown instead.
  if (!props.cert.certificate) {
    parsed_info.value = null;
    parsed_error.value = "";
    return;
  }
  parsed_loading.value = true;
  parsed_error.value = "";
  try {
    parsed_info.value = await get_cert_info(props.cert.id);
  } catch (e: any) {
    parsed_info.value = null;
    parsed_error.value = e?.message || t("cert.cert_parse_failed");
  } finally {
    parsed_loading.value = false;
  }
}

watch(
  [show, () => props.cert?.id],
  ([visible]) => {
    if (visible) {
      fetch_parsed_info();
    }
  },
  { immediate: true },
);
</script>

<template>
  <n-modal
    v-model:show="show"
    preset="card"
    class="custom-card"
    style="width: min(960px, 92vw)"
    :title="t('cert.cert_info_title')"
    :bordered="false"
  >
    <n-empty v-if="!cert" />

    <n-flex v-else vertical :size="12">
      <div class="info-grid">
        <div class="m3-detail-cell">
          <div class="m3-detail-label">{{ t("cert.cert_name") }}</div>
          <div class="m3-detail-value">
            {{ mask_display(cert.name || "-") }}
          </div>
        </div>
        <div class="m3-detail-cell">
          <div class="m3-detail-label">{{ t("cert.cert_type") }}</div>
          <div class="m3-detail-value">{{ mask_display(cert_type_key) }}</div>
        </div>
        <div class="m3-detail-cell">
          <div class="m3-detail-label">{{ t("cert.cert_status") }}</div>
          <div class="m3-detail-value">{{ mask_display(status_key) }}</div>
        </div>
        <div class="m3-detail-cell">
          <div class="m3-detail-label">{{ t("cert.cert_issued_at") }}</div>
          <div class="m3-detail-value">
            {{ mask_display(format_ts(cert.issued_at)) }}
          </div>
        </div>
        <div class="m3-detail-cell">
          <div class="m3-detail-label">{{ t("cert.cert_expires") }}</div>
          <div class="m3-detail-value">
            {{ mask_display(format_ts(cert.expires_at)) }}
          </div>
        </div>
        <div class="m3-detail-cell">
          <div class="m3-detail-label">{{ t("cert.for_api") }}</div>
          <div class="m3-detail-value">
            {{ cert.for_api ? t("common.enable") : t("common.disable") }}
          </div>
        </div>
        <div class="m3-detail-cell">
          <div class="m3-detail-label">{{ t("cert.for_gateway") }}</div>
          <div class="m3-detail-value">
            {{ cert.for_gateway ? t("common.enable") : t("common.disable") }}
          </div>
        </div>
      </div>

      <n-card size="small">
        <template #header>{{ t("cert.cert_domains") }}</template>
        <n-flex size="small" wrap>
          <n-tag
            v-for="domain in cert.domains"
            :key="domain"
            size="small"
            bordered
          >
            {{ mask_display(domain) }}
          </n-tag>
          <span v-if="!cert.domains?.length">-</span>
        </n-flex>
      </n-card>

      <n-card size="small">
        <template #header>{{ t("cert.cert_parsed_title") }}</template>
        <template #header-extra>
          <n-flex size="small">
            <n-button
              size="small"
              secondary
              :disabled="!(cert?.certificate || cert?.certificate_chain)"
              @click="download_cert"
            >
              {{ t("cert.download_cert") }}
            </n-button>
            <n-button
              size="small"
              secondary
              :disabled="!cert?.private_key"
              @click="download_key"
            >
              {{ t("cert.download_key") }}
            </n-button>
          </n-flex>
        </template>
        <n-spin :show="parsed_loading">
          <n-alert
            v-if="parsed_error"
            type="warning"
            :show-icon="true"
            style="margin-bottom: 8px"
          >
            {{ parsed_error }}
          </n-alert>
          <div v-if="parsed_info" class="info-grid">
            <div class="m3-detail-cell">
              <div class="m3-detail-label">{{ t("cert.cert_subject") }}</div>
              <div class="m3-detail-value">
                {{ mask_display(parsed_info.subject || "-") }}
              </div>
            </div>
            <div class="m3-detail-cell">
              <div class="m3-detail-label">{{ t("cert.cert_issuer") }}</div>
              <div class="m3-detail-value">
                {{ mask_display(parsed_info.issuer || "-") }}
              </div>
            </div>
            <div class="m3-detail-cell">
              <div class="m3-detail-label">
                {{ t("cert.cert_serial_number") }}
              </div>
              <div class="m3-detail-value m3-detail-mono">
                {{ mask_display(parsed_info.serial_number || "-") }}
              </div>
            </div>
            <div class="m3-detail-cell">
              <div class="m3-detail-label">
                {{ t("cert.cert_signature_algorithm") }}
              </div>
              <div class="m3-detail-value">
                {{ mask_display(parsed_info.signature_algorithm || "-") }}
              </div>
            </div>
            <div class="m3-detail-cell">
              <div class="m3-detail-label">{{ t("cert.cert_not_before") }}</div>
              <div class="m3-detail-value">
                {{ mask_display(format_ts(parsed_info.not_before)) }}
              </div>
            </div>
            <div class="m3-detail-cell">
              <div class="m3-detail-label">{{ t("cert.cert_not_after") }}</div>
              <div class="m3-detail-value">
                {{ mask_display(format_ts(parsed_info.not_after)) }}
              </div>
            </div>
            <div class="m3-detail-cell wide">
              <div class="m3-detail-label">
                {{ t("cert.cert_fingerprint_sha256") }}
              </div>
              <div class="m3-detail-value m3-detail-mono fingerprint">
                {{ mask_display(parsed_info.fingerprint_sha256 || "-") }}
              </div>
            </div>
            <div class="m3-detail-cell wide">
              <div class="m3-detail-label">{{ t("cert.cert_san") }}</div>
              <div class="m3-detail-chips">
                <span
                  v-for="domain in parsed_info.subject_alt_names"
                  :key="domain"
                  class="m3-detail-chip"
                >
                  {{ mask_display(domain) }}
                </span>
                <span v-if="!parsed_info.subject_alt_names?.length">-</span>
              </div>
            </div>
          </div>
          <n-empty
            v-else-if="!parsed_error"
            :description="t('cert.no_cert_content')"
          />
        </n-spin>
      </n-card>

      <n-collapse v-model:expanded-names="collapse_names">
        <n-collapse-item :title="t('cert.raw_pem_title')" name="raw_pem">
          <n-flex vertical :size="8">
            <n-form-item :label="t('cert.upload_cert')">
              <n-input
                :value="cert.certificate || ''"
                type="textarea"
                :rows="6"
                readonly
                :placeholder="t('cert.no_cert_content')"
              />
            </n-form-item>

            <n-form-item :label="t('cert.upload_chain')">
              <n-input
                :value="cert.certificate_chain || ''"
                type="textarea"
                :rows="4"
                readonly
                :placeholder="t('cert.no_cert_content')"
              />
            </n-form-item>

            <n-form-item :label="t('cert.cert_private_key')">
              <n-input
                :value="cert.private_key || ''"
                type="textarea"
                :rows="6"
                readonly
                :placeholder="t('cert.no_cert_content')"
              />
            </n-form-item>
          </n-flex>
        </n-collapse-item>
      </n-collapse>

      <n-alert v-if="cert.status_message" type="warning" :show-icon="true">
        <template #header>{{ t("cert.cert_status_message") }}</template>
        {{ mask_display(cert.status_message) }}
      </n-alert>
    </n-flex>

    <template #footer>
      <n-flex justify="end">
        <n-button @click="show = false">{{ t("common.close") }}</n-button>
      </n-flex>
    </template>
  </n-modal>
</template>

<style scoped>
.info-grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(190px, 1fr));
  gap: 10px;
}

.info-grid .wide {
  grid-column: 1 / -1;
}

.fingerprint {
  font-size: 12px;
  word-break: break-all;
}
</style>
