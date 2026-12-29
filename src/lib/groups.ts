import type { Area, Change, Conflict, Status, StatusEntry } from "../api";

/** A file in one of the lists of the changes view. */
export interface FileItem {
  path: string;
  /** Where the file came from, for a rename. */
  origPath: string | null;
  /** The letter in the badge. */
  letter: string;
  /** Which comparison the diff pane shows for it. */
  area: Area;
  /** Stable key: the same path can be in both the staged and the unstaged list. */
  key: string;
  conflict: boolean;
  untracked: boolean;
  /** A repository inside this one: it is discarded and opened in its own way. */
  submodule: boolean;
}

export type GroupKey = "conflicts" | "staged" | "unstaged" | "untracked";

export interface FileGroup {
  key: GroupKey;
  files: FileItem[];
}

const LETTER: Record<Change, string> = {
  modified: "M",
  added: "A",
  deleted: "D",
  renamed: "R",
  copied: "C",
  typeChanged: "T",
};

/** The badge of a conflict: `U` (unmerged), whatever the two sides did. */
export const CONFLICT_LETTER = "U";

export const conflictKinds: readonly Conflict[] = [
  "bothModified",
  "bothAdded",
  "bothDeleted",
  "addedByUs",
  "addedByThem",
  "deletedByUs",
  "deletedByThem",
];

function item(e: StatusEntry, group: GroupKey, letter: string, area: Area): FileItem {
  return {
    path: e.path,
    origPath: e.origPath,
    letter,
    area,
    key: `${group}:${e.path}`,
    conflict: e.conflict !== null,
    untracked: e.untracked,
    submodule: e.submodule,
  };
}

const byPath = (a: FileItem, b: FileItem) => (a.path < b.path ? -1 : a.path > b.path ? 1 : 0);

/**
 * The lists of the changes view, in the order they are shown. They are always there, also when empty, so that the page does not
 * move at every stage; only the conflicts show when there are some.
 * A file that is staged and then changed again is in two lists, with a different comparison in each.
 */
export function groupStatus(status: Status): FileGroup[] {
  const groups: Record<GroupKey, FileItem[]> = { conflicts: [], staged: [], unstaged: [], untracked: [] };
  for (const e of status.entries) {
    if (e.conflict) groups.conflicts.push(item(e, "conflicts", CONFLICT_LETTER, "unstaged"));
    else if (e.untracked) groups.untracked.push(item(e, "untracked", "?", "unstaged"));
    else {
      if (e.index) groups.staged.push(item(e, "staged", LETTER[e.index], "staged"));
      if (e.worktree) groups.unstaged.push(item(e, "unstaged", LETTER[e.worktree], "unstaged"));
    }
  }
  const order: GroupKey[] = ["conflicts", "staged", "unstaged", "untracked"];
  return order.map((key) => ({ key, files: groups[key].sort(byPath) })).filter((g) => g.key !== "conflicts" || g.files.length > 0);
}

/** The first file of the first list that has one: what to select when nothing is selected. */
export function firstItem(groups: FileGroup[]): FileItem | null {
  return groups.find((g) => g.files.length > 0)?.files[0] ?? null;
}

/**
 * The item to keep selected after the lists were redrawn: the same file in the same list if it is still there,
 * else the same file in another list (it was staged, say), else the first file.
 */
export function reselect(groups: FileGroup[], previous: { key: string; path: string } | null): FileItem | null {
  if (previous) {
    const all = groups.flatMap((g) => g.files);
    const same = all.find((f) => f.key === previous.key) ?? all.find((f) => f.path === previous.path);
    if (same) return same;
  }
  return firstItem(groups);
}
