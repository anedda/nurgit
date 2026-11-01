/**
 * The folders of the sidebar that the user opened or closed by hand, kept for each repository between two runs of the
 * app. In the storage they are one object: the root of each repository, with `section:path` → open. Only the
 * repositories used last are kept, so the object does not grow for ever.
 */

export const MAX_REPOS = 50;

type Stored = Record<string, Record<string, boolean>>;

function asStored(all: unknown): Stored {
  return all && typeof all === "object" && !Array.isArray(all) ? (all as Stored) : {};
}

/** What was chosen in one repository (nothing for one never seen, or for something that is not what we wrote). */
export function foldersOf(all: unknown, root: string): Map<string, boolean> {
  const mine = asStored(all)[root];
  if (!mine || typeof mine !== "object") return new Map();
  return new Map(Object.entries(mine).filter((e): e is [string, boolean] => typeof e[1] === "boolean"));
}

/** The object with the choices of `root` replaced; that repository becomes the newest, and the oldest past `max` go. */
export function withFolders(all: unknown, root: string, folders: ReadonlyMap<string, boolean>, max = MAX_REPOS): Stored {
  const next: Stored = { ...asStored(all) };
  delete next[root];
  next[root] = Object.fromEntries(folders);
  const roots = Object.keys(next);
  for (const old of roots.slice(0, Math.max(0, roots.length - max))) delete next[old];
  return next;
}
