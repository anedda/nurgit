// Staging, discarding and committing.
import { invoke } from "@tauri-apps/api/core";

export function stageFiles(repo: string, paths: string[]): Promise<void> {
  return invoke("stage_files", { repo, paths });
}

export function unstageFiles(repo: string, paths: string[]): Promise<void> {
  return invoke("unstage_files", { repo, paths });
}

export function stageAll(repo: string): Promise<void> {
  return invoke("stage_all", { repo });
}

export function unstageAll(repo: string): Promise<void> {
  return invoke("unstage_all", { repo });
}

/** Throws away the changes of the working tree (and deletes untracked files). Not undoable: ask first. */
export function discardFiles(repo: string, paths: string[]): Promise<void> {
  return invoke("discard_files", { repo, paths });
}

export type LineAction = "stage" | "unstage" | "discard";

/** Applies `action` to rows of the diff of `path`; `rows` are indexes into `FileDiff.rows`, `token` is the diff's. */
export function applyRows(repo: string, path: string, action: LineAction, rows: number[], token: string): Promise<void> {
  return invoke("apply_rows", { repo, path, action, rows, token });
}

export interface CommitResult {
  oid: string;
  summary: string;
}

export function commit(repo: string, message: string, amend: boolean): Promise<CommitResult> {
  return invoke<CommitResult>("commit", { repo, message, amend });
}

/** The message of the last commit (to start an amend from); `null` in a repository without commits. */
export function lastCommitMessage(repo: string): Promise<string | null> {
  return invoke<string | null>("last_commit_message", { repo });
}

/** The last messages of the current branch (at most five, each one once), the newest first. */
export function recentCommitMessages(repo: string): Promise<string[]> {
  return invoke<string[]>("recent_commit_messages", { repo });
}
