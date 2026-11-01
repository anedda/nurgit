import type { KeyboardEvent } from "react";

/**
 * The arrows, Home and End on a list of files: the choice moves to the file above, below, first or last, and the focus goes with it.
 * The buttons of the files have `className="fileitem"` and `data-key` with the key of their file. Do nothing for a key that is not one of these,
 * or when it comes from something else than a file of the list (a text field, say).
 */
export function moveByArrows<T>(e: KeyboardEvent<HTMLElement>, items: readonly T[], keyOf: (item: T) => string, current: string | null, pick: (item: T) => void) {
  if (!(e.target as HTMLElement).classList.contains("fileitem") || e.altKey || e.ctrlKey || e.metaKey || e.shiftKey) return;
  const at = items.findIndex((x) => keyOf(x) === current);
  const to = e.key === "ArrowDown" ? at + 1 : e.key === "ArrowUp" ? at - 1 : e.key === "Home" ? 0 : e.key === "End" ? items.length - 1 : null;
  if (to === null) return;
  e.preventDefault();
  const next = items[Math.max(0, Math.min(items.length - 1, to))];
  if (!next || keyOf(next) === current) return;
  pick(next);
  const button = [...e.currentTarget.querySelectorAll<HTMLElement>(".fileitem")].find((b) => b.dataset.key === keyOf(next));
  button?.focus();
  button?.scrollIntoView({ block: "nearest" });
}
