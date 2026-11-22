import { backupConfig, configPath, inTauri, loadConfig, saveConfig, type ConfigFile } from "../api";

export type { ConfigFile };

const FILES: ConfigFile[] = ["settings", "recents", "state"];

/** Most that the start waits for the files: without them the window would stay empty. */
const START_TIMEOUT_MS = 3000;

const cache = new Map<ConfigFile, string>();
let folder: string | null = null;

/** Files that must not be written: what is in them is not known (read late, or unreadable and not kept as a copy). */
const protectedFiles = new Set<ConfigFile>();

/** The files that were filled from what the window had before: that old copy goes away once all are read. */
const migrated: ConfigFile[] = [];

const problems = new Map<ConfigFile, unknown>();
const listeners = new Set<(problem: unknown) => void>();

/** What the window had saved before the files, for a file: `null` if it had nothing. Set by `settings.ts`. */
export type Legacy = { read: () => string | null; clear: () => void };
let legacy: Record<ConfigFile, Legacy> | null = null;

export function setLegacy(sources: Record<ConfigFile, Legacy>): void {
  legacy = sources;
}

function setProblem(file: ConfigFile, problem: unknown): void {
  const before = configProblem();
  if (problem === null) problems.delete(file);
  else problems.set(file, problem);
  const shown = configProblem();
  if (shown !== before) listeners.forEach((listener) => listener(shown));
}

/** The problem to show (an error as it came from Rust, or from here), or `null`. */
export function configProblem(): unknown {
  return problems.size === 0 ? null : [...problems.values()][0];
}

/** Calls `listener` when the problem appears, changes or is gone; it returns the way to stop. */
export function onConfigProblem(listener: (problem: unknown) => void): () => void {
  listeners.add(listener);
  return () => void listeners.delete(listener);
}

/** The folder of the files, if the app knows it (not in a plain browser). */
export function configFolder(): string | null {
  return folder;
}

function old(file: ConfigFile): string | null {
  try {
    return legacy?.[file].read() ?? null;
  } catch {
    return null;
  }
}

function dropOld(file: ConfigFile): void {
  try {
    legacy?.[file].clear();
  } catch {
    // It stays where it was.
  }
}

function isJson(text: string): boolean {
  try {
    JSON.parse(text);
    return true;
  } catch {
    return false;
  }
}

const protectedError = (file: ConfigFile) => ({ code: "err.config.protected", params: { file: `${file}.json` } });

/** Reads one file at the start. An error is a problem to show, and the window starts from what it had before. */
async function start(file: ConfigFile): Promise<void> {
  let text: string | null;
  try {
    text = await loadConfig(file);
  } catch (e) {
    setProblem(file, e);
    // Unreadable (not UTF-8, permissions): a copy is kept before a saving replaces it; without a copy it is not written.
    const kept = await backupConfig(file).then(
      () => true,
      () => false,
    );
    if (!kept) protectedFiles.add(file);
    const before = old(file);
    if (before !== null) cache.set(file, before);
    return;
  }
  if (text !== null && !isJson(text)) {
    // Cut by hand or by a crash: it is kept as `.bak` and the next saving replaces it.
    await backupConfig(file).catch((e) => {
      setProblem(file, e);
      protectedFiles.add(file);
    });
    return;
  }
  if (text !== null) {
    cache.set(file, text);
    return;
  }
  // The first time: what the window had saved before comes here, and the old copy goes away.
  const before = old(file);
  if (before === null) return;
  cache.set(file, before);
  try {
    await saveConfig(file, before);
    migrated.push(file);
  } catch (e) {
    setProblem(file, e);
  }
}

/**
 * Loads the files before the interface is drawn, so the settings are there from the first frame (the theme, the
 * language). In the app they are `~/.nurgit/*.json`; in a plain browser, the browser storage. A file that cannot be read
 * gives the defaults and a problem to show, never a window that does not open.
 *
 * A file that arrives after the wait finds the interface started from the defaults: it is not written until the next
 * start, so its content is not replaced by the defaults.
 */
export async function initConfigStore(): Promise<void> {
  if (!inTauri()) {
    for (const file of FILES) {
      let text: string | null = null;
      try {
        text = localStorage.getItem(`nurgit.config.${file}`);
      } catch {
        // No storage.
      }
      text ??= old(file);
      if (text !== null) cache.set(file, text);
    }
    return;
  }
  const settled = new Set<ConfigFile>();
  const reads = FILES.map((file) => start(file).finally(() => settled.add(file)));
  const folderRead = configPath().then(
    (p) => (folder = p),
    () => null,
  );
  let timedOut = false;
  const late = new Promise<void>((resolve) =>
    setTimeout(() => {
      timedOut = true;
      resolve();
    }, START_TIMEOUT_MS),
  );
  await Promise.race([Promise.all([...reads, folderRead]).then(() => undefined), late]);
  if (!timedOut) {
    migrated.forEach(dropOld);
    return;
  }
  for (const file of FILES.filter((f) => !settled.has(f))) {
    protectedFiles.add(file);
    setProblem(file, protectedError(file));
  }
}

/** The text of a file as it is now (what was loaded at the start, or saved since), or `null`. */
export function readStored(file: ConfigFile): string | null {
  return cache.get(file) ?? null;
}

const writing = new Map<ConfigFile, { busy: boolean; next: string | null }>();

/** One write at a time for each file, the last text wins: no waiting, and never in the wrong order. */
function persist(file: ConfigFile, text: string): void {
  let state = writing.get(file);
  if (!state) writing.set(file, (state = { busy: false, next: null }));
  if (state.busy) {
    state.next = text;
    return;
  }
  state.busy = true;
  const current = state;
  saveConfig(file, text)
    .then(() => setProblem(file, null))
    .catch((e) => setProblem(file, e))
    .finally(() => {
      current.busy = false;
      const next = current.next;
      current.next = null;
      if (next !== null) persist(file, next);
    });
}

/** Keeps a file: at once in memory (reading it gives it back), and then on disk. */
export function writeStored(file: ConfigFile, text: string): void {
  cache.set(file, text);
  if (!inTauri()) {
    try {
      localStorage.setItem(`nurgit.config.${file}`, text);
    } catch {
      // No storage (a private window, blocked data): it only lasts for this session.
    }
    return;
  }
  if (protectedFiles.has(file)) {
    setProblem(file, protectedError(file));
    return;
  }
  persist(file, text);
}

/** For the tests: forgets everything. */
export function resetConfigStore(): void {
  cache.clear();
  writing.clear();
  protectedFiles.clear();
  problems.clear();
  listeners.clear();
  migrated.length = 0;
  folder = null;
  legacy = null;
}
