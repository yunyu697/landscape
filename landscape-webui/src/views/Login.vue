<script setup lang="ts">
import { ref } from "vue";
import { do_login } from "@/api/auth";
import type { LoginInfo } from "@landscape-router/types/api/schemas";
import { useRouter, useRoute } from "vue-router";
import { useMessage } from "naive-ui";

import CopyRight from "@/components/CopyRight.vue";
import { LANDSCAPE_TOKEN_KEY } from "@/lib/common";
import { useFrontEndStore } from "@/stores/front_end_config";
import { useI18n } from "vue-i18n";

const { t } = useI18n();
const login_info = ref<LoginInfo>({ username: "", password: "" });

const router = useRouter();
const route = useRoute();
const frontEndStore = useFrontEndStore();
const message = useMessage();

async function login() {
  localStorage.removeItem(LANDSCAPE_TOKEN_KEY);
  let result = await do_login(login_info.value);
  if (result.success) {
    localStorage.setItem(LANDSCAPE_TOKEN_KEY, result.token);
  }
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
</script>

<template>
  <div class="login-page">
    <!-- 背景：一组从画面外扇开的同心弧。圆心在画布之外，弧线整条贯穿全幅、不被任何
         遮罩切断（卡片自己压在上面），中间一条主色弧代表主链路，其余为中性弧。 -->
    <div class="login-bg" aria-hidden="true">
      <svg class="bg-wide" viewBox="0 0 1440 900" preserveAspectRatio="xMidYMid slice">
        <defs>
          <linearGradient id="lg-tint" x1="0" y1="0" x2="1" y2="1">
            <stop offset="0%" style="stop-color: var(--m3-primary); stop-opacity: 0.06" />
            <stop offset="52%" style="stop-color: var(--m3-primary); stop-opacity: 0" />
            <stop offset="100%" style="stop-color: var(--m3-primary); stop-opacity: 0.04" />
          </linearGradient>
        </defs>

        <rect width="1440" height="900" fill="url(#lg-tint)" />

        <g fill="none" stroke="currentColor">
          <circle cx="-160" cy="450" r="620" stroke-width="1" stroke-opacity=".14" />
          <circle cx="-160" cy="450" r="1140" stroke-width="1" stroke-opacity=".1" />
          <circle cx="-160" cy="450" r="1400" stroke-width="1" stroke-opacity=".07" />
        </g>
        <circle
          cx="-160"
          cy="450"
          r="880"
          fill="none"
          stroke="var(--m3-primary)"
          stroke-width="2"
          stroke-opacity=".22"
        />

        <circle cx="460" cy="450" r="3.5" fill="currentColor" fill-opacity=".28" />
        <circle cx="1240" cy="450" r="4" fill="var(--m3-primary)" fill-opacity=".42" />
      </svg>

      <!-- 竖屏：同一组弧改成从画面下方扇开，圆心同样落在画布外 -->
      <svg class="bg-tall" viewBox="0 0 390 844" preserveAspectRatio="xMidYMid slice">
        <defs>
          <linearGradient id="lg-tint-t" x1="0" y1="0" x2="1" y2="1">
            <stop offset="0%" style="stop-color: var(--m3-primary); stop-opacity: 0.07" />
            <stop offset="55%" style="stop-color: var(--m3-primary); stop-opacity: 0" />
            <stop offset="100%" style="stop-color: var(--m3-primary); stop-opacity: 0.05" />
          </linearGradient>
        </defs>

        <rect width="390" height="844" fill="url(#lg-tint-t)" />

        <!-- 竖屏卡片几乎满宽，弧顶必须落在卡上方/下方的空带里：
             上方一簇（圆心在画布上方外）、下方一簇（圆心在画布下方外） -->
        <g fill="none" stroke="currentColor">
          <circle cx="195" cy="-920" r="1040" stroke-width="1" stroke-opacity=".14" />
          <circle cx="195" cy="-920" r="1120" stroke-width="1" stroke-opacity=".1" />
          <circle cx="195" cy="1840" r="1140" stroke-width="1" stroke-opacity=".12" />
          <circle cx="195" cy="1840" r="1060" stroke-width="1" stroke-opacity=".09" />
        </g>
        <circle
          cx="195"
          cy="1840"
          r="1220"
          fill="none"
          stroke="var(--m3-primary)"
          stroke-width="2"
          stroke-opacity=".22"
        />
      </svg>
    </div>

    <header class="login-chrome login-head">
      <n-flex align="center">Landscape</n-flex>
    </header>

    <main class="login-chrome login-main">
      <n-card
        :title="t('common.login')"
        style="width: min(400px, calc(100vw - 32px))"
      >
        <n-form>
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
        <n-button type="primary" block strong @click="login">
          {{ t("common.login") }}
        </n-button>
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
  overflow: hidden;
  pointer-events: none;
  color: var(--m3-on-surface-variant);
}
.login-bg svg {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
}
.login-bg .bg-tall {
  display: none;
}
@media (max-aspect-ratio: 3/4) {
  .login-bg .bg-wide {
    display: none;
  }
  .login-bg .bg-tall {
    display: block;
  }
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
</style>
