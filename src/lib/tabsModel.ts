/** Which tabs are open and which one is in front: pure functions, so that the rules are tested. */
export interface Nav<T extends { root: string }> {
  tabs: T[];
  /** The tab in front; `null` is the start page. */
  active: number | null;
}

/** Brings a repository to the front: in a new tab at the end, unless it is open already. */
export function openTab<T extends { root: string }>(nav: Nav<T>, info: T): Nav<T> {
  const i = nav.tabs.findIndex((x) => x.root === info.root);
  return i >= 0 ? { ...nav, active: i } : { tabs: [...nav.tabs, info], active: nav.tabs.length };
}

/** Closes a tab. If it was in front its neighbour comes to the front (the start page if it was the last);
 * if another was in front, that one stays in front; the start page stays the start page. */
export function closeTab<T extends { root: string }>(nav: Nav<T>, index: number): Nav<T> {
  if (index < 0 || index >= nav.tabs.length) return nav;
  const tabs = nav.tabs.filter((_, i) => i !== index);
  if (nav.active === null) return { tabs, active: null };
  if (nav.active > index) return { tabs, active: nav.active - 1 };
  if (nav.active < index) return { tabs, active: nav.active };
  return { tabs, active: tabs.length === 0 ? null : Math.min(index, tabs.length - 1) };
}

/** The pointer has to move this far (px) before a press on a tab becomes a drag: a click stays a click. */
export const DRAG_THRESHOLD = 4;

/** Where a dragged tab would land: how many of the other tabs have their centre to the left of the pointer. */
export function dropSlot(centres: readonly number[], x: number): number {
  return centres.filter((c) => c < x).length;
}

/** Moves a tab to `slot`, the position among the tabs without it. The tab in front stays the same one, wherever it goes. */
export function moveTab<T extends { root: string }>(nav: Nav<T>, from: number, slot: number): Nav<T> {
  if (from < 0 || from >= nav.tabs.length) return nav;
  const rest = nav.tabs.filter((_, i) => i !== from);
  const to = Math.max(0, Math.min(slot, rest.length));
  if (to === from) return nav;
  const tabs = [...rest.slice(0, to), nav.tabs[from], ...rest.slice(to)];
  const front = nav.active === null ? null : nav.tabs[nav.active].root;
  return { tabs, active: front === null ? null : tabs.findIndex((x) => x.root === front) };
}
