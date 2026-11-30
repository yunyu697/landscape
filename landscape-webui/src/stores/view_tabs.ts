import { defineStore } from "pinia";

export interface ViewTab {
  name: string;
  added: boolean;
}

/** Tabs that live inside the System Overview workspace. */
export const useViewTabsStore = defineStore("view_tabs", {
  state: () => ({
    tabs: [{ name: "routes.dashboard", added: false }] as ViewTab[],
  }),
  actions: {
    addTab(name: string) {
      if (this.tabs.some((tab) => tab.name === name)) return;
      this.tabs.push({ name, added: name !== "routes.dashboard" });
    },
    removeTab(name: string) {
      if (name === "routes.dashboard") return;
      this.tabs = this.tabs.filter((tab) => tab.name !== name);
    },
  },
  persist: true,
});
