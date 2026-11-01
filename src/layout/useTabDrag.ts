import { useCallback, useEffect, useRef, useState, type PointerEvent as ReactPointerEvent } from "react";
import { DRAG_THRESHOLD, dropSlot } from "../lib/tabsModel";

/** The tab being dragged: how far it has moved, where it would land, and where the drop mark goes in the bar. */
export interface TabDrag {
  index: number;
  dx: number;
  slot: number;
  mark: number;
}

interface Press {
  index: number;
  startX: number;
  startScroll: number;
  x: number;
  started: boolean;
}

/**
 * Dragging the tabs to reorder them. The tab follows the pointer, a mark shows where it would land, and the order changes
 * only on release (`onMove`); Esc cancels. Pointer events on the window, not HTML `draggable`: that does not work
 * everywhere, and a plain click still reaches the tab.
 */
export function useTabDrag(o: { count: number; onActivate: (index: number) => void; onMove: (index: number, slot: number) => void }) {
  const barRef = useRef<HTMLDivElement>(null);
  const tabEls = useRef(new Map<number, HTMLElement>());
  const press = useRef<Press | null>(null);
  const timer = useRef<number | null>(null);
  const stop = useRef<(() => void) | null>(null);
  /** Right after a drag the click that ends it must not select the tab again. */
  const suppressClick = useRef(false);
  const [drag, setDrag] = useState<TabDrag | null>(null);
  // The functions of the last render, for the listeners on the window.
  const latest = useRef(o);
  latest.current = o;

  const geometry = (index: number, x: number) => {
    const bar = barRef.current;
    const others = Array.from({ length: latest.current.count }, (_, i) => i)
      .filter((i) => i !== index)
      .map((i) => tabEls.current.get(i))
      .filter((el): el is HTMLElement => !!el);
    const slot = dropSlot(others.map((el) => { const r = el.getBoundingClientRect(); return (r.left + r.right) / 2; }), x);
    const box = bar?.getBoundingClientRect();
    let edge = box ? box.left : 0;
    if (slot < others.length) edge = others[slot].getBoundingClientRect().left;
    else if (others.length) edge = others[others.length - 1].getBoundingClientRect().right;
    return { slot, mark: box && bar ? edge - box.left + bar.scrollLeft : 0 };
  };

  const finish = (commit: boolean) => {
    const p = press.current;
    press.current = null;
    stop.current?.();
    stop.current = null;
    if (timer.current !== null) {
      window.clearInterval(timer.current);
      timer.current = null;
    }
    if (p?.started) {
      suppressClick.current = true;
      window.setTimeout(() => { suppressClick.current = false; }, 0);
      if (commit) latest.current.onMove(p.index, geometry(p.index, p.x).slot);
    }
    setDrag(null);
  };

  const refresh = () => {
    const p = press.current;
    if (!p?.started) return;
    const scroll = barRef.current?.scrollLeft ?? 0;
    setDrag({ index: p.index, dx: p.x - p.startX + (scroll - p.startScroll), ...geometry(p.index, p.x) });
  };

  const onTabPointerDown = (e: ReactPointerEvent<HTMLElement>, index: number) => {
    // Only the primary button, and not on the × of the tab.
    if (e.button !== 0 || (e.target as HTMLElement).closest(".x")) return;
    stop.current?.();
    press.current = { index, startX: e.clientX, startScroll: barRef.current?.scrollLeft ?? 0, x: e.clientX, started: false };
    const move = (ev: PointerEvent) => {
      const p = press.current;
      if (!p) return;
      p.x = ev.clientX;
      if (!p.started) {
        if (Math.abs(ev.clientX - p.startX) < DRAG_THRESHOLD) return;
        p.started = true;
        latest.current.onActivate(p.index);
        // Near the edges the bar scrolls by itself while the button is held.
        timer.current = window.setInterval(() => {
          const cur = press.current;
          const bar = barRef.current;
          if (!cur || !bar) return;
          const r = bar.getBoundingClientRect();
          if (cur.x < r.left + 32) bar.scrollLeft -= 12;
          else if (cur.x > r.right - 32) bar.scrollLeft += 12;
          else return;
          refresh();
        }, 30);
      }
      refresh();
    };
    const up = () => finish(true);
    const cancel = () => finish(false);
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
    window.addEventListener("pointercancel", cancel);
    stop.current = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      window.removeEventListener("pointercancel", cancel);
    };
  };

  const dragging = drag !== null;
  useEffect(() => {
    if (!dragging) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") finish(false);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
    // `finish` only reads references.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [dragging]);

  // The listeners must not outlive the bar.
  useEffect(() => () => stop.current?.(), []);

  /** For the `ref` of each tab: its position is measured while dragging. */
  const registerTab = useCallback(
    (index: number) => (el: HTMLElement | null) => {
      if (el) tabEls.current.set(index, el);
      else tabEls.current.delete(index);
    },
    [],
  );

  return { barRef, drag, suppressClick, onTabPointerDown, registerTab };
}
