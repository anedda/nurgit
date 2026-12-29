/**
 * What the user chose, kept in `~/.nurgit/` (see `lib/configStore`): `settings.json` for the settings, `recents.json`
 * for the repositories opened last, `state.json` for the sizes and the folders of the window. What the window kept in its
 * browser storage before is brought to the files the first time. If the files cannot be read or written, the
 * defaults apply and the choice holds until the window closes.
 */
import { readStored, setLegacy, writeStored } from "./lib/configStore";
import { sanitizeSettings, type Settings } from "./lib/settingsModel";
import { DEFAULT_SIDEBAR, sanitizeSidebar, type SidebarState } from "./lib/sidebarModel";
import { foldersOf, withFolders } from "./lib/sidebarFolders";

type Json = Record<string, unknown>;

function parse(text: string | null): Json {
  try {
    const value: unknown = text ? JSON.parse(text) : null;
    return typeof value === "object" && value !== null && !Array.isArray(value) ? (value as Json) : {};
  } catch {
    return {};
  }
}

// --- What the window kept before the files: its browser storage -------------------------------------------------------

const OLD_SETTINGS = "nurgit.settings";
const OLD_SIDEBAR = "nurgit.sidebar";
const OLD_FOLDERS = "nurgit.sidebarFolders";
const OLD_SPLIT = "nurgit.historySplit";
const OLD_PANES = { changes: "nurgit.changesPane", files: "nurgit.filesPane" };

const oldItem = (key: string): string | null => window.localStorage.getItem(key);

function pick(o: Json, keys: string[]): Json {
  return Object.fromEntries(keys.filter((k) => k in o).map((k) => [k, o[k]]));
}

const RECENT_KEYS = ["recent", "recentAt"];

setLegacy({
  settings: {
    read: () => {
      const o = parse(oldItem(OLD_SETTINGS));
      for (const k of RECENT_KEYS) delete o[k];
      return Object.keys(o).length === 0 ? null : JSON.stringify(o, null, 2);
    },
    clear: () => window.localStorage.removeItem(OLD_SETTINGS),
  },
  recents: {
    read: () => {
      const o = pick(parse(oldItem(OLD_SETTINGS)), RECENT_KEYS);
      return Object.keys(o).length === 0 ? null : JSON.stringify(o, null, 2);
    },
    clear: () => window.localStorage.removeItem(OLD_SETTINGS),
  },
  state: {
    read: () => {
      const o: Json = {};
      const sidebar = oldItem(OLD_SIDEBAR);
      if (sidebar) o.sidebar = parse(sidebar);
      const folders = oldItem(OLD_FOLDERS);
      if (folders) o.folders = parse(folders);
      const split = Number(oldItem(OLD_SPLIT));
      if (oldItem(OLD_SPLIT) !== null && Number.isFinite(split)) o.historySplit = split;
      const panes: Json = {};
      for (const [name, key] of Object.entries(OLD_PANES)) {
        const w = Number(oldItem(key));
        if (oldItem(key) !== null && Number.isFinite(w)) panes[name] = w;
      }
      if (Object.keys(panes).length > 0) o.panes = panes;
      return Object.keys(o).length === 0 ? null : JSON.stringify(o, null, 2);
    },
    clear: () => {
      for (const key of [OLD_SIDEBAR, OLD_FOLDERS, OLD_SPLIT, ...Object.values(OLD_PANES)]) window.localStorage.removeItem(key);
    },
  },
});

// --- Settings and recents ---------------------------------------------------------------------------------------------

export function loadSettings(): Settings {
  const settings = sanitizeSettings({ ...parse(readStored("settings")), ...pick(parse(readStored("recents")), RECENT_KEYS) });
  externalTool = settings.diffTool;
  editorCommand = settings.editor;
  ignoreSpace = settings.diffIgnoreSpace;
  return settings;
}

function keep(file: "settings" | "recents", value: Json): void {
  const text = JSON.stringify(value, null, 2);
  if (text !== readStored(file)) writeStored(file, text); // a file that did not change is not written again
}

export function saveSettings(settings: Settings): void {
  externalTool = settings.diffTool;
  editorCommand = settings.editor;
  ignoreSpace = settings.diffIgnoreSpace;
  const { recent, recentAt, ...rest } = settings;
  keep("settings", rest);
  keep("recents", { recent, recentAt });
}

// --- The state of the window ------------------------------------------------------------------------------------------

/** Changes `state.json`: `change` gets the object that is in it now. */
function updateState(change: (state: Json) => void): void {
  const state = parse(readStored("state"));
  change(state);
  writeStored("state", JSON.stringify(state, null, 2));
}

export function loadSidebar(): SidebarState {
  const sidebar = parse(readStored("state")).sidebar;
  return sidebar === undefined ? DEFAULT_SIDEBAR : sanitizeSidebar(sidebar);
}

export function saveSidebar(sidebar: SidebarState): void {
  updateState((state) => {
    state.sidebar = sidebar;
  });
}

/** The folders of the sidebar opened or closed by hand in a repository, as `section:path` → open. */
export function loadSidebarFolders(root: string): Map<string, boolean> {
  return foldersOf(parse(readStored("state")).folders ?? null, root);
}

export function saveSidebarFolders(root: string, folders: ReadonlyMap<string, boolean>): void {
  updateState((state) => {
    state.folders = withFolders(state.folders ?? null, root, folders);
  });
}

/** The height the user gave to the list of commits (in pixels), or `null` for the half of the view. */
export function loadHistorySplit(): number | null {
  const n = Number(parse(readStored("state")).historySplit);
  return Number.isFinite(n) && n >= 80 && n <= 4000 ? Math.round(n) : null;
}

export function saveHistorySplit(height: number | null): void {
  updateState((state) => {
    if (height === null) delete state.historySplit;
    else state.historySplit = Math.round(height);
  });
}

/** The sections of the Changes page that the user closed (`staged`, `unstaged`, `untracked`, `commit`). */
export function loadClosedSections(): string[] {
  const closed = parse(readStored("state")).changesClosed;
  return Array.isArray(closed) ? closed.filter((x): x is string => typeof x === "string") : [];
}

export function saveClosedSections(closed: string[]): void {
  updateState((state) => {
    state.changesClosed = closed;
  });
}

/** The height the user gave to the commit box (in pixels), or `null` for the usual one. */
export function loadCommitHeight(): number | null {
  const n = Number(parse(readStored("state")).commitHeight);
  return Number.isFinite(n) && n >= 80 && n <= 4000 ? Math.round(n) : null;
}

export function saveCommitHeight(height: number | null): void {
  updateState((state) => {
    if (height === null) delete state.commitHeight;
    else state.commitHeight = Math.round(height);
  });
}

/** The pages with a list on the left that the user can make wider or narrower (`detail`: the files of a commit, or of two compared). */
export type PaneName = "changes" | "files" | "detail";

/** The width the user gave to the list of a page (in pixels), or `null` for the usual one. */
export function loadPaneWidth(pane: PaneName): number | null {
  const panes = parse(readStored("state")).panes;
  const n = Number(typeof panes === "object" && panes !== null ? (panes as Json)[pane] : NaN);
  return Number.isFinite(n) && n >= 120 && n <= 4000 ? Math.round(n) : null;
}

export function savePaneWidth(pane: PaneName, width: number | null): void {
  updateState((state) => {
    const panes: Json = typeof state.panes === "object" && state.panes !== null ? { ...(state.panes as Json) } : {};
    if (width === null) delete panes[pane];
    else panes[pane] = Math.round(width);
    state.panes = panes;
  });
}

let externalTool: string | null = null;
let editorCommand: string | null = null;

/** The editor of the settings (a program and its options), or `null` when none is set. Rust keeps the one that runs; this
 * copy only says whether the menus offer it. */
export function editor(): string | null {
  return editorCommand;
}

/** The external diff tool of the settings, or `null` for the one git is configured with (`diff.tool`). */
export function diffTool(): string | null {
  return externalTool;
}

let ignoreSpace = false;

/** What whitespace the diffs ignore, as the Rust side names it: `"all"` while the option is on, nothing otherwise. */
export function diffWhitespace(): "all" | null {
  return ignoreSpace ? "all" : null;
}
