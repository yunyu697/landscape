<script setup lang="ts">
import { useFrontEndStore } from "@/stores/front_end_config";
import { VisibilityOffFilled, VisibilityRound } from "@vicons/material";
import { useI18n } from "vue-i18n";

const frontEndStore = useFrontEndStore();
const { t } = useI18n();
</script>
<template>
  <n-popover trigger="hover">
    <template #trigger>
      <n-button
        quaternary
        circle
        class="header-action"
        :class="{ 'is-on': frontEndStore.presentation_mode }"
        :aria-label="t('common.privacy_mode')"
        @click="
          frontEndStore.presentation_mode = !frontEndStore.presentation_mode
        "
      >
        <template #icon>
          <n-icon :size="20">
            <VisibilityOffFilled v-if="frontEndStore.presentation_mode" />
            <VisibilityRound v-else />
          </n-icon>
        </template>
      </n-button>
    </template>
    <span>
      {{ t("common.privacy_mode_hint") }}
    </span>
  </n-popover>
</template>
