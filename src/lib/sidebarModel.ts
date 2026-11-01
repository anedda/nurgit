/** The sidebar of a repository: whether it is open and how wide. The same for every tab, and remembered between launches. */

export interface SidebarState {
  open: boolean;
  width: number;
  /** The sections folded away (by key: `branches`, `remotes`, `tags`, `stashes`). */
  collapsed: string[];
}

export const SIDEBAR_MIN = 200;
export const SIDEBAR_MAX = 520;
export const SIDEBAR_DEFAULT = 220;

export const DEFAULT_SIDEBAR: SidebarState = { open: true, width: SIDEBAR_DEFAULT, collapsed: [] };

export function clampSidebarWidth(n: number): number {
  return Math.max(SIDEBAR_MIN, Math.min(SIDEBAR_MAX, Math.round(n)));
}

/** Reads what was saved: anything that is not what we expect goes back to the default, one field at a time. */
export function sanitizeSidebar(raw: unknown): SidebarState {
  const o = typeof raw === "object" && raw !== null ? (raw as Record<string, unknown>) : {};
  const open = typeof o.open === "boolean" ? o.open : DEFAULT_SIDEBAR.open;
  const width = typeof o.width === "number" && Number.isFinite(o.width) ? clampSidebarWidth(o.width) : DEFAULT_SIDEBAR.width;
  const collapsed = Array.isArray(o.collapsed) ? [...new Set(o.collapsed.filter((x): x is string => typeof x === "string" && x !== ""))] : [];
  return { open, width, collapsed };
}

/** What the column of icons chose for a repository: its references (with the toolbar), or the analysis (which has the whole page). */
export type SidebarMode = "refs" | "analysis";
