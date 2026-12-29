import { useState, type RefObject } from "react";
import { loadPaneWidth, savePaneWidth, type PaneName } from "../settings";

/** The least width of the list, and of what is beside it, when the divider is dragged. */
const PANE_MIN = 220;
const PANE_MIN_BESIDE = 360;

/**
 * The width of the list on the left of a page (the files of the Changes page, the tree of the Files page, the files of a commit), which the user changes by dragging the divider (or with the arrow
 * keys on it) and which is kept between runs; `null` is the usual width. `root` is the whole page, `pane` the list, `name` the page (each keeps its own width).
 */
export function usePaneWidth(name: PaneName, root: RefObject<HTMLDivElement>, pane: RefObject<HTMLDivElement>) {
  const [width, setWidth] = useState<number | null>(() => loadPaneWidth(name));

  /** The list at `w` pixels, kept between what the list and what is beside it need. */
  const resize = (w: number) => {
    const room = root.current?.clientWidth ?? 0;
    const max = Math.max(PANE_MIN, room - PANE_MIN_BESIDE);
    const next = Math.round(Math.min(max, Math.max(PANE_MIN, w)));
    setWidth(next);
    return next;
  };

  /** Back to the usual width. */
  const reset = () => {
    setWidth(null);
    savePaneWidth(name, null);
  };

  const drag = (e: React.PointerEvent<HTMLDivElement>) => {
    e.preventDefault();
    const startX = e.clientX;
    const startW = pane.current?.getBoundingClientRect().width ?? PANE_MIN;
    const el = e.currentTarget;
    el.setPointerCapture(e.pointerId);
    let last = startW;
    const move = (m: PointerEvent) => {
      last = resize(startW + m.clientX - startX);
    };
    const stop = () => {
      el.removeEventListener("pointermove", move);
      el.removeEventListener("pointerup", stop);
      el.removeEventListener("pointercancel", stop);
      savePaneWidth(name, last);
    };
    el.addEventListener("pointermove", move);
    el.addEventListener("pointerup", stop);
    el.addEventListener("pointercancel", stop);
  };

  const key = (e: React.KeyboardEvent) => {
    const now = pane.current?.getBoundingClientRect().width ?? PANE_MIN;
    const step = e.shiftKey ? 120 : 24;
    if (e.key === "ArrowLeft" || e.key === "ArrowRight") {
      e.preventDefault();
      savePaneWidth(name, resize(now + (e.key === "ArrowLeft" ? -step : step)));
    } else if (e.key === "Home" || e.key === "Enter") {
      e.preventDefault();
      reset();
    }
  };

  return { width, drag, key, reset };
}
