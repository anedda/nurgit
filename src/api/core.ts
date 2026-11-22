// The git program and its version, and the error that comes back from Rust.
import { invoke } from "@tauri-apps/api/core";

/** What `git --version` told us (mirrors `GitVersion` in crates/git). */
export interface GitVersion {
  major: number;
  minor: number;
  patch: number;
  raw: string;
  /** False if older than the minimum supported version. */
  supported: boolean;
}

/** An error from Rust: a stable code and its parameters, translated with `describeError`. */
export interface CodedError {
  code: string;
  params?: Record<string, string>;
}

/** True inside the Tauri window; false in a plain browser (tests, `npm run dev` in Chromium). */
export const inTauri = (): boolean => typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

/** Minimum supported version: keep in sync with `MIN_VERSION` in crates/git/src/version.rs. */
export const MIN_GIT = "2.43.0";

export function gitVersion(): Promise<GitVersion> {
  return invoke<GitVersion>("git_version");
}

/** The programs the app runs for the user, as Rust keeps them (`src-tauri/src/programs.rs`). */
export interface Programs {
  /** The path of git; `null` is the one of the system. */
  git: string | null;
  editor: string | null;
}

export function programsGet(): Promise<Programs> {
  return invoke<Programs>("programs_get");
}

/**
 * Asks Rust to change them: the system shows its own question with the programs, and git is tried before it is kept.
 * Refused (`err.programs.refused`) or failed, nothing changes.
 */
export function programsSet(git: string | null, editor: string | null, lang: string): Promise<Programs> {
  return invoke<Programs>("programs_set", { git, editor, lang });
}

/** The files of the interface in `~/.nurgit/`: the settings, the repositories opened last and the state of the window. */
export type ConfigFile = "settings" | "recents" | "state";

/** The text of a file of the interface, or `null` if it does not exist yet. */
export function loadConfig(file: ConfigFile): Promise<string | null> {
  return invoke<string | null>("config_load", { file });
}

export function saveConfig(file: ConfigFile, contents: string): Promise<void> {
  return invoke<void>("config_save", { file, contents });
}

/** Keeps a copy of the file as `.bak`, before what is in it (that cannot be read) is replaced. */
export function backupConfig(file: ConfigFile): Promise<void> {
  return invoke<void>("config_backup", { file });
}

/** The folder of the configuration (`~/.nurgit`), or `null` if the app does not know it. */
export function configPath(): Promise<string | null> {
  return invoke<string | null>("config_path");
}
