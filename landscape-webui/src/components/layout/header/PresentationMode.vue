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
        aria-label="隐私模式"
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
      {{ t("common.switch_current") }}
      <n-button
        style="cursor: default; pointer-events: none"
        @click.stop="() => {}"
        text
        target="_blank"
        type="primary"
      >
        {{ t("common.privacy_mode") }}
      </n-button>
      <br />
      {{ t("common.privacy_mode_desc") }}
    </span>
  </n-popover>
</template>
