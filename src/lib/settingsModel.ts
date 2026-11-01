/** What the user can choose, and the pure functions that read, clean and combine it (no browser, so they are tested). */

export type Theme = "auto" | "light" | "dark";

/** How a diff is drawn: the two files side by side, or one column with the removed and the added lines. */
export type DiffView = "split" | "unified";

/** How many unchanged lines a diff keeps around each change (the rest is folded). */
export const CONTEXT_CHOICES = [1, 3, 5, 10, 25] as const;
export const DEFAULT_CONTEXT = 3;

export interface Settings {
  /** The git program to run; `null` is the one found on the system. */
  gitPath: string | null;
  theme: Theme;
  /** A language code of the catalogues, or "auto". */
  language: string;
  /** The last repositories opened, the latest first. */
  recent: string[];
  /** When each of them was opened last (milliseconds since 1970), for the start page; a repository may have none. */
  recentAt: Record<string, number>;
  diffView: DiffView;
  /** Whitespace differences do not count in a diff (`git diff -w`); staging by lines is off while it is on. */
  diffIgnoreSpace: boolean;
  /** Long lines of a diff wrap instead of running off to the right. */
  diffWrap: boolean;
  /** Unchanged lines kept around each change, one of `CONTEXT_CHOICES`. */
  diffContext: number;
  /** The name of the external diff tool (`meld`, `kdiff3`…) for `git difftool --tool`; `null` is the `diff.tool` of git. */
  diffTool: string | null;
  /** The editor that files and the repository open in: a program and its options (`code`, `gedit`), separated by spaces; `null` is none. */
  editor: string | null;
}

export const MAX_RECENT = 10;

export const DEFAULT_SETTINGS: Settings = { gitPath: null, theme: "auto", language: "auto", recent: [], recentAt: {}, diffView: "split", diffIgnoreSpace: false, diffWrap: false, diffContext: DEFAULT_CONTEXT, diffTool: null, editor: null };

/** Reads what was saved: anything that is not what we expect goes back to the default, one field at a time. */
export function sanitizeSettings(raw: unknown): Settings {
  const o = typeof raw === "object" && raw !== null ? (raw as Record<string, unknown>) : {};
  const gitPath = typeof o.gitPath === "string" && o.gitPath.trim() !== "" ? o.gitPath.trim() : null;
  const theme: Theme = o.theme === "light" || o.theme === "dark" ? o.theme : "auto";
  const language = typeof o.language === "string" && o.language !== "" ? o.language : "auto";
  const recent = Array.isArray(o.recent)
    ? o.recent.filter((x): x is string => typeof x === "string" && x !== "").slice(0, MAX_RECENT)
    : [];
  const times = typeof o.recentAt === "object" && o.recentAt !== null ? (o.recentAt as Record<string, unknown>) : {};
  const recentAt: Record<string, number> = {};
  for (const root of recent) {
    const at = times[root];
    if (typeof at === "number" && Number.isFinite(at) && at > 0) recentAt[root] = at;
  }
  const diffView: DiffView = o.diffView === "unified" ? "unified" : "split";
  const diffIgnoreSpace = o.diffIgnoreSpace === true;
  const diffWrap = o.diffWrap === true;
  const diffContext = CONTEXT_CHOICES.find((c) => c === o.diffContext) ?? DEFAULT_CONTEXT;
  const diffTool = typeof o.diffTool === "string" && o.diffTool.trim() !== "" ? o.diffTool.trim() : null;
  const editor = typeof o.editor === "string" && o.editor.trim() !== "" ? o.editor.trim() : null;
  return { gitPath, theme, language, recent, recentAt, diffView, diffIgnoreSpace, diffWrap, diffContext, diffTool, editor };
}

/** The repository just opened goes first; if it was in the list it is not repeated. */
export function addRecent(list: readonly string[], root: string): string[] {
  return [root, ...list.filter((x) => x !== root)].slice(0, MAX_RECENT);
}

export function removeRecent(list: readonly string[], root: string): string[] {
  return list.filter((x) => x !== root);
}

/** The times of the repositories still in `list`, with `root` opened `at`. */
export function recentTimes(times: Readonly<Record<string, number>>, list: readonly string[], root: string, at: number): Record<string, number> {
  const next: Record<string, number> = {};
  for (const r of list) if (times[r] !== undefined) next[r] = times[r];
  if (list.includes(root)) next[root] = at;
  return next;
}

/** The folder name a clone gets from its address: `https://h/u/repo.git` → `repo`, `git@h:u/repo.git/` → `repo`. */
export function folderNameFromUrl(url: string): string {
  const trimmed = url.trim().replace(/[/\\]+$/, "").replace(/\.git$/i, "");
  const last = trimmed.split(/[/\\:]/).pop() ?? "";
  return last.trim();
}

/** Joins a folder and a name with the separator the folder already uses. */
export function joinPath(parent: string, name: string): string {
  if (parent === "") return name;
  const sep = parent.includes("\\") && !parent.includes("/") ? "\\" : "/";
  return parent.replace(/[/\\]+$/, "") + sep + name;
}

/** The last part of a path, for the list of recent repositories. */
export function baseName(path: string): string {
  return path.replace(/[/\\]+$/, "").split(/[/\\]/).pop() || path;
}
