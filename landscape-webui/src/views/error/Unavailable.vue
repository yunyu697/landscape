<script setup lang="ts">
import { useRouter } from "vue-router";
import StatusPage from "@/components/feedback/StatusPage.vue";

const router = useRouter();

const goBack = () => {
  const target = (history.state?.redirect as string) || "/";
  router.push(target);
};
</script>

<template>
  <StatusPage
    icon="error"
    tone="err"
    :title="$t('unavailable.unavailable_title')"
    :desc="$t('unavailable.unavailable_desc')"
  >
    <n-button @click="goBack">{{ $t("unavailable.go_back") }}</n-button>
  </StatusPage>
</template>
