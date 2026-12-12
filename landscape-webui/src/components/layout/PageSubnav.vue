<script setup lang="ts">
import { useRoute } from "vue-router";

/** 合并页的页内视图切换：侧栏一个入口，页内用 IPv4 / IPv6、上游 / 拦截 两档。 */
const props = defineProps<{
  items: { label: string; name: string }[];
}>();

const route = useRoute();
const is_on = (name: string) => route.name === name;
</script>

<template>
  <nav class="pg-subnav" aria-label="页面视图">
    <router-link
      v-for="item in props.items"
      :key="item.name"
      :to="{ name: item.name }"
      :class="{ 'is-on': is_on(item.name) }"
    >
      {{ item.label }}
    </router-link>
  </nav>
</template>

<style scoped>
.pg-subnav {
  display: inline-flex;
  align-self: flex-start;
  align-items: center;
  gap: 2px;
  padding: 3px;
  margin-bottom: 14px;
  background: var(--hig-hover);
  border-radius: 9px;
}
.pg-subnav a {
  display: inline-flex;
  align-items: center;
  height: 28px;
  padding: 0 14px;
  border-radius: 7px;
  color: var(--hig-text2);
  font-size: 12px;
  line-height: 1;
  text-decoration: none;
  white-space: nowrap;
}
.pg-subnav a:hover {
  color: var(--hig-text);
}
.pg-subnav a.is-on {
  background: var(--hig-surface);
  color: var(--hig-text);
  font-weight: 600;
  box-shadow: 0 1px 2px rgba(15, 20, 30, 0.08);
}
</style>
