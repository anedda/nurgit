import { useState, type RefObject } from "react";
import { loadCommitHeight, saveCommitHeight } from "../settings";

/** The least height of the commit box, and of the lists of files above it, when the line between them is dragged. */
const BOX_MIN = 170;
const LISTS_MIN = 120;

/**
 * The height of the commit box, which the user changes by dragging the line above it (or with the arrow keys on it) and which is
 * kept between runs; `null` is what its content needs. `root` is the whole column, `box` the commit box.
 */
export function useCommitHeight(root: RefObject<HTMLDivElement>, box: RefObject<HTMLDivElement>) {
  const [height, setHeight] = useState<number | null>(loadCommitHeight);
  const now = () => box.current?.getBoundingClientRect().height ?? BOX_MIN;

  const resize = (h: number) => {
    const max = Math.max(BOX_MIN, (root.current?.clientHeight ?? 0) - LISTS_MIN);
    const next = Math.round(Math.min(max, Math.max(BOX_MIN, h)));
    setHeight(next);
    return next;
  };

  /** Back to the usual height. */
  const reset = () => {
    setHeight(null);
    saveCommitHeight(null);
  };

  const drag = (e: React.PointerEvent<HTMLDivElement>) => {
    e.preventDefault();
    const startY = e.clientY;
    const startH = now();
    const el = e.currentTarget;
    el.setPointerCapture(e.pointerId);
    // A click that does not move (the first of a double click) changes nothing.
    let last: number | null = null;
    const move = (m: PointerEvent) => {
      last = resize(startH + startY - m.clientY);
    };
    const stop = () => {
      el.removeEventListener("pointermove", move);
      el.removeEventListener("pointerup", stop);
      el.removeEventListener("pointercancel", stop);
      if (last !== null) saveCommitHeight(last);
    };
    el.addEventListener("pointermove", move);
    el.addEventListener("pointerup", stop);
    el.addEventListener("pointercancel", stop);
  };

  const key = (e: React.KeyboardEvent) => {
    const step = e.shiftKey ? 120 : 24;
    if (e.key === "ArrowUp" || e.key === "ArrowDown") {
      e.preventDefault();
      saveCommitHeight(resize(now() + (e.key === "ArrowUp" ? step : -step)));
    } else if (e.key === "Home" || e.key === "Enter") {
      e.preventDefault();
      reset();
    }
  };

  return { height, drag, key, reset };
}
