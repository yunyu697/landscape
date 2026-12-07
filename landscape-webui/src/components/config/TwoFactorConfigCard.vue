<script setup lang="ts">
import { onMounted, ref } from "vue";
import { useMessage } from "naive-ui";
import { useI18n } from "vue-i18n";
import {
  get_totp_status,
  setup_totp,
  enable_totp,
  disable_totp,
} from "@/api/auth";
import qrcode from "@/lib/vendor/qrcode-generator";
import { api_error_text } from "@/lib/error_text";

const { t } = useI18n();
const message = useMessage();

type Mode = "idle" | "setup" | "recovery" | "disable";

const enabled = ref(false);
const loading = ref(false);
const mode = ref<Mode>("idle");
const secret = ref("");
const otpauth = ref("");
const qrSvg = ref("");
const code = ref("");
const recovery = ref<string[]>([]);
const password = ref("");
const copied = ref(false);

function error_text(e: any, fallback: string): string {
  return api_error_text(e, fallback);
}

function render_qr(uri: string) {
  const qr = qrcode(0, "M");
  qr.addData(uri);
  qr.make();
  qrSvg.value = qr.createSvgTag({ cellSize: 5, margin: 0, scalable: true });
}

async function load() {
  loading.value = true;
  try {
    const status = await get_totp_status();
    enabled.value = status.enabled;
  } catch (e: any) {
    message.error(error_text(e, t("config.totp_load_failed")));
  } finally {
    loading.value = false;
  }
}

onMounted(load);

async function start_setup() {
  if (loading.value) return;
  loading.value = true;
  try {
    const resp = await setup_totp();
    secret.value = resp.secret;
    otpauth.value = resp.otpauth_url;
    render_qr(resp.otpauth_url);
    code.value = "";
    copied.value = false;
    mode.value = "setup";
  } catch (e: any) {
    message.error(error_text(e, t("config.totp_setup_failed")));
  } finally {
    loading.value = false;
  }
}

function cancel() {
  mode.value = "idle";
  secret.value = "";
  otpauth.value = "";
  qrSvg.value = "";
  code.value = "";
  password.value = "";
  recovery.value = [];
}

async function confirm_enable() {
  const value = code.value.trim();
  if (value.length < 6 || loading.value) return;
  loading.value = true;
  try {
    const resp = await enable_totp(value);
    recovery.value = resp.recovery_codes;
    enabled.value = true;
    mode.value = "recovery";
    message.success(t("config.totp_enabled"));
  } catch (e: any) {
    message.error(error_text(e, t("config.totp_enable_failed")));
    code.value = "";
  } finally {
    loading.value = false;
  }
}

async function copy_recovery() {
  const text = recovery.value.join("\n");
  try {
    await navigator.clipboard.writeText(text);
    copied.value = true;
    message.success(t("config.totp_recovery_copied"));
  } catch {
    message.warning(t("config.totp_recovery_copy"));
  }
}

function finish_recovery() {
  cancel();
  load();
}

async function confirm_disable() {
  if (!password.value || loading.value) return;
  loading.value = true;
  try {
    await disable_totp(password.value);
    enabled.value = false;
    mode.value = "idle";
    password.value = "";
    message.success(t("config.totp_disabled"));
  } catch (e: any) {
    message.error(error_text(e, t("config.totp_disable_failed")));
  } finally {
    loading.value = false;
  }
}
</script>

<template>
  <n-card :title="t('config.totp_title')" id="totp-config">
    <n-flex vertical :size="12">
      <div class="totp-row">
        <n-tag :type="enabled ? 'success' : 'default'" size="small" round>
          {{ enabled ? t("config.totp_badge_on") : t("config.totp_badge_off") }}
        </n-tag>
        <span class="totp-desc">{{ t("config.totp_desc") }}</span>
      </div>

      <!-- 未开启 -->
      <n-flex v-if="mode === 'idle'" :size="8">
        <n-button
          v-if="!enabled"
          type="primary"
          :loading="loading"
          @click="start_setup"
        >
          {{ t("config.totp_enable") }}
        </n-button>
        <n-button
          v-else
          type="warning"
          :loading="loading"
          @click="mode = 'disable'"
        >
          {{ t("config.totp_disable") }}
        </n-button>
      </n-flex>

      <!-- 扫码 + 输码 -->
      <div v-else-if="mode === 'setup'" class="totp-setup">
        <div class="totp-setup-title">{{ t("config.totp_setup_title") }}</div>
        <div class="totp-setup-desc">{{ t("config.totp_setup_desc") }}</div>
        <div class="totp-qr" v-html="qrSvg"></div>
        <div class="totp-secret">
          <span class="totp-secret-label">{{ t("config.totp_secret") }}</span>
          <code class="totp-secret-value">{{ secret }}</code>
        </div>
        <n-flex :size="8" align="center" class="totp-confirm">
          <n-input
            v-model:value="code"
            class="totp-input"
            maxlength="6"
            :placeholder="t('config.totp_code_placeholder')"
            :input-props="{
              inputmode: 'numeric',
              autocomplete: 'one-time-code',
              'aria-label': t('config.totp_code'),
            }"
            @keyup.enter="confirm_enable"
          />
          <n-button
            type="primary"
            :loading="loading"
            :disabled="code.trim().length < 6"
            @click="confirm_enable"
          >
            {{ t("config.totp_confirm_enable") }}
          </n-button>
          <n-button quaternary :disabled="loading" @click="cancel">
            {{ t("config.totp_cancel") }}
          </n-button>
        </n-flex>
      </div>

      <!-- 恢复码，只显示一次 -->
      <div v-else-if="mode === 'recovery'" class="totp-recovery">
        <div class="totp-recovery-title">
          {{ t("config.totp_recovery_title") }}
        </div>
        <div class="totp-recovery-desc">
          {{ t("config.totp_recovery_desc") }}
        </div>
        <div class="totp-recovery-grid">
          <code v-for="item in recovery" :key="item" class="totp-recovery-item">
            {{ item }}
          </code>
        </div>
        <n-flex :size="8">
          <n-button @click="copy_recovery">
            {{
              copied
                ? t("config.totp_recovery_copied")
                : t("config.totp_recovery_copy")
            }}
          </n-button>
          <n-button type="primary" @click="finish_recovery">
            {{ t("config.totp_recovery_done") }}
          </n-button>
        </n-flex>
      </div>

      <!-- 关闭要验密码 -->
      <div v-else class="totp-disable">
        <div class="totp-setup-title">{{ t("config.totp_disable_title") }}</div>
        <div class="totp-setup-desc">{{ t("config.totp_disable_desc") }}</div>
        <n-flex :size="8" align="center">
          <n-input
            v-model:value="password"
            type="password"
            show-password-on="click"
            class="totp-password"
            :placeholder="t('config.totp_password_placeholder')"
            @keyup.enter="confirm_disable"
          />
          <n-button
            type="error"
            :loading="loading"
            :disabled="!password"
            @click="confirm_disable"
          >
            {{ t("config.totp_disable_confirm") }}
          </n-button>
          <n-button quaternary :disabled="loading" @click="cancel">
            {{ t("config.totp_cancel") }}
          </n-button>
        </n-flex>
      </div>
    </n-flex>
  </n-card>
</template>

<style scoped>
.totp-row {
  display: flex;
  align-items: flex-start;
  gap: 10px;
}
.totp-desc {
  font-size: 13px;
  line-height: 20px;
  color: var(--m3-on-surface-variant);
}
.totp-setup,
.totp-recovery,
.totp-disable {
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding: 14px;
  border-radius: 12px;
  background: var(--m3-surface-container);
  max-width: 560px;
}
.totp-setup-title {
  font-size: 14px;
  font-weight: 600;
}
.totp-setup-desc,
.totp-recovery-desc {
  font-size: 12px;
  line-height: 18px;
  color: var(--m3-on-surface-variant);
}
.totp-qr {
  width: 180px;
  height: 180px;
  padding: 8px;
  border-radius: 8px;
  background: #fff;
}
.totp-qr :deep(svg) {
  display: block;
  width: 100%;
  height: 100%;
}
.totp-secret {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 12px;
  flex-wrap: wrap;
}
.totp-secret-label {
  color: var(--m3-on-surface-variant);
}
.totp-secret-value {
  font-family: var(--m3-font-mono, ui-monospace, monospace);
  font-size: 12px;
  word-break: break-all;
  user-select: all;
}
.totp-input {
  width: 160px;
}
.totp-input :deep(input) {
  font-family: var(--m3-font-mono, ui-monospace, monospace);
  letter-spacing: 0.22em;
  text-align: center;
}
.totp-password {
  width: 240px;
}
.totp-recovery-title {
  font-size: 14px;
  font-weight: 600;
}
.totp-recovery-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 6px 16px;
  font-family: var(--m3-font-mono, ui-monospace, monospace);
  font-size: 13px;
  user-select: all;
}
.totp-recovery-item {
  padding: 4px 8px;
  border-radius: 6px;
  background: var(--m3-surface-container-high);
}
@media (max-width: 560px) {
  .totp-recovery-grid {
    grid-template-columns: minmax(0, 1fr);
  }
  .totp-input,
  .totp-password {
    width: 100%;
  }
}
</style>
