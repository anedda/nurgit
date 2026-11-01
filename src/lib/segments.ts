import type { Mark } from "../api";

export interface Segment {
  text: string;
  /** True for the part of the line that changed. */
  marked: boolean;
}

/**
 * Splits a line into plain and marked parts. The marks come from Rust in UTF-16 units,
 * which is how JavaScript indexes strings, so `slice` is right even for emoji and accents.
 * Marks that overlap, touch or are out of order are merged; marks outside the line are cut.
 */
export function segments(text: string, marks: readonly Mark[] | undefined): Segment[] {
  if (!marks || marks.length === 0) return [{ text, marked: false }];
  const sorted = [...marks]
    .map((m) => ({ start: Math.max(0, m.start), end: Math.min(text.length, m.end) }))
    .filter((m) => m.end > m.start)
    .sort((a, b) => a.start - b.start);
  const merged: { start: number; end: number }[] = [];
  for (const m of sorted) {
    const last = merged[merged.length - 1];
    if (last && m.start <= last.end) last.end = Math.max(last.end, m.end);
    else merged.push({ ...m });
  }
  const out: Segment[] = [];
  let at = 0;
  for (const m of merged) {
    if (m.start > at) out.push({ text: text.slice(at, m.start), marked: false });
    out.push({ text: text.slice(m.start, m.end), marked: true });
    at = m.end;
  }
  if (at < text.length) out.push({ text: text.slice(at), marked: false });
  return out.length > 0 ? out : [{ text, marked: false }];
}
