<script setup lang="ts">
import { useRouter } from "vue-router";
import StatusPage from "@/components/feedback/StatusPage.vue";

const router = useRouter();

const goHome = () => {
  router.push("/");
};
</script>

<template>
  <StatusPage
    icon="not-found"
    tone="warn"
    :title="$t('not_found.not_found_title')"
    :desc="$t('not_found.not_found_desc')"
  >
    <n-button @click="goHome">{{ $t("not_found.back_home") }}</n-button>
  </StatusPage>
</template>
