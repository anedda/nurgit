import { useCallback, useEffect, useRef, useState, type MouseEvent as ReactMouseEvent } from "react";
import type { Row } from "../api";

/** The rows picked, and the one next to which their actions are shown (above it when the selection was drawn upwards). */
export interface Picks {
  rows: ReadonlySet<number>;
  at: number;
  above: boolean;
}

const NONE: Picks = { rows: new Set(), at: -1, above: false };

/** Is some text of the row (not only its edge) in the range? A blank line counts when the range goes over it. */
function touches(range: Range, row: Element): boolean {
  if (!range.intersectsNode(row)) return false;
  if (range.comparePoint(row, 0) === 0 && range.comparePoint(row, row.childNodes.length) === 0) return true;
  return Array.from(row.querySelectorAll("code")).some((code) => {
    if (!range.intersectsNode(code)) return false;
    const part = document.createRange();
    part.selectNodeContents(code);
    if (range.compareBoundaryPoints(Range.START_TO_START, part) > 0) part.setStart(range.startContainer, range.startOffset);
    if (range.compareBoundaryPoints(Range.END_TO_END, part) < 0) part.setEnd(range.endContainer, range.endOffset);
    return part.toString() !== "";
  });
}

/**
 * Picking rows of a diff to stage them: by selecting their text with the mouse, or from their numbers (click: that row, Ctrl: one
 * more or one less, Shift: up to there). The rows are found by `data-row` (its index), and those that changed have `data-change`.
 * `token` names the comparison: with another one the numbers of the rows mean something else, and nothing is picked.
 */
export function useRowPicking(rows: Row[], token: string | null, enabled: boolean) {
  const [picks, setPicks] = useState<Picks>(NONE);
  const body = useRef<HTMLDivElement>(null);
  /** Where a Shift+click starts from. */
  const from = useRef(-1);

  const clear = useCallback(() => {
    from.current = -1;
    setPicks((p) => (p.rows.size === 0 ? p : NONE));
  }, []);
  /** Also takes away the selection of the text, which would otherwise pick again. */
  const reset = useCallback(() => {
    const sel = window.getSelection();
    if (sel?.anchorNode && body.current?.contains(sel.anchorNode)) sel.removeAllRanges();
    clear();
  }, [clear]);
  useEffect(() => reset, [token, enabled, reset]);

  useEffect(() => {
    if (!enabled) return;
    let down = false;
    let timer = 0;
    const read = () => {
      const sel = window.getSelection();
      const box = body.current;
      // Only a selection that starts in the diff: "select all" in the page is not a choice of rows.
      if (!box || !sel || sel.isCollapsed || !sel.anchorNode || !sel.focusNode || !box.contains(sel.anchorNode)) return;
      const range = sel.getRangeAt(0);
      const found = Array.from(box.querySelectorAll("[data-change]")).filter((r) => touches(range, r)).map((r) => Number(r.getAttribute("data-row")));
      if (found.length === 0) return clear();
      const above = range.startContainer === sel.focusNode && range.startOffset === sel.focusOffset;
      from.current = above ? found[found.length - 1] : found[0];
      setPicks({ rows: new Set(found), at: above ? found[0] : found[found.length - 1], above });
    };
    // While the button is down the selection changes at every move: it is read when the button goes up, once the browser is done with it.
    const press = () => (down = true);
    const release = () => {
      down = false;
      window.clearTimeout(timer);
      timer = window.setTimeout(read);
    };
    const change = () => !down && read();
    const key = (e: KeyboardEvent) => e.key === "Escape" && !e.defaultPrevented && reset();
    window.addEventListener("mousedown", press, true);
    window.addEventListener("mouseup", release, true);
    document.addEventListener("selectionchange", change);
    window.addEventListener("keydown", key);
    return () => {
      window.clearTimeout(timer);
      window.removeEventListener("mousedown", press, true);
      window.removeEventListener("mouseup", release, true);
      document.removeEventListener("selectionchange", change);
      window.removeEventListener("keydown", key);
    };
  }, [enabled, clear, reset]);

  /** One more row, or one less. */
  const toggle = (i: number) => {
    window.getSelection()?.removeAllRanges();
    from.current = i;
    setPicks((p) => {
      const next = new Set(p.rows);
      if (!next.delete(i)) next.add(i);
      return next.size === 0 ? NONE : { rows: next, at: next.has(i) ? i : Math.max(...next), above: false };
    });
  };

  const onMouseDown = (e: ReactMouseEvent) => {
    if (!enabled || e.button !== 0) return;
    const target = e.target as Element;
    if (!target.closest(".ln")) {
      // A new selection starts, or a click takes the old one away; with Shift the browser makes it longer.
      if (target.closest("code, .sign") && !e.shiftKey) clear();
      return;
    }
    e.preventDefault();
    const i = Number(target.closest("[data-row]")?.getAttribute("data-row") ?? -1);
    if (i < 0) return;
    const changed = rows[i].kind !== "equal";
    if (e.ctrlKey || e.metaKey) {
      if (changed) toggle(i);
      return;
    }
    window.getSelection()?.removeAllRanges();
    const start = e.shiftKey && from.current >= 0 ? from.current : i;
    const next: number[] = [];
    for (let k = Math.min(start, i); k <= Math.max(start, i); k++) if (rows[k].kind !== "equal") next.push(k);
    const again = !e.shiftKey && picks.rows.size === 1 && picks.rows.has(i);
    from.current = start;
    setPicks(next.length === 0 || again ? NONE : { rows: new Set(next), at: i < start ? next[0] : next[next.length - 1], above: i < start });
  };

  return { picks, body, toggle, reset, onMouseDown };
}
