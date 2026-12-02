<script lang="ts" setup>
import { HelpFilled } from "@vicons/carbon";
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import { useThemeVars } from "naive-ui";

const { t } = useI18n();
const props = withDefaults(defineProps<{ warn?: boolean }>(), { warn: false });

const themeVars = useThemeVars();
const iconColor = computed(() =>
  props.warn ? themeVars.value.warningColor : undefined,
);
</script>
<template>
  <n-flex :size="[5, 0]" justify="center" align="center">
    <slot></slot>
    <n-popover trigger="hover">
      <template #trigger>
        <n-button text :aria-label="t('common.help')">
          <template #icon>
            <n-icon :color="iconColor"><HelpFilled /></n-icon>
          </template>
        </n-button>
      </template>
      <slot name="msg"></slot>
    </n-popover>
  </n-flex>
</template>
