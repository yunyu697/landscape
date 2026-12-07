/**
 * 应用顺序：英文按字母序在前，中文按拼音在后。
 *
 * 定成规则而不是手工排序，是为了以后加应用不用回头维护一份顺序表：
 * 新应用的名字一进来就落到它该在的位置，用户也按同一套直觉去找。
 */

/** 判断首字符是否属于中日韩表意文字（含假名）：这批走拼音/读音排序，排在外文之后。 */
const CJK_HEAD = /[\u3040-\u30ff\u3400-\u4dbf\u4e00-\u9fff]/;

export function startsWithCJK(name: string): boolean {
  const head = name.trim().charAt(0);
  return head !== "" && CJK_HEAD.test(head);
}

/**
 * 不修改入参，返回新数组。
 * 同组内用 `localeCompare('zh-Hans-CN')`：中文按拼音、英文按字母，数字按大小（mihomo2 在 mihomo10 之前）。
 */
export function orderApps<T extends { name: string }>(list: readonly T[]): T[] {
  return [...list].sort((a, b) => {
    const groupA = startsWithCJK(a.name) ? 1 : 0;
    const groupB = startsWithCJK(b.name) ? 1 : 0;
    if (groupA !== groupB) return groupA - groupB;
    return a.name.localeCompare(b.name, "zh-Hans-CN", {
      sensitivity: "base",
      numeric: true,
    });
  });
}
