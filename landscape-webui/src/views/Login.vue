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
    <!-- 背景：一张分流拓扑。主干从左侧入口进来（主色），两条支路各落到一个出口；
         右侧是网关竖线与挂在上面的设备；中间用椭圆遮罩清空，登录卡区域保持干净。 -->
    <div class="login-bg" aria-hidden="true">
      <svg class="bg-wide" viewBox="0 0 1440 900" preserveAspectRatio="xMidYMid slice">
        <defs>
          <pattern id="lg-grid" width="60" height="60" patternUnits="userSpaceOnUse">
            <path
              d="M60 0H0V60"
              fill="none"
              stroke="currentColor"
              stroke-opacity=".10"
              stroke-width="1"
            />
            <circle cx="0" cy="0" r="1.5" fill="currentColor" fill-opacity=".22" />
          </pattern>
          <radialGradient id="lg-hole" cx="50%" cy="50%" r="50%">
            <stop offset="0%" stop-color="#000" stop-opacity="1" />
            <stop offset="62%" stop-color="#000" stop-opacity=".92" />
            <stop offset="100%" stop-color="#000" stop-opacity="0" />
          </radialGradient>
          <mask id="lg-keep-center">
            <rect width="1440" height="900" fill="#fff" />
            <ellipse cx="720" cy="450" rx="520" ry="330" fill="url(#lg-hole)" />
          </mask>
        </defs>

        <rect width="1440" height="900" fill="url(#lg-grid)" mask="url(#lg-keep-center)" />

        <g
          mask="url(#lg-keep-center)"
          fill="none"
          stroke="currentColor"
          stroke-opacity=".24"
          stroke-width="1.25"
          stroke-linecap="square"
        >
          <path d="M-20 132H1460" />
          <path d="M-20 768H1460" />
          <path d="M1300 132V768" />
          <path d="M140 240H320V330" />
          <path d="M140 560H320V470" />
          <path d="M1300 220H1420" />
          <path d="M1300 680H1420" />
          <path d="M1300 450H1180V372" />
        </g>

        <g
          mask="url(#lg-keep-center)"
          fill="none"
          stroke="var(--m3-primary)"
          stroke-opacity=".30"
          stroke-width="1.75"
          stroke-linecap="square"
        >
          <path d="M-20 132H140" />
          <path d="M140 132V768" />
          <path d="M140 768H480" />
        </g>

        <g mask="url(#lg-keep-center)" fill="currentColor" fill-opacity=".26">
          <rect x="714" y="126" width="12" height="12" />
          <rect x="714" y="762" width="12" height="12" />
          <rect x="1294" y="126" width="12" height="12" />
          <rect x="1294" y="762" width="12" height="12" />
          <rect x="314" y="324" width="12" height="12" />
          <rect x="314" y="464" width="12" height="12" />
          <rect x="1174" y="366" width="12" height="12" />
        </g>
        <g mask="url(#lg-keep-center)" fill="var(--m3-primary)" fill-opacity=".50">
          <rect x="134" y="126" width="12" height="12" />
          <rect x="134" y="762" width="12" height="12" />
          <rect x="474" y="762" width="12" height="12" />
        </g>
      </svg>

      <!-- 竖屏：同一套几何语言改成纵向排布，主干从上往下走，卡区同样留空 -->
      <svg class="bg-tall" viewBox="0 0 390 844" preserveAspectRatio="xMidYMid slice">
        <defs>
          <pattern id="lg-grid-t" width="60" height="60" patternUnits="userSpaceOnUse">
            <path
              d="M60 0H0V60"
              fill="none"
              stroke="currentColor"
              stroke-opacity=".10"
              stroke-width="1"
            />
            <circle cx="0" cy="0" r="1.5" fill="currentColor" fill-opacity=".22" />
          </pattern>
          <radialGradient id="lg-hole-t" cx="50%" cy="50%" r="50%">
            <stop offset="0%" stop-color="#000" stop-opacity="1" />
            <stop offset="62%" stop-color="#000" stop-opacity=".92" />
            <stop offset="100%" stop-color="#000" stop-opacity="0" />
          </radialGradient>
          <mask id="lg-keep-center-t">
            <rect width="390" height="844" fill="#fff" />
            <ellipse cx="195" cy="422" rx="205" ry="250" fill="url(#lg-hole-t)" />
          </mask>
        </defs>

        <rect width="390" height="844" fill="url(#lg-grid-t)" mask="url(#lg-keep-center-t)" />

        <g
          mask="url(#lg-keep-center-t)"
          fill="none"
          stroke="currentColor"
          stroke-opacity=".24"
          stroke-width="1.25"
          stroke-linecap="square"
        >
          <path d="M200 110H410" />
          <path d="M300 110V196" />
          <path d="M-20 740H410" />
          <path d="M128 740V668" />
          <path d="M300 740V684" />
        </g>

        <g
          mask="url(#lg-keep-center-t)"
          fill="none"
          stroke="var(--m3-primary)"
          stroke-opacity=".30"
          stroke-width="1.75"
          stroke-linecap="square"
        >
          <path d="M-20 110H200" />
          <path d="M88 110V186" />
        </g>

        <g mask="url(#lg-keep-center-t)" fill="currentColor" fill-opacity=".26">
          <rect x="294" y="190" width="12" height="12" />
          <rect x="122" y="662" width="12" height="12" />
          <rect x="294" y="678" width="12" height="12" />
        </g>
        <g mask="url(#lg-keep-center-t)" fill="var(--m3-primary)" fill-opacity=".50">
          <rect x="82" y="180" width="12" height="12" />
          <rect x="194" y="104" width="12" height="12" />
          <rect x="-8" y="734" width="12" height="12" />
        </g>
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
