import { useState, type RefObject } from "react";
import { loadHistorySplit, saveHistorySplit } from "../settings";

/** The least height of the list of commits, and of the panel under it, when the divider is dragged. */
const SPLIT_MIN = 120;
const SPLIT_MIN_BELOW = 160;

/**
 * The height of the list of commits, which the user changes by dragging the divider (or with the arrow keys on it) and
 * which is kept between runs; `null` is half of the view. `root` is the whole history, `list` the box of the list.
 */
export function useListSplit(root: RefObject<HTMLDivElement>, list: RefObject<HTMLDivElement>) {
  const [listH, setListH] = useState<number | null>(loadHistorySplit);

  /** The list at `height` pixels, kept between what the list and the panel below need. */
  const resizeList = (height: number) => {
    const room = (root.current?.clientHeight ?? 0) - (document.querySelector(".histbar")?.clientHeight ?? 0);
    const max = Math.max(SPLIT_MIN, room - SPLIT_MIN_BELOW);
    const next = Math.round(Math.min(max, Math.max(SPLIT_MIN, height)));
    setListH(next);
    return next;
  };

  /** Back to half of the view. */
  const reset = () => {
    setListH(null);
    saveHistorySplit(null);
  };

  const dragSplit = (e: React.PointerEvent<HTMLDivElement>) => {
    e.preventDefault();
    const startY = e.clientY;
    const startH = list.current?.getBoundingClientRect().height ?? SPLIT_MIN;
    const el = e.currentTarget;
    el.setPointerCapture(e.pointerId);
    let last = startH;
    const move = (m: PointerEvent) => {
      last = resizeList(startH + m.clientY - startY);
    };
    const stop = () => {
      el.removeEventListener("pointermove", move);
      el.removeEventListener("pointerup", stop);
      el.removeEventListener("pointercancel", stop);
      saveHistorySplit(last);
    };
    el.addEventListener("pointermove", move);
    el.addEventListener("pointerup", stop);
    el.addEventListener("pointercancel", stop);
  };

  const keySplit = (e: React.KeyboardEvent) => {
    const now = list.current?.getBoundingClientRect().height ?? SPLIT_MIN;
    const step = e.shiftKey ? 120 : 24;
    if (e.key === "ArrowUp" || e.key === "ArrowDown") {
      e.preventDefault();
      saveHistorySplit(resizeList(now + (e.key === "ArrowUp" ? -step : step)));
    } else if (e.key === "Home" || e.key === "Enter") {
      e.preventDefault();
      reset();
    }
  };

  return { listH, dragSplit, keySplit, reset };
}
