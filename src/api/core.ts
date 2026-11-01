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
