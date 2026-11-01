// Files of the working tree: listing and preview, opening them in other programs, `.gitignore`, history and restore of one file.
import { invoke } from "@tauri-apps/api/core";
import type { Eol } from "./diff";
import type { Person } from "./history";

/** A file of the working tree; size and date (seconds since 1970) are null for a folder or a file gone from the disk. */
export interface RepoFile {
  path: string;
  size: number | null;
  modified: number | null;
}

/** Every file of the working tree that is tracked or new and not ignored (a folder that is a repository of its own ends in `/`). */
export function repoFiles(repo: string): Promise<RepoFile[]> {
  return invoke<RepoFile[]>("repo_files", { repo });
}

/** Shows a file (selected) or a folder of the repository in the file manager of the system. */
export function showInFileManager(repo: string, path: string): Promise<void> {
  return invoke<void>("show_in_file_manager", { repo, path });
}

/** What the preview of a file of the working tree can show. */
export type FileContent =
  | { kind: "text"; text: string; bytes: number; encoding: string; eol: Eol }
  | { kind: "binary"; bytes: number }
  | { kind: "tooLarge"; bytes: number }
  | { kind: "missing" }
  | { kind: "notAFile" };

export function repoFile(repo: string, path: string): Promise<FileContent> {
  return invoke<FileContent>("repo_file", { repo, path });
}

/**
 * Opens a file or a folder of the repository with the program the system uses for it. A file that the system would run
 * is refused with `err.open.program` unless `allowProgram` says the user was asked.
 */
export function openPath(repo: string, path: string, allowProgram = false): Promise<void> {
  return invoke<void>("open_path", { repo, path, allowProgram });
}

/** Starts a terminal in a folder of the repository, or in the folder of a file. */
export function openTerminal(repo: string, path: string): Promise<void> {
  return invoke<void>("open_terminal", { repo, path });
}

/** Opens a file or a folder in the editor of the settings (`""` is the repository). Without an editor in the settings it fails. */
export function openEditor(repo: string, path: string): Promise<void> {
  return invoke<void>("open_editor", { repo, path });
}

export type IgnoreScope = "file" | "extension" | "folder";

/** Adds a line to the `.gitignore`: for the file, for the files with its extension, or for its folder. `added` is false if it was there. */
export function ignoreAdd(repo: string, path: string, scope: IgnoreScope): Promise<{ pattern: string; added: boolean }> {
  return invoke<{ pattern: string; added: boolean }>("ignore_add", { repo, path, scope });
}

export interface FileCommit {
  oid: string;
  author: Person;
  subject: string;
  status: string;
  /** The name of the file at that commit. */
  path: string;
  origPath: string | null;
}

export interface FileHistory {
  commits: FileCommit[];
  truncated: boolean;
}

/** The commits that changed a file, the newest first, through its renames. */
export function fileHistory(repo: string, path: string): Promise<FileHistory> {
  return invoke<FileHistory>("file_history", { repo, path });
}

/** The file of the working tree is written again as it was at a commit (the index is not touched). */
export function restoreFile(repo: string, oid: string, path: string): Promise<void> {
  return invoke<void>("restore_file", { repo, oid, path });
}
