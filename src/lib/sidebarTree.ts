/** The lists of the sidebar (branches, remote branches, tags) as a tree of folders: `feature/login` is `login` in `feature`. */

export type TreeRow<T> =
  | { kind: "folder"; path: string; name: string; depth: number; count: number; open: boolean }
  | { kind: "item"; entry: T; name: string; depth: number };

interface Node<T> {
  folders: Map<string, Node<T>>;
  items: { entry: T; name: string }[];
  count: number;
  /** An entry the user should see without opening anything (the branch that is checked out). */
  holdsKept: boolean;
}

const node = <T>(): Node<T> => ({ folders: new Map(), items: [], count: 0, holdsKept: false });

export interface TreeOptions<T> {
  /** Typed in the filter box: only entries whose full name contains it (any case) are kept. */
  filter: string;
  /** What the user chose for a folder by clicking it (by path): it wins over the default. */
  chosen: ReadonlyMap<string, boolean>;
  /** Whether a folder is open when the user has not chosen; one that holds a `keep` entry is open anyway. */
  openByDefault: boolean;
  keep?: (entry: T) => boolean;
  /** Entries shown first, outside the folders, with their full name (the branch that is checked out). */
  pin?: (entry: T) => boolean;
  /**
   * Names with no `/` that start with the same word and a `-` or `_` (`backup-old`, `backup-new`) go in a folder of that
   * word (`backup-`), when at least two share it. One level only.
   */
  groupByPrefix?: boolean;
}

/** The first word of a name with its separator (`backup-` of `backup-dev-2`), or `null` when the name has no such start. */
function prefixOf(name: string): string | null {
  const at = name.search(/[-_]/);
  return at > 0 && at < name.length - 1 ? name.slice(0, at + 1) : null;
}

/** Folders first (in the order they appear), then the entries; a closed folder hides what it holds. */
export function buildRows<T extends { label: string }>(entries: readonly T[], o: TreeOptions<T>): TreeRow<T>[] {
  const needle = o.filter.trim().toLowerCase();
  const matching = needle === "" ? entries : entries.filter((e) => e.label.toLowerCase().includes(needle));

  const root = node<T>();
  const pinned: T[] = [];
  for (const entry of matching) {
    if (o.pin?.(entry)) {
      pinned.push(entry);
      continue;
    }
    const parts = entry.label.split("/").filter((p) => p !== "");
    const name = parts.pop() ?? entry.label;
    const kept = !!o.keep?.(entry);
    let at = root;
    for (const part of parts) {
      let next = at.folders.get(part);
      if (!next) at.folders.set(part, (next = node<T>()));
      next.count += 1;
      next.holdsKept ||= kept;
      at = next;
    }
    at.items.push({ entry, name });
  }

  const rows: TreeRow<T>[] = pinned.map((entry) => ({ kind: "item" as const, entry, name: entry.label, depth: 0 }));
  const walk = (at: Node<T>, prefix: string, depth: number) => {
    for (const [name, child] of at.folders) {
      const path = prefix + name;
      // A filter opens every folder that has something to show.
      const open = needle !== "" || (o.chosen.get(path) ?? (o.openByDefault || child.holdsKept));
      rows.push({ kind: "folder", path, name, depth, count: child.count, open });
      if (open) walk(child, path + "/", depth + 1);
    }
    // The words that two or more names start with become folders of their own.
    const shared = new Map<string, { entry: T; name: string }[]>();
    if (o.groupByPrefix) {
      for (const item of at.items) {
        const word = prefixOf(item.name);
        if (word) shared.set(word, [...(shared.get(word) ?? []), item]);
      }
    }
    for (const [word, members] of shared) {
      if (members.length < 2) continue;
      const path = prefix + word;
      const open = needle !== "" || (o.chosen.get(path) ?? (o.openByDefault || members.some((m) => o.keep?.(m.entry))));
      rows.push({ kind: "folder", path, name: word, depth, count: members.length, open });
      if (open) for (const { entry, name } of members) rows.push({ kind: "item", entry, name: name.slice(word.length), depth: depth + 1 });
    }
    const grouped = new Set([...shared.values()].filter((m) => m.length >= 2).flat());
    for (const item of at.items) {
      if (!grouped.has(item)) rows.push({ kind: "item", entry: item.entry, name: item.name, depth });
    }
  };
  walk(root, "", 0);
  return rows;
}
