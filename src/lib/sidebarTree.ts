/** The lists of the sidebar (branches, remote branches, tags) as a tree of folders: `feature/login` is `login` in `feature`, `X1-a` is `X1-a` in `X1`. */

export type TreeRow<T> =
  | { kind: "folder"; path: string; name: string; depth: number; count: number; open: boolean }
  | { kind: "item"; entry: T; name: string; depth: number };

interface Item<T> {
  entry: T;
  /** What is shown: what follows the last `/` (the folders say the rest). */
  name: string;
}

interface Node<T> {
  folders: Map<string, Node<T>>;
  items: Item<T>[];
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
   * Names that start with the same word and a `-` or `_` (`backup-old`, `backup-new`) go in a folder of that word
   * (`backup`) and keep their name there, when at least two share it or when that folder is there already (`backup/x`). One level only.
   */
  groupByPrefix?: boolean;
}

/** The first word of a name (`backup` of `backup-dev-2`): it ends with a letter or a number. `null` when the name has no such start. */
function prefixOf(name: string): string | null {
  return /^(.*?[\p{L}\p{N}])[^\p{L}\p{N}]*?[-_].*[\p{L}\p{N}]/u.exec(name)?.[1] ?? null;
}

/** Moves the entries of `at`, and of the folders in it, that share a first word to a folder of that word. */
function groupByWord<T>(at: Node<T>, kept: (entry: T) => boolean) {
  for (const child of at.folders.values()) groupByWord(child, kept);
  const shared = new Map<string, Item<T>[]>();
  for (const item of at.items) {
    const word = prefixOf(item.name);
    if (word) shared.set(word, [...(shared.get(word) ?? []), item]);
  }
  const moved = new Set<Item<T>>();
  for (const [word, members] of shared) {
    let folder = at.folders.get(word);
    if (!folder && members.length < 2) continue;
    if (!folder) at.folders.set(word, (folder = node<T>()));
    folder.items.push(...members);
    folder.count += members.length;
    folder.holdsKept ||= members.some((m) => kept(m.entry));
    for (const m of members) moved.add(m);
  }
  at.items = at.items.filter((item) => !moved.has(item));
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
  if (o.groupByPrefix) groupByWord(root, (entry) => !!o.keep?.(entry));

  const rows: TreeRow<T>[] = pinned.map((entry) => ({ kind: "item" as const, entry, name: entry.label, depth: 0 }));
  const walk = (at: Node<T>, prefix: string, depth: number) => {
    for (const [name, child] of at.folders) {
      const path = prefix + name;
      // A filter opens every folder that has something to show.
      const open = needle !== "" || (o.chosen.get(path) ?? (o.openByDefault || child.holdsKept));
      rows.push({ kind: "folder", path, name, depth, count: child.count, open });
      if (open) walk(child, path + "/", depth + 1);
    }
    for (const { entry, name } of at.items) rows.push({ kind: "item", entry, name, depth });
  };
  walk(root, "", 0);
  return rows;
}
