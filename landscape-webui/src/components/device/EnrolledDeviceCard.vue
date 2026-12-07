<script setup lang="ts">
import { ref, watch } from "vue";
import type { EnrolledDevice } from "@landscape-router/types/api/schemas";
import {
  delete_enrolled_device,
  validate_enrolled_device_ip,
} from "@/api/enrolled_device";
import { useFrontEndStore } from "@/stores/front_end_config";
import { useI18n } from "vue-i18n";
import { Settings, TrashCan } from "@vicons/carbon";
import EnrolledDeviceEditModal from "./EnrolledDeviceEditModal.vue";
import { computed } from "vue";
import { useEnrolledDeviceStore } from "@/stores/enrolled_device";

const enrolledDeviceStore = useEnrolledDeviceStore();

const { t } = useI18n();
const frontEndStore = useFrontEndStore();
const isValid = ref<boolean | null>(null);

const displayName = computed(() => {
  if (frontEndStore.presentation_mode && props.rule.fake_name) {
    return props.rule.fake_name;
  }
  return props.rule.name;
});

type Props = {
  rule: EnrolledDevice;
  show_action?: boolean;
};

const props = withDefaults(defineProps<Props>(), {
  show_action: true,
});

const show_edit_modal = ref(false);

async function validate() {
  if (props.rule.iface_name && props.rule.ipv4) {
    try {
      isValid.value = await validate_enrolled_device_ip(
        props.rule.iface_name,
        props.rule.ipv4,
      );
    } catch (e) {
      console.error("Async validation failed", e);
    }
  } else {
    isValid.value = true;
  }
}

watch(
  () => [props.rule.iface_name, props.rule.ipv4],
  () => {
    void validate();
  },
  { immediate: true },
);

async function del() {
  if (props.rule.id) {
    await delete_enrolled_device(props.rule.id);
    await enrolledDeviceStore.UPDATE_INFO();
  }
}
</script>

<template>
  <n-card
    size="small"
    class="m3-detail-card"
    content-style="display: flex; flex-direction: column; gap: 14px; flex: 1; min-height: 0;"
  >
    <template #header>
      <n-space align="center">
        <n-avatar round size="small" color="#18a058">
          {{ displayName.charAt(0).toUpperCase() }}
        </n-avatar>
        <n-ellipsis style="max-width: 150px">
          {{ displayName }}
        </n-ellipsis>
        <n-tag
          v-if="frontEndStore.presentation_mode && rule.fake_name"
          size="small"
          type="info"
          round
        >
          {{ t("common.private_mode") }}
        </n-tag>
        <n-tooltip v-if="isValid === false" trigger="hover">
          <template #trigger>
            <n-tag size="small" type="error" round>
              {{ t("device.invalid_status") }}
            </n-tag>
          </template>
          {{ t("device.ipv4_out_of_range", { iface: rule.iface_name }) }}
        </n-tooltip>
      </n-space>
    </template>

    <div class="m3-detail-summary device-summary">
      <div class="m3-detail-cell">
        <div class="m3-detail-label">{{ t("device.mac") }}</div>
        <div class="m3-detail-value m3-detail-mono">
          {{ frontEndStore.MASK_INFO(rule.mac) }}
        </div>
      </div>
      <div class="m3-detail-cell">
        <div class="m3-detail-label">{{ t("device.ipv4") }}</div>
        <div class="m3-detail-value m3-detail-mono">
          {{ rule.ipv4 ? frontEndStore.MASK_INFO(rule.ipv4) : "—" }}
        </div>
      </div>
    </div>

    <div class="m3-detail-row">
      <div class="m3-detail-label">{{ t("device.iface") }}</div>
      <div class="m3-detail-value">
        <n-flex v-if="rule.iface_name || rule.ipv6" align="center" :size="6">
          <span v-if="rule.iface_name" class="m3-detail-chip">{{
            rule.iface_name
          }}</span>
          <span v-if="rule.ipv6" class="m3-detail-value m3-detail-mono">
            {{ frontEndStore.MASK_INFO(rule.ipv6) }}
          </span>
        </n-flex>
        <span v-else>—</span>
      </div>
    </div>

    <div class="m3-detail-row">
      <div class="m3-detail-label">{{ t("device.tag") }}</div>
      <div v-if="rule.tag && rule.tag.length > 0" class="m3-detail-chips">
        <span v-for="tag in rule.tag" :key="tag" class="m3-detail-chip">
          {{ tag }}
        </span>
      </div>
      <div v-else class="m3-detail-value">—</div>
    </div>

    <div class="m3-detail-row">
      <div class="m3-detail-label">{{ t("device.remark") }}</div>
      <div class="m3-detail-value">{{ rule.remark || "—" }}</div>
    </div>

    <template v-if="show_action" #header-extra>
      <n-flex>
        <n-button
          size="small"
          quaternary
          circle
          type="info"
          :aria-label="t('common.edit')"
          :title="t('common.edit')"
          @click="show_edit_modal = true"
        >
          <template #icon>
            <Settings />
          </template>
        </n-button>

        <n-popconfirm @positive-click="del()">
          <template #trigger>
            <n-button
              size="small"
              quaternary
              circle
              type="error"
              :aria-label="t('common.delete')"
              :title="t('common.delete')"
            >
              <template #icon>
                <TrashCan />
              </template>
            </n-button>
          </template>
          {{ t("device.delete_confirm") }}
        </n-popconfirm>
      </n-flex>
    </template>
  </n-card>

  <EnrolledDeviceEditModal
    :rule_id="rule.id ?? null"
    v-model:show="show_edit_modal"
  />
</template>

<style scoped>
.device-summary {
  grid-template-columns: minmax(0, 1.35fr) minmax(0, 1fr);
}

@media (max-width: 600px) {
  .device-summary {
    grid-template-columns: minmax(0, 1fr);
  }
}

code {
  font-family: var(--font-mono);
  background: rgba(0, 0, 0, 0.05);
  padding: 2px 4px;
  border-radius: 4px;
}
</style>
