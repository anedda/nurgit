import type { GraphRow, GraphSegment } from "../api";

export const ROW = 26;
export const LANE = 14;
/** Colours of the lines; a row's colour number is taken modulo this. The first is the accent of the app. */
export const PALETTE = ["#3b82f6", "#22a559", "#d99a1c", "#a855f7", "#0ea5b7", "#e0457b", "#7c8794", "#84a315"];
/** The graph column never grows past this many lanes: a repository with more branches than that scrolls sideways in git too. */
export const MAX_LANES = 16;

export const laneX = (lane: number): number => LANE / 2 + 2 + lane * LANE;
export const colorOf = (n: number): string => PALETTE[n % PALETTE.length];

/** The SVG path of one segment of a row: straight if both ends are in the same column, curved if it shifts. */
export function segmentPath(seg: GraphSegment, node: number): string {
  const mid = ROW / 2;
  const nx = laneX(node);
  if (seg.top !== null && seg.bottom !== null) {
    const a = laneX(seg.top);
    const b = laneX(seg.bottom);
    if (a === b) return `M${a} 0V${ROW}`;
    return `M${a} 0C${a} ${mid},${b} ${mid},${b} ${ROW}`;
  }
  if (seg.top !== null) {
    const a = laneX(seg.top);
    return a === nx ? `M${a} 0V${mid}` : `M${a} 0C${a} ${mid * 0.8},${nx} ${mid * 0.2},${nx} ${mid}`;
  }
  const b = laneX(seg.bottom ?? node);
  return b === nx ? `M${nx} ${mid}V${ROW}` : `M${nx} ${mid}C${nx} ${mid + mid * 0.2},${b} ${mid + mid * 0.8},${b} ${ROW}`;
}

export const graphWidth = (maxWidth: number): number => Math.min(Math.max(maxWidth, 1), MAX_LANES) * LANE + 4;

export interface Range {
  first: number;
  last: number; // exclusive
}

/** The rows to draw for a scrolled list: the visible ones plus a few around them. */
export function visibleRange(scrollTop: number, viewport: number, total: number, overscan = 8): Range {
  const first = Math.max(0, Math.floor(scrollTop / ROW) - overscan);
  const last = Math.min(total, Math.ceil((scrollTop + viewport) / ROW) + overscan);
  return { first, last: Math.max(first, last) };
}

/** The pages (of `pageSize` rows) that cover `range` and are not loaded or on their way yet. */
export function pagesToLoad(range: Range, pageSize: number, have: ReadonlySet<number>): number[] {
  const pages: number[] = [];
  if (range.last <= range.first) return pages;
  for (let p = Math.floor(range.first / pageSize); p <= Math.floor((range.last - 1) / pageSize); p++) {
    if (!have.has(p)) pages.push(p);
  }
  return pages;
}

/** The row to select after a key, or `null` if the key does nothing here. */
export function moveSelection(key: string, current: number | null, total: number, pageRows: number): number | null {
  if (total === 0) return null;
  const at = current ?? -1;
  let next: number;
  switch (key) {
    case "ArrowDown":
      next = at + 1;
      break;
    case "ArrowUp":
      next = at <= 0 ? 0 : at - 1;
      break;
    case "PageDown":
      next = at + pageRows;
      break;
    case "PageUp":
      next = Math.max(0, at - pageRows);
      break;
    case "Home":
      next = 0;
      break;
    case "End":
      next = total - 1;
      break;
    default:
      return null;
  }
  return Math.min(total - 1, Math.max(0, next));
}

/** The lanes a row uses, for the drawing (the node is drawn on top of the lines). */
export const nodeColor = (row: GraphRow): string => colorOf(row.color);
