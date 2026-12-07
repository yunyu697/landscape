import { defineStore } from "pinia";
import { ref } from "vue";

import { list_apps } from "@/api/apps";

/**
 * 应用运行态的轻量缓存。
 *
 * 只有一件事要判断：某个应用现在是不是真的在跑。「查看页签」的「＋」菜单要靠它
 * 决定哪些页能加（内核没起来时，信息页没有可展示的东西），所以这里不做持久化，
 * 每次菜单打开前重取一次。
 */
export const useAppsRuntimeStore = defineStore("apps_runtime", () => {
  const running = ref<Record<string, boolean>>({});
  const loading = ref(false);

  async function LOAD() {
    if (loading.value) return;
    loading.value = true;
    try {
      const list = await list_apps();
      const next: Record<string, boolean> = {};
      for (const app of list) next[app.kind] = Boolean(app.running);
      running.value = next;
    } catch {
      // 拉不到就保持上一次的结论，不把菜单清空。
    } finally {
      loading.value = false;
    }
  }

  function isRunning(kind: string): boolean {
    return Boolean(running.value[kind]);
  }

  return { running, loading, LOAD, isRunning };
});
