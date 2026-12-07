import { defineStore } from "pinia";

import { list_apps, type AppSummary } from "@/api/apps";
import { orderApps } from "@/lib/apps/order";

/**
 * 应用目录：侧边栏的子菜单和「应用管理」页读的是同一份。
 *
 * 侧边栏只关心「哪些应用启用了」，但顺序要跟卡片一致，
 * 所以这里存整份 summary，排序统一交给 orderApps，别在两处各排一次。
 */

// 侧边栏挂载和页面挂载几乎同时触发 LOAD，不能让后到的那次空手而归：
// 复用在途请求，谁先来谁发，其余都等同一个结果。
let inflight: Promise<void> | null = null;

export const useAppsCatalog = defineStore("apps-catalog", {
  state: () => ({
    apps: [] as AppSummary[],
    loaded: false,
    loading: false,
  }),
  getters: {
    ordered: (state): AppSummary[] => orderApps(state.apps),
    /** 侧边栏要挂的应用，顺序与卡片一致 */
    enabledKinds(): string[] {
      return this.ordered.filter((a) => a.enabled).map((a) => a.kind as string);
    },
    runningCount: (state) => state.apps.filter((a) => a.running).length,
  },
  actions: {
    async LOAD(force = false) {
      if (inflight) return inflight;
      if (this.loaded && !force) return;
      this.loading = true;
      inflight = (async () => {
        try {
          const list = await list_apps();
          // 空列表也要落下来：用户把所有应用都停用时，侧边栏应当回到只剩「应用管理」
          this.apps = Array.isArray(list) ? list : [];
          this.loaded = true;
        } catch {
          // 后端还没部署时留空，界面用自己的兜底，不在这里报错
        } finally {
          this.loading = false;
        }
      })();
      try {
        await inflight;
      } finally {
        inflight = null;
      }
    },
  },
});
