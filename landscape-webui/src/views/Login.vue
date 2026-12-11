<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from "vue";
import { do_login } from "@/api/auth";
import type { LoginInfo } from "@landscape-router/types/api/schemas";
import { useRouter, useRoute } from "vue-router";
import { useMessage } from "naive-ui";
import CopyRight from "@/components/CopyRight.vue";
import { LANDSCAPE_TOKEN_KEY } from "@/lib/common";
import { useFrontEndStore } from "@/stores/front_end_config";
import { useI18n } from "vue-i18n";
import { api_error_text } from "@/lib/error_text";
import { drawLoginBackdrop, stopLoginBackdrop } from "@/lib/loginBackdrop";
import { useLoginBgStore } from "@/stores/login_bg";

const { t } = useI18n();
const login_info = ref<LoginInfo>({ username: "", password: "" });

// 两步验证：密码通过后如果开了 2FA，后端只给一个 5 分钟有效的 challenge，不带 token。
const step = ref<"password" | "totp">("password");
const challenge = ref("");
const code = ref("");
const pending = ref(false);

const router = useRouter();
const route = useRoute();
const frontEndStore = useFrontEndStore();
const message = useMessage();

// 验证器丢了又没有恢复码时的自救入口。默认收起：登录页要保持干净，
// 只在用户真的被卡在这一步时才展开（这一步也是唯一会被卡住的地方）。
const showLostHelp = ref(false);

// ---- 背景 ----
// 由 canvas 逐帧绘制（lib/loginBackdrop.ts 里的 requestAnimationFrame 循环），
// 配色从 root 上的 --m3-* 现读，所以五套配色 × 亮暗都能跟着走，
// 不需要预生成 10 份静态资源。首帧主题变量可能还没挂上，paint() 会短重试几次；
// 组件卸载时 stopLoginBackdrop() 停掉循环。
const bgCanvas = ref<HTMLCanvasElement | null>(null);
const bg = useLoginBgStore();
let raf = 0;
let retry = 0;
let observer: MutationObserver | null = null;

function paint() {
  cancelAnimationFrame(raf);
  raf = requestAnimationFrame(() => {
    if (!bgCanvas.value) return;
    // 首帧时主题变量可能还没挂上，短重试几次即可
    if (!drawLoginBackdrop(bgCanvas.value, bg.cfg) && retry < 4) {
      retry += 1;
      window.setTimeout(paint, 120);
    }
  });
}

onMounted(() => {
  paint();
  // 先按本地缓存画，拿到后端存的摆法再重画一次：两帧同构图，切过去不闪
  bg.load().then(() => paint());
  window.addEventListener("resize", paint);
  // 切明暗（data-theme）时重绘；applyHigVars 在同一个 watchEffect 里先写完变量
  observer = new MutationObserver(paint);
  observer.observe(document.documentElement, {
    attributes: true,
    attributeFilter: ["data-theme"],
  });
});

onBeforeUnmount(() => {
  cancelAnimationFrame(raf);
  stopLoginBackdrop();
  window.removeEventListener("resize", paint);
  observer?.disconnect();
  observer = null;
});

const codeRef = ref<any>(null);

function error_text(e: any): string {
  return api_error_text(e, t("config.totp_login_failed"));
}

async function enter(token: string) {
  localStorage.setItem(LANDSCAPE_TOKEN_KEY, token);
  frontEndStore.INSERT_USERNAME(login_info.value.username);
  let redirect = (history.state?.redirect as string) || "/";
  if (redirect === "/login") {
    redirect = "/";
  }
  router.push({
    path: redirect,
  });
  message.success(t("config.welcome", { username: login_info.value.username }));
}

/** 第一步：账号密码。开了 2FA 时后端不回 token，只回一个 5 分钟的 challenge。 */
async function login() {
  if (pending.value) return;
  pending.value = true;
  localStorage.removeItem(LANDSCAPE_TOKEN_KEY);
  try {
    const result = await do_login({
      username: login_info.value.username,
      password: login_info.value.password,
    });
    if (result?.need_totp) {
      step.value = "totp";
      challenge.value = result.challenge ?? "";
      code.value = "";
      return;
    }
    if (result?.success && result.token) {
      await enter(result.token);
    } else {
      message.error(t("config.totp_login_failed"));
    }
  } catch (e: any) {
    message.error(error_text(e));
  } finally {
    pending.value = false;
  }
}

/** 第二步：challenge + 动态码（或一张恢复码）。 */
async function verify() {
  const value = code.value.trim();
  if (!value || pending.value) return;
  pending.value = true;
  try {
    const result = await do_login({
      username: login_info.value.username,
      password: "",
      challenge: challenge.value,
      code: value,
    });
    if (result?.success && result.token) {
      await enter(result.token);
    } else {
      message.error(t("config.totp_login_failed"));
      code.value = "";
    }
  } catch (e: any) {
    message.error(error_text(e));
    code.value = "";
    // challenge 过期就只能从密码重新来一遍
    if (e?.error_id === "auth.invalid_token") {
      step.value = "password";
      challenge.value = "";
    }
  } finally {
    pending.value = false;
  }
}

function back_to_password() {
  step.value = "password";
  challenge.value = "";
  code.value = "";
  showLostHelp.value = false;
}
</script>

<template>
  <div class="login-page">
    <!-- 背景：等轴测立方体群。右密左疏，从实心块墙沿一条走廊散成雾点，远处带景深虚化。
         用 canvas 现场画而不是贴图，是因为配色必须跟着 M3 主题走：五套配色 × 亮暗，
         全部从 --m3-* 变量现取，切主题只重绘一次。 -->
    <canvas ref="bgCanvas" class="login-bg lg-bg" aria-hidden="true"></canvas>

    <header class="login-chrome login-head">
      <n-flex align="center" class="login-brand">Ostium</n-flex>
    </header>

    <main class="login-chrome login-main">
      <n-card
        class="login-card lg-card"
        :title="t('common.login')"
        style="width: min(400px, calc(100vw - 32px))"
      >
        <!-- 重置 2FA 的唯一入口：卡片右上角一个问号，只在第二步出现。
             不放任何常驻文案，点开才在输入框下方展开步骤。 -->
        <template #header-extra>
          <button
            v-if="step === 'totp'"
            type="button"
            class="totp-help-entry"
            :class="{ open: showLostHelp }"
            :aria-expanded="showLostHelp"
            aria-controls="totp-lost-help"
            :aria-label="t('config.totp_lost_title')"
            :title="t('config.totp_lost_title')"
            @click="showLostHelp = !showLostHelp"
          >
            <svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true">
              <circle
                cx="8"
                cy="8"
                r="6.6"
                fill="none"
                stroke="currentColor"
                stroke-width="1.4"
              />
              <path
                d="M6.2 6.3a1.9 1.9 0 1 1 2.55 1.78c-.42.15-.65.47-.65.9v.2"
                fill="none"
                stroke="currentColor"
                stroke-width="1.4"
                stroke-linecap="round"
              />
              <circle cx="8" cy="11.5" r="0.8" fill="currentColor" />
            </svg>
          </button>
        </template>
        <n-form
          v-if="step === 'password'"
          label-placement="top"
          :show-feedback="false"
        >
          <n-form-item-row :label="t('common.username')">
            <n-input v-model:value="login_info.username" />
          </n-form-item-row>
          <n-form-item-row :label="t('common.password')">
            <n-input
              type="password"
              show-password-on="click"
              @keyup.enter="login()"
              v-model:value="login_info.password"
            />
          </n-form-item-row>
        </n-form>
        <n-form v-else label-placement="top" :show-feedback="false">
          <n-form-item-row :label="t('config.totp_code')">
            <n-input
              ref="codeRef"
              v-model:value="code"
              class="totp-input"
              maxlength="9"
              :placeholder="t('config.totp_code_placeholder')"
              :input-props="{
                inputmode: 'numeric',
                autocomplete: 'one-time-code',
                'aria-label': t('config.totp_code'),
              }"
              @keyup.enter="verify()"
            />
          </n-form-item-row>
          <div class="totp-hint">{{ t("config.totp_login_hint") }}</div>
          <n-collapse-transition :show="showLostHelp">
            <div id="totp-lost-help" class="totp-lost">
              <p>{{ t("config.totp_lost_desc") }}</p>
              <code class="totp-lost-cmd"
                >rm -f /root/.landscape-router/totp.json</code
              >
              <p>{{ t("config.totp_lost_after") }}</p>
            </div>
          </n-collapse-transition>
        </n-form>
        <div class="login-actions">
          <n-button
            v-if="step === 'password'"
            type="primary"
            strong
            :loading="pending"
            @click="login"
          >
            {{ t("common.login") }}
          </n-button>
          <template v-else>
            <n-button
              type="primary"
              strong
              :loading="pending"
              :disabled="!code.trim()"
              @click="verify"
            >
              {{ t("config.totp_login_verify") }}
            </n-button>
            <n-button text :disabled="pending" @click="back_to_password">
              {{ t("config.totp_login_back") }}
            </n-button>
          </template>
        </div>
      </n-card>
    </main>

    <footer class="login-chrome login-foot">
      <CopyRight></CopyRight>
    </footer>
  </div>
</template>

<style scoped>
.login-page {
  position: absolute;
  inset: 0;
  display: flex;
  flex-direction: column;
  background: var(--m3-surface);
}
.login-bg {
  position: absolute;
  inset: 0;
  z-index: 0;
  pointer-events: none;
  display: block;
  width: 100%;
  height: 100%;
  /* 画布还没画上来时露出的一层底，和画布底色同一个 surface，不会闪白 */
  background: var(--m3-surface);
}

.login-card {
  overflow: hidden;
  /* 内容层用哑光卡片：圆角取定稿卡片档 14、0.5 分隔线、卡片投影，与站内其它卡片同一套 HIG 值 */
  border-radius: var(--hig-r-card) !important;
  background: var(--hig-card) !important;
  border: 0.5px solid var(--hig-separator) !important;
  box-shadow: var(--hig-shadow-card) !important;
  backdrop-filter: none;
}
.login-card :deep(.n-card-header) {
  padding: 16px 16px 8px !important;
}
.login-card :deep(.n-card-header__main) {
  font-size: 17px !important;
  line-height: 22px !important;
  font-weight: 600;
  color: var(--hig-text);
}
.login-card :deep(.n-card-content) {
  padding: 0 16px 16px !important;
}
.login-card :deep(.n-form) {
  display: flex;
  flex-direction: column;
  gap: 12px;
}
.login-card :deep(.n-form-item) {
  margin-bottom: 0;
}
.login-card :deep(.n-form-item-label) {
  font-size: 13px !important;
  line-height: 16px !important;
  color: var(--hig-text2);
}
.login-actions {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 8px;
  margin-top: 12px;
}
.login-actions :deep(.n-button) {
  min-width: 88px;
}
.login-brand {
  font-size: 13px;
  line-height: 16px;
  font-weight: 600;
  color: var(--hig-text);
}
.login-chrome {
  position: relative;
  z-index: 1;
}
.login-head {
  flex: 0 0 32px;
  height: 32px;
  padding: 0 16px;
  display: flex;
  align-items: center;
}
.login-main {
  flex: 1 1 auto;
  min-height: 0;
  display: flex;
  /* safe：展开说明后卡片比视口高时，顶部不会被裁掉（居中改为可滚动） */
  align-items: safe center;
  justify-content: center;
  padding: 16px;
  overflow-y: auto;
}
.login-foot {
  flex: 0 0 32px;
  height: 32px;
  font-size: 11px;
  color: var(--hig-text3);
}
.totp-input :deep(input) {
  font-family: var(--m3-font-mono, ui-monospace, monospace);
  font-size: 20px;
  letter-spacing: 0.28em;
  text-align: center;
  padding-left: 0.28em;
}
.totp-hint {
  margin: -4px 0 14px;
  font-size: 12px;
  line-height: 18px;
  color: var(--m3-on-surface-variant);
}

/* 右上角问号：收起态页面上只有这一个小图标，不占文案行 */
.totp-help-entry {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 24px;
  height: 24px;
  padding: 0;
  margin: -3px -4px -3px 0;
  border: 0;
  border-radius: 999px;
  background: none;
  color: var(--m3-on-surface-variant);
  cursor: pointer;
  transition:
    color 0.15s ease,
    background-color 0.15s ease;
}
.totp-help-entry:hover,
.totp-help-entry.open {
  color: var(--m3-primary);
  background: var(--m3-surface-high);
}
.totp-help-entry:focus-visible {
  outline: 2px solid var(--m3-primary);
  outline-offset: 2px;
}
.totp-lost {
  margin: -6px 0 12px;
  font-size: 12px;
  line-height: 18px;
  color: var(--m3-on-surface-variant);
}
.totp-lost p {
  margin: 0 0 6px;
}
.totp-lost p:last-child {
  margin-bottom: 0;
}
.totp-lost-cmd {
  display: block;
  margin: 0 0 6px;
  padding: 6px 8px;
  border-radius: var(--hig-r-8);
  background: var(--m3-surface-high);
  color: var(--m3-on-surface);
  font-family: var(--m3-font-mono, ui-monospace, monospace);
  font-size: 12px;
  line-height: 16px;
  white-space: nowrap;
  overflow-x: auto;
  user-select: all;
}
</style>
