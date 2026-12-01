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
import bgLight from "@/assets/login/topology-light.svg";
import bgDark from "@/assets/login/topology-dark.svg";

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
    <!-- 背景：一张几何线框。圆点与细直线连成一张网，从左侧密处铺开、
         向右逐渐稀疏没入暗场，正好是这张面板在做的事——把一张网收敛到一个入口。
         矢量绘制，随主题走两套配色，缩放不糊。 -->
    <div
      class="login-bg lg-bg"
      aria-hidden="true"
      :style="{
        '--bg-light': `url(${bgLight})`,
        '--bg-dark': `url(${bgDark})`,
      }"
    ></div>

    <header class="login-chrome login-head">
      <n-flex align="center">Landscape</n-flex>
    </header>

    <main class="login-chrome login-main">
      <n-card
        class="login-card lg-card"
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
  pointer-events: none;
  background-image: var(--bg-light);
  background-size: cover;
  background-position: center;
  background-repeat: no-repeat;
}
/* 竖屏：cover 从 1.78 的横图里裁出中间一条，节点最密的左侧会跑出画面，
   所以把取景往左推，保证密集的网络结构还在可见范围内 */
@media (max-aspect-ratio: 3/4) {
  .login-bg {
    background-position: 22% center;
  }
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
</style>

<!-- 亮/暗切换的覆盖必须放在非 scoped 块里：scoped 内写
     :global(html[data-m3="dark"]) .xxx 在本项目的构建链上不会产出规则，
     暗色样式会整条失效（踩过一次，表现为深色文字压白卡看不清）。 -->
<style>
html[data-m3="dark"] .lg-bg {
  background-image: var(--bg-dark) !important;
}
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
