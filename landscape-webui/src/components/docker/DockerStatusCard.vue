<script setup lang="ts">
import { computed, ref } from "vue";

import { DotMark } from "@vicons/carbon";
import { useThemeVars } from "naive-ui";

import { get_service_status_color } from "@/lib/network/services";
import { useDockerStore } from "@/stores/status_docker";
import { useI18n } from "vue-i18n";

import DockerImageDrawer from "@/components/docker/image/DockerImageDrawer.vue";
import { start_docker_service, stop_docker_service } from "@/api/docker";

const dockerStatus = useDockerStore();
const themeVars = ref(useThemeVars());
const show_image_drawer = ref(false);
const { t } = useI18n();

const is_down = computed(() => {
  return (
    dockerStatus.docker_status.t == "stop" ||
    dockerStatus.docker_status.t == "failed"
  );
});

const status_text = computed(() => {
  if (dockerStatus.docker_status.t === "failed") {
    return t("docker.docker_status.failed");
  }
  if (dockerStatus.docker_status.t === "stop") {
    return t("docker.docker_status.stopped");
  }
  // 服务在跑、但拿不到容器列表（没有 docker CLI 或 socket 权限）时，不能再写「运行中」，
  // 否则同一行里「运行中」和「客户端不可用」互相打脸。
  if (dockerStatus.container_error) {
    return t("docker.docker_status.client_only");
  }
  return t("docker.docker_status.running", {
    count: dockerStatus.container_summarys.length,
  });
});

const dot_color = computed(() =>
  dockerStatus.container_error
    ? themeVars.value.warningColor
    : get_service_status_color(dockerStatus.docker_status, themeVars),
);

async function start() {
  await start_docker_service();
}
async function stop() {
  await stop_docker_service();
}
</script>
<template>
  <n-card
    class="m3-detail-card docker-status-card"
    content-style="display: flex; align-items: center; padding: 12px 20px;"
  >
    <template #header>
      <n-icon
        :color="dot_color"
        size="16"
      >
        <DotMark />
      </n-icon>
      Docker
    </template>
    <template #header-extra>
      <n-flex>
        <n-button
          :focusable="false"
          size="small"
          @click="show_image_drawer = true"
        >
          {{ t("common.image") }}
        </n-button>
        <n-button :focusable="false" size="small" @click="start" v-if="is_down">
          {{ t("common.open") }}
        </n-button>
        <n-popconfirm v-else @positive-click="stop">
          <template #trigger>
            <n-button :focusable="false" size="small" @click="">
              {{ t("common.close_listener") }}
            </n-button>
          </template>
          {{ t("common.confirm_stop") }}
        </n-popconfirm>
      </n-flex>
    </template>
    <n-spin
      :show="dockerStatus.initial_loading"
      :description="t('common.loading')"
      :content-style="{
        visibility: dockerStatus.initial_loading ? 'hidden' : 'visible',
      }"
      style="width: 100%"
    >
      <n-flex
        align="center"
        :size="10"
        style="min-height: 32px; flex-wrap: wrap"
      >
        <n-text depth="3">{{ status_text }}</n-text>
      </n-flex>
    </n-spin>
    <!-- <template #footer> #footer </template>
    <template #action> #action </template> -->
    <DockerImageDrawer v-model:show="show_image_drawer" />
  </n-card>
</template>
