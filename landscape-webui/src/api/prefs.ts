import axios from "axios";
import { applyInterceptors } from "@/api";

const prefsAxios = applyInterceptors(
  axios.create({ baseURL: "/api/v1/prefs", timeout: 15000 }),
);

/**
 * 概览卡片的摆法。后端没存过时 `cards` 为 null，前端保留自己的默认值；
 * 存过就以后端为准，换浏览器、换机器都一致。
 */
export async function get_overview_cards(): Promise<{ cards: string[] | null }> {
  return prefsAxios.get("/overview");
}

export async function save_overview_cards(cards: string[]): Promise<{ cards: string[] }> {
  return prefsAxios.put("/overview", { cards });
}
