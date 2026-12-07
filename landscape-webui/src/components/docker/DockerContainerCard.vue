<script setup lang="ts">
import { computed, ref } from "vue";

import {
  remove_container,
  start_container,
  stop_container,
} from "@/api/docker";
import {
  DockerContainerSummary,
  DockerBtnShow,
  LAND_REDIRECT_ID_KEY,
} from "@/lib/docker";
import { useDockerStore } from "@/stores/status_docker";
import { useFrontEndStore } from "@/stores/front_end_config";
import { mask_string } from "@/lib/common";
import { usePreferenceStore } from "@/stores/preference";
import { useI18n } from "vue-i18n";
const prefStore = usePreferenceStore();

const frontEndStore = useFrontEndStore();
const { t } = useI18n();
const props = defineProps<{
  container: DockerContainerSummary;
}>();

const dockerStore = useDockerStore();

const title = computed(() => {
  let t = undefined;
  if (props.container.Names != undefined && props.container.Names.length > 0) {
    t = props.container.Names[0].replace(/^\/+/, "");
  }
  return t;
});

const time = computed(() => {
  let t = undefined;
  if (props.container.Created != undefined) {
    t = props.container.Created * 1000;
  }
  return t;
});

const show_btn = computed(() => new DockerBtnShow(props.container.State));
const start_spin = ref(false);
async function start() {
  if (title.value) {
    try {
      start_spin.value = true;
      await start_container(title.value);
      await dockerStore.UPDATE_INFO();
    } finally {
      start_spin.value = false;
    }
  }
}

const stop_spin = ref(false);
const show_stop_popconfirm = ref(false);
async function stop() {
  show_stop_popconfirm.value = false;
  if (title.value) {
    try {
      stop_spin.value = true;
      await stop_container(title.value);
    } catch (e) {
    } finally {
      stop_spin.value = false;
      await dockerStore.UPDATE_INFO();
    }
  }
}

const remove_spin = ref(false);
async function remove() {
  if (title.value) {
    try {
      remove_spin.value = true;
      await remove_container(title.value);
      await dockerStore.UPDATE_INFO();
    } finally {
      remove_spin.value = false;
    }
  }
}

const state_label = computed(() => {
  const raw = (props.container.State || "").toLowerCase();
  const known = [
    "running",
    "exited",
    "created",
    "restarting",
    "paused",
    "dead",
  ];
  return t(
    `docker.docker_container.state_${known.includes(raw) ? raw : "unknown"}`,
  );
});

const state_type = computed(() => {
  switch ((props.container.State || "").toLowerCase()) {
    case "running":
      return "success";
    case "restarting":
      return "info";
    case "paused":
      return "warning";
    case "dead":
      return "error";
    default:
      return "default";
  }
});

const tags = computed(() => {
  let other = [];
  let ld_tag = [];
  if (props.container.Labels !== undefined && props.container.Labels.size > 0) {
    for (const tags of props.container.Labels) {
      if (tags[0] === LAND_REDIRECT_ID_KEY) {
        ld_tag.push(tags);
      } else {
        other.push(tags);
      }
    }
  }

  return [ld_tag, other];
});
</script>
<template>
  <n-card
    class="m3-detail-card docker-container-exhibit-card"
    size="small"
    content-style="display: flex; flex-direction: column; gap: 14px; flex: 1; min-height: 0;"
  >
    <template #header>
      <!-- <n-marquee :speed="13">
        {{ title }}
      </n-marquee> -->
      <n-ellipsis>
        {{ frontEndStore.MASK_INFO(title) }}
      </n-ellipsis>
    </template>
    <template #header-extra>
      <n-flex>
        <n-button
          :loading="start_spin"
          secondary
          size="small"
          @click="start"
          type="success"
          :disabled="!show_btn.start"
        >
          {{ t("docker.docker_container.start") }}
        </n-button>
        <n-popconfirm
          v-model:show="show_stop_popconfirm"
          @positive-click="stop"
        >
          <template #trigger>
            <n-button
              :loading="stop_spin"
              secondary
              size="small"
              @click="show_stop_popconfirm = true"
              type="warning"
              :disabled="!show_btn.stop"
            >
              {{ t("docker.docker_container.stop") }}
            </n-button>
          </template>
          {{ t("common.confirm_stop") }}
        </n-popconfirm>

        <n-popconfirm @positive-click="remove">
          <template #trigger>
            <n-button
              :loading="remove_spin"
              secondary
              size="small"
              type="error"
              :disabled="!show_btn.remove"
            >
              {{ t("docker.docker_container.remove") }}
            </n-button>
          </template>
          {{ t("common.confirm_delete") }}
        </n-popconfirm>
      </n-flex>
    </template>

    <div
      class="m3-detail-summary"
      style="grid-template-columns: repeat(2, minmax(0, 1fr))"
    >
      <div class="m3-detail-cell">
        <div class="m3-detail-label">{{ t("common.status") }}</div>
        <n-tag size="small" :bordered="false" :type="state_type">
          {{ state_label }}
        </n-tag>
      </div>
      <div class="m3-detail-cell">
        <div class="m3-detail-label">{{ t("common.created_at") }}</div>
        <div class="m3-detail-value">
          <n-time
            v-if="time !== undefined"
            :time="time"
            :time-zone="prefStore.timezone"
          />
          <span v-else>N/A</span>
        </div>
      </div>
    </div>

    <div class="m3-detail-row">
      <div class="m3-detail-label">{{ t("common.image") }}</div>
      <div class="m3-detail-value m3-detail-mono docker-image-ref">
        {{ frontEndStore.MASK_INFO(props.container.Image) }}
      </div>
    </div>

    <!-- {{ props.container }} -->

    <template #action>
      <n-flex justify="space-between">
        <n-flex>
          <span v-if="tags[0].length == 0"> {{ "" }}</span>
          <n-tag v-else v-for="tag in tags[0]" :bordered="false">
            {{ `${tag[0]}` }}
          </n-tag>
        </n-flex>

        <n-flex>
          <n-button text v-if="tags[1].length == 0">
            {{ t("docker.docker_container.no_other_tags") }}
          </n-button>
          <n-tooltip v-else trigger="hover">
            <template #trigger>
              <n-button text>
                {{ t("docker.docker_container.other_tags") }}
              </n-button>
            </template>
            <n-flex>
              <n-tag v-for="tag in tags[1]" :bordered="false">
                {{ `${tag[0]}: ${tag[1]}` }}
              </n-tag>
            </n-flex>
          </n-tooltip>
        </n-flex>
      </n-flex>
    </template>
  </n-card>
</template>
<style scoped>
.docker-container-exhibit-card {
  flex: 1;
}

.docker-image-ref {
  font-size: 12px;
  overflow-wrap: anywhere;
}
</style>
