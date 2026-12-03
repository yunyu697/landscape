import { onBeforeUnmount, onMounted } from "vue";

/**
 * 横向滚动提示（LS-35）。
 *
 * naive-ui 的横向滚动 rail 在当前版本里是空壳：rail 元素存在、可见，
 * 但内部只有 <!---->，既没有 thumb 元素也没有 ::before/::after，所以
 * 390 宽下能滚 566px 的表格在截图里一个滚动条像素都没有。改
 * `--n-scrollbar-color` 只是改了个没人用的变量。
 *
 * 这里直接在 rail 上自绘 thumb：只写 CSS 变量，不插入/删除任何节点，
 * 避免和 naive 的 patch 打架。滚动用 document 捕获阶段的 scroll 事件
 * （scroll 不冒泡，但捕获能收到），尺寸变化用 ResizeObserver，
 * 路由/抽屉重渲染后用 MutationObserver 兜底重扫。
 */

const RAIL = ".n-scrollbar-rail--horizontal";

function sync(container: HTMLElement) {
  const rail = container.closest(".n-scrollbar")?.querySelector<HTMLElement>(RAIL);
  if (!rail) return;
  const max = container.scrollWidth - container.clientWidth;
  if (max <= 2) {
    rail.style.setProperty("--ls-thumb-w", "0px");
    return;
  }
  const railW = rail.clientWidth || container.clientWidth;
  const w = Math.max(28, Math.round((container.clientWidth / container.scrollWidth) * railW));
  const x = Math.round((container.scrollLeft / max) * (railW - w));
  rail.style.setProperty("--ls-thumb-w", `${w}px`);
  rail.style.setProperty("--ls-thumb-x", `${x}px`);
  rail.dataset.lsThumb = "true";
}

export function useHScrollIndicator() {
  let raf = 0;
  let timer = 0;
  const ro = new ResizeObserver((entries) => {
    for (const e of entries) sync(e.target as HTMLElement);
  });

  const scan = () => {
    document.querySelectorAll<HTMLElement>(".n-scrollbar-container").forEach(sync);
  };
  const schedule = () => {
    cancelAnimationFrame(raf);
    raf = requestAnimationFrame(scan);
  };
  const scheduleSoon = () => {
    clearTimeout(timer);
    timer = window.setTimeout(() => {
      scan();
      document.querySelectorAll<HTMLElement>(".n-scrollbar-container").forEach((el) => {
        ro.observe(el);
      });
    }, 200);
  };
  const onScroll = (e: Event) => {
    const t = e.target as HTMLElement | null;
    if (t?.classList?.contains("n-scrollbar-container")) sync(t);
  };

  let mo: MutationObserver | null = null;

  onMounted(() => {
    schedule();
    document.addEventListener("scroll", onScroll, true);
    window.addEventListener("resize", schedule);
    mo = new MutationObserver(scheduleSoon);
    mo.observe(document.body, { childList: true, subtree: true });
  });

  onBeforeUnmount(() => {
    cancelAnimationFrame(raf);
    clearTimeout(timer);
    document.removeEventListener("scroll", onScroll, true);
    window.removeEventListener("resize", schedule);
    ro.disconnect();
    mo?.disconnect();
  });
}
