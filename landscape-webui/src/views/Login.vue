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
  // 切主题（data-m3 / data-m3-scheme）时重绘；applyM3Vars 在同一个 watchEffect 里先写完变量
  observer = new MutationObserver(paint);
  observer.observe(document.documentElement, {
    attributes: true,
    attributeFilter: ["data-m3", "data-m3-scheme"],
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
}
</script>

<template>
  <div class="login-page">
    <!-- 背景：等轴测立方体群。右密左疏，从实心块墙沿一条走廊散成雾点，远处带景深虚化。
         用 canvas 现场画而不是贴图，是因为配色必须跟着 M3 主题走：五套配色 × 亮暗，
         全部从 --m3-* 变量现取，切主题只重绘一次。 -->
    <canvas ref="bgCanvas" class="login-bg lg-bg" aria-hidden="true"></canvas>

    <header class="login-chrome login-head">
      <n-flex align="center">Landscape</n-flex>
    </header>

    <main class="login-chrome login-main">
      <n-card
        class="login-card lg-card"
        :title="t('common.login')"
        style="width: min(400px, calc(100vw - 32px))"
      >
        <n-form v-if="step === 'password'">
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
        <n-form v-else>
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
        </n-form>
        <n-button
          v-if="step === 'password'"
          type="primary"
          block
          strong
          :loading="pending"
          @click="login"
        >
          {{ t("common.login") }}
        </n-button>
        <n-flex v-else vertical :size="4">
          <n-button
            type="primary"
            block
            strong
            :loading="pending"
            :disabled="!code.trim()"
            @click="verify"
          >
            {{ t("config.totp_login_verify") }}
          </n-button>
          <n-button text block :disabled="pending" @click="back_to_password">
            {{ t("config.totp_login_back") }}
          </n-button>
        </n-flex>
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
  border-radius: 18px !important;
  backdrop-filter: blur(14px);
}
.login-chrome {
  position: relative;
  z-index: 1;
}
.login-head {
  flex: 0 0 24px;
  height: 24px;
  padding: 0 10px;
  display: flex;
  align-items: center;
}
.login-main {
  flex: 1 1 auto;
  min-height: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 16px;
}
.login-foot {
  flex: 0 0 24px;
  height: 24px;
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
</style>

<!-- 亮/暗切换的覆盖必须放在非 scoped 块里：scoped 内写
     :global(html[data-m3="dark"]) .xxx 在本项目的构建链上不会产出规则，
     暗色样式会整条失效（踩过一次，表现为深色文字压白卡看不清）。 -->
<style>
.lg-card {
  background-color: rgba(255, 255, 255, 0.86) !important;
  border: 1px solid rgba(255, 255, 255, 0.72);
  box-shadow:
    inset 0 1px 0 rgba(255, 255, 255, 0.9),
    0 2px 6px rgba(20, 40, 60, 0.06),
    0 18px 48px rgba(20, 40, 60, 0.1) !important;
}
html[data-m3="dark"] .lg-card {
  background-color: rgba(20, 24, 30, 0.72) !important;
  border: 1px solid rgba(255, 255, 255, 0.08);
  box-shadow:
    inset 0 1px 0 rgba(255, 255, 255, 0.06),
    0 2px 6px rgba(0, 0, 0, 0.4),
    0 18px 48px rgba(0, 0, 0, 0.45) !important;
}
</style>
