<script setup lang="ts">
import PageFresh from "@/components/layout/PageFresh.vue";
import { onMounted, onBeforeUnmount, ref } from "vue";
import { useI18n } from "vue-i18n";
import { useDockerStore } from "@/stores/status_docker";
import useDockerImgTask from "@/stores/docker_img_task";
import DockerAllContainer from "@/components/docker/DockerAllContainer.vue";
import DockerStatusCard from "@/components/docker/DockerStatusCard.vue";

const { t } = useI18n();
const dockerStore = useDockerStore();
const dockerImgTask = useDockerImgTask();
const busy = ref(false);

async function reload() {
  busy.value = true;
  try {
    await dockerStore.UPDATE_INFO();
  } finally {
    busy.value = false;
  }
}

onMounted(() => {
  dockerStore.SET_ACTIVE(true);
  dockerImgTask.SET_ACTIVE(true);
});

onBeforeUnmount(() => {
  dockerStore.SET_ACTIVE(false);
  dockerImgTask.SET_ACTIVE(false);
  dockerImgTask.DISCONNECT();
});
</script>
<template>
  <div class="pg-page">
    <div class="pg-head">
      <div>
        <h2 class="pg-title">{{ t("routes.docker") }}</h2>
        <div class="pg-lede">{{ t("docker.page_lede") }}</div>
      </div>
      <PageFresh />
      <span class="pg-sp" />
      <div class="pg-actions">
        <n-button size="small" :loading="busy" @click="reload">
          {{ t("common.refresh") }}
        </n-button>
      </div>
    </div>

    <n-flex class="docker-stack" style="flex: 1" vertical :size="16">
      <DockerStatusCard class="docker-status-card" />
      <div
        v-if="
          !dockerStore.initial_loading &&
          dockerStore.container_summarys.length === 0
        "
        class="pg-sec__empty"
      >
        <n-empty :description="t('docker.list_empty')">
          <template #extra>
            <div class="hig-empty-hint">{{ t("docker.list_empty_hint") }}</div>
          </template>
        </n-empty>
      </div>
      <n-flex v-else style="flex: 1">
        <DockerAllContainer />
      </n-flex>
    </n-flex>
  </div>
</template>

<style scoped>
/* .m3-detail-card 自带 height:100%，放在页壳里会把状态卡拉到整页高（DT-753） */
.docker-status-card {
  height: auto;
  flex: 0 0 auto;
}
</style>
