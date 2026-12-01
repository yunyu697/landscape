import { expect, it } from "vitest";
import { orderApps, startsWithCJK } from "./order";

it("英文按字母序、中文在英文之后", () => {
  const list = [
    { name: "sing-box" },
    { name: "阿帕奇" },
    { name: "mihomo" },
    { name: "Tailscale" },
    { name: "本地缓存" },
  ];
  expect(orderApps(list).map((x) => x.name)).toEqual([
    "mihomo",
    "sing-box",
    "Tailscale",
    "阿帕奇",
    "本地缓存",
  ]);
});

it("中文按拼音而不是按编码", () => {
  // 按 Unicode 码点「张」(5F20) 会排在「阿」(963F) 前面，按拼音则相反。
  expect(startsWithCJK("阿")).toBe(true);
  const list = [{ name: "张三" }, { name: "阿明" }, { name: "李四" }];
  expect(orderApps(list).map((x) => x.name)).toEqual(["阿明", "李四", "张三"]);
});

it("数字按大小：mihomo2 在 mihomo10 之前", () => {
  const list = [{ name: "mihomo10" }, { name: "mihomo2" }];
  expect(orderApps(list).map((x) => x.name)).toEqual(["mihomo2", "mihomo10"]);
});

it("不修改入参", () => {
  const list = [{ name: "sing-box" }, { name: "mihomo" }];
  const out = orderApps(list);
  expect(list.map((x) => x.name)).toEqual(["sing-box", "mihomo"]);
  expect(out).not.toBe(list);
});
