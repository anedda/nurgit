import type { StatusEntry } from "../api";
import { displayPath } from "./pathText";

/** A folder of the tree: its folders and the names of its files. */
export interface FolderNode {
  name: string;
  /** From the root of the repository, `a/b`; the root is `""`. */
  path: string;
  folders: Map<string, FolderNode>;
  files: string[];
  /** How many files are under it, at any depth. */
  count: number;
}

export type FileRow =
  | { kind: "folder"; path: string; name: string; depth: number; open: boolean; count: number }
  | { kind: "file"; path: string; name: string; depth: number };

const node = (name: string, path: string): FolderNode => ({ name, path, folders: new Map(), files: [], count: 0 });

/** The tree of a list of paths. A path ending in `/` is a folder with nothing listed in it (a repository of its own). */
export function buildTree(paths: readonly string[]): FolderNode {
  const root = node("", "");
  for (const p of paths) {
    const isFolder = p.endsWith("/");
    const parts = p.split("/").filter((s) => s !== "");
    if (parts.length === 0) continue;
    const fileName = isFolder ? null : parts.pop()!;
    let at = root;
    for (const part of parts) {
      let next = at.folders.get(part);
      if (!next) at.folders.set(part, (next = node(part, at.path === "" ? part : `${at.path}/${part}`)));
      if (fileName !== null) next.count += 1;
      at = next;
    }
    if (fileName !== null) at.files.push(fileName);
  }
  return root;
}

export const byName = (a: string, b: string) => {
  const [x, y] = [a.toLowerCase(), b.toLowerCase()];
  return x < y ? -1 : x > y ? 1 : a < b ? -1 : a > b ? 1 : 0;
};

/**
 * The rows of the open folders: folders first and then files. The folders go by their names (backwards if `foldersBackwards`);
 * the files go by their names, or by `files`, which compares two paths.
 */
export function flattenTree(
  root: FolderNode,
  o: { open: ReadonlySet<string>; openAll?: boolean; files?: (a: string, b: string) => number; foldersBackwards?: boolean },
): FileRow[] {
  const rows: FileRow[] = [];
  const walk = (at: FolderNode, depth: number) => {
    const folders = [...at.folders.keys()].sort(byName);
    if (o.foldersBackwards) folders.reverse();
    const inside = (name: string) => (at.path === "" ? name : `${at.path}/${name}`);
    const files = o.files ? [...at.files].sort((a, b) => o.files!(inside(a), inside(b))) : [...at.files].sort(byName);
    for (const name of folders) {
      const child = at.folders.get(name)!;
      const open = o.openAll === true || o.open.has(child.path);
      rows.push({ kind: "folder", path: child.path, name: displayPath(name), depth, open, count: child.count });
      if (open) walk(child, depth + 1);
    }
    for (const name of files) {
      rows.push({ kind: "file", path: inside(name), name: displayPath(name), depth });
    }
  };
  walk(root, 0);
  return rows;
}

/** The paths that contain `needle` (any case). */
export function filterPaths(paths: readonly string[], needle: string): string[] {
  const n = needle.trim().toLowerCase();
  return n === "" ? [...paths] : paths.filter((p) => p.toLowerCase().includes(n));
}

/** The folders a path is in: `a/b/c.txt` is in `a` and `a/b`. */
export function ancestorsOf(path: string): string[] {
  const parts = path.split("/").filter((s) => s !== "");
  return parts.slice(0, -1).map((_, i) => parts.slice(0, i + 1).join("/"));
}

/** What is shown next to a file: the letter of its state (M, A, D, R, `?` for a new one, U for a conflict). */
export function fileMarks(entries: readonly StatusEntry[]): Map<string, string> {
  const letter = { modified: "M", added: "A", deleted: "D", renamed: "R", copied: "A", typeChanged: "M" } as const;
  const marks = new Map<string, string>();
  for (const e of entries) {
    const mark = e.conflict ? "U" : e.untracked ? "?" : e.worktree ? letter[e.worktree] : e.index ? letter[e.index] : null;
    if (mark) marks.set(e.path, mark);
  }
  return marks;
}

/** What the status letter of a file of a commit is called in its tree: a copy is a new file, a change of type a change. */
const COMMIT_LETTER: Record<string, string> = { A: "A", M: "M", R: "R", C: "A", T: "M" };

/** The marks of the tree of a commit: the files it changed. The ones it deleted are not in the tree, so they get none. */
export function commitMarks(files: readonly { path: string; status: string }[]): Map<string, string> {
  const marks = new Map<string, string>();
  for (const f of files) {
    const letter = COMMIT_LETTER[f.status];
    if (letter) marks.set(f.path, letter);
  }
  return marks;
}

/** The folders that hold a file with a mark: they get a dot, open or not. */
export function foldersWithMarks(marks: ReadonlyMap<string, string>): Set<string> {
  const out = new Set<string>();
  for (const path of marks.keys()) for (const a of ancestorsOf(path)) out.add(a);
  return out;
}

/** The rows to draw for a list scrolled to `scrollTop`, and a few more around them. */
export function windowOf(scrollTop: number, viewport: number, total: number, rowHeight: number, overscan = 8): { first: number; last: number } {
  const first = Math.max(0, Math.floor(scrollTop / rowHeight) - overscan);
  const last = Math.min(total, Math.ceil((scrollTop + viewport) / rowHeight) + overscan);
  return { first, last: Math.max(first, last) };
}

/** A size for people: `812 B`, `3.4 KB`, `1.2 MB`. */
export function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(bytes < 10 * 1024 ? 1 : 0)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}
