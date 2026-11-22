/** The settings kept in the browser storage of the window. The storage can be missing or refuse: then the defaults apply. */
import { DEFAULT_SETTINGS, sanitizeSettings, type Settings } from "./lib/settingsModel";
import { DEFAULT_SIDEBAR, sanitizeSidebar, type SidebarState } from "./lib/sidebarModel";
import { foldersOf, withFolders } from "./lib/sidebarFolders";

const KEY = "nurgit.settings";

export function loadSettings(): Settings {
  try {
    const text = window.localStorage.getItem(KEY);
    const settings = text ? sanitizeSettings(JSON.parse(text)) : DEFAULT_SETTINGS;
    externalTool = settings.diffTool;
    editorCommand = settings.editor;
    ignoreSpace = settings.diffIgnoreSpace;
    return settings;
  } catch {
    return DEFAULT_SETTINGS;
  }
}

export function saveSettings(settings: Settings): void {
  externalTool = settings.diffTool;
  editorCommand = settings.editor;
  ignoreSpace = settings.diffIgnoreSpace;
  try {
    window.localStorage.setItem(KEY, JSON.stringify(settings));
  } catch {
    // The choice holds until the window closes.
  }
}

const SIDEBAR_KEY = "nurgit.sidebar";

export function loadSidebar(): SidebarState {
  try {
    const text = window.localStorage.getItem(SIDEBAR_KEY);
    return sanitizeSidebar(text ? JSON.parse(text) : null);
  } catch {
    return DEFAULT_SIDEBAR;
  }
}

export function saveSidebar(state: SidebarState): void {
  try {
    window.localStorage.setItem(SIDEBAR_KEY, JSON.stringify(state));
  } catch {
    // The choice holds until the window closes.
  }
}

const FOLDERS_KEY = "nurgit.sidebarFolders";

/** The folders of the sidebar opened or closed by hand in a repository, as `section:path` → open. */
export function loadSidebarFolders(root: string): Map<string, boolean> {
  try {
    return foldersOf(JSON.parse(window.localStorage.getItem(FOLDERS_KEY) || "null"), root);
  } catch {
    return new Map();
  }
}

export function saveSidebarFolders(root: string, folders: ReadonlyMap<string, boolean>): void {
  try {
    const all = JSON.parse(window.localStorage.getItem(FOLDERS_KEY) || "null");
    window.localStorage.setItem(FOLDERS_KEY, JSON.stringify(withFolders(all, root, folders)));
  } catch {
    // The choice holds until the window closes.
  }
}

const SPLIT_KEY = "nurgit.historySplit";

/** The height the user gave to the list of commits (in pixels), or `null` for the half of the view. */
export function loadHistorySplit(): number | null {
  try {
    const n = Number(window.localStorage.getItem(SPLIT_KEY));
    return Number.isFinite(n) && n >= 80 && n <= 4000 ? Math.round(n) : null;
  } catch {
    return null;
  }
}

export function saveHistorySplit(height: number | null): void {
  try {
    if (height === null) window.localStorage.removeItem(SPLIT_KEY);
    else window.localStorage.setItem(SPLIT_KEY, String(Math.round(height)));
  } catch {
    // The choice holds until the window closes.
  }
}

/** The pages with a list on the left that the user can make wider or narrower. */
export type PaneName = "changes" | "files";

const paneKey = (pane: PaneName) => `nurgit.${pane}Pane`;

/** The width the user gave to the list of a page (in pixels), or `null` for the usual one. */
export function loadPaneWidth(pane: PaneName): number | null {
  try {
    const n = Number(window.localStorage.getItem(paneKey(pane)));
    return Number.isFinite(n) && n >= 120 && n <= 4000 ? Math.round(n) : null;
  } catch {
    return null;
  }
}

export function savePaneWidth(pane: PaneName, width: number | null): void {
  try {
    if (width === null) window.localStorage.removeItem(paneKey(pane));
    else window.localStorage.setItem(paneKey(pane), String(Math.round(width)));
  } catch {
    // The choice holds until the window closes.
  }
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
