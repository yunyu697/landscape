<script setup lang="ts">
import { create_bridge } from "@/api/network";
import { useIfaceNodeStore } from "@/stores/iface_node";
import { ref } from "vue";
import { useI18n } from "vue-i18n";

const showModal = defineModel<boolean>("show", { required: true });
const { t } = useI18n();
const ifaceNodeStore = useIfaceNodeStore();

const loading = ref(false);
const bridge_name = ref<string>("");
const error = ref("");

function validate() {
  const name = bridge_name.value.trim();
  if (!name) {
    error.value = t("common.bridge_name_required");
    return false;
  }
  if (!/^[A-Za-z0-9_-]{1,15}$/.test(name)) {
    error.value = t("common.bridge_name_invalid");
    return false;
  }
  error.value = "";
  return true;
}

async function add_bridge() {
  if (!validate()) return;
  try {
    loading.value = true;
    await create_bridge(bridge_name.value.trim());
    await ifaceNodeStore.UPDATE_INFO();
    showModal.value = false;
    bridge_name.value = "";
    error.value = "";
  } catch (e: any) {
    error.value =
      e?.response?.data?.message ||
      e?.message ||
      t("common.bridge_create_failed");
  } finally {
    loading.value = false;
  }
}
</script>

<template>
  <n-modal v-model:show="showModal">
    <n-card
      style="width: 480px"
      :title="t('common.create_bridge_device')"
      :bordered="false"
      role="dialog"
      aria-modal="true"
    >
      <n-form-item
        :label="t('common.bridge_name')"
        :validation-status="error ? 'error' : undefined"
        :feedback="error"
      >
        <n-input
          v-model:value="bridge_name"
          :placeholder="t('common.bridge_name_placeholder')"
          maxlength="15"
          show-count
          @keyup.enter="add_bridge"
        />
      </n-form-item>
      <template #footer>
        <n-flex justify="end">
          <n-button @click="showModal = false">{{
            t("common.cancel")
          }}</n-button>
          <n-button
            :loading="loading"
            :disabled="bridge_name.trim() === ''"
            type="primary"
            @click="add_bridge"
          >
            {{ t("common.create") }}
          </n-button>
        </n-flex>
      </template>
    </n-card>
  </n-modal>
</template>
