// Remotes, fetch, pull, push, and the questions of git (passwords).
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { inTauri } from "./core";
import type { Outcome, PullMode } from "./merge";

export interface Remote {
  name: string;
  url: string;
  /** Only when pushing goes somewhere else than fetching. */
  pushUrl: string | null;
}

export interface AskpassRequest {
  id: number;
  /** The question of git, as it is (not translated). */
  prompt: string;
  /** What is typed must not show. */
  secret: boolean;
  /** The repository (or the folder of a clone) the question is about; empty if unknown. */
  repo: string;
}

export function remotesList(repo: string): Promise<Remote[]> {
  return invoke<Remote[]>("remotes_list", { repo });
}

export function remoteAdd(repo: string, name: string, url: string): Promise<void> {
  return invoke("remote_add", { repo, name, url });
}

export function remoteRemove(repo: string, name: string): Promise<void> {
  return invoke("remote_remove", { repo, name });
}

export function remoteRename(repo: string, oldName: string, newName: string): Promise<void> {
  return invoke("remote_rename", { repo, old: oldName, new: newName });
}

export function remoteSetUrl(repo: string, name: string, url: string): Promise<void> {
  return invoke("remote_set_url", { repo, name, url });
}

/** Fetches one remote, or all of them (`null`). */
export function remoteFetch(repo: string, remote: string | null): Promise<void> {
  return invoke("remote_fetch", { repo, remote });
}

/** Brings in the upstream commits. `fastForwardOnly` refuses when the history diverged; the others can stop on conflicts. */
export function remotePull(repo: string, mode: PullMode): Promise<Outcome> {
  return invoke<Outcome>("remote_pull", { repo, mode });
}

/** Pushes the current branch (to `remote`, or to its own / origin). `force` is a safe force (`--force-with-lease`). */
export function remotePush(repo: string, remote: string | null, force: boolean): Promise<void> {
  return invoke("remote_push", { repo, remote, force });
}

/** Pushes any local branch to `target` on `remote` (made if it is not there), never forced. `follow`: the branch follows it from now on. */
export function remotePushTo(repo: string, branch: string, remote: string, target: string, follow: boolean): Promise<void> {
  return invoke("remote_push_to", { repo, branch, remote, target, follow });
}

/** Where `remotePush` sends a current branch that follows something (`origin/main`); `null` if that is not known. */
export function remotePushTarget(repo: string): Promise<string | null> {
  return invoke<string | null>("remote_push_target", { repo });
}

export function remoteDeleteBranch(repo: string, remote: string, name: string): Promise<void> {
  return invoke("remote_delete_branch", { repo, remote, name });
}

export function remotePushTag(repo: string, remote: string, name: string): Promise<void> {
  return invoke("remote_push_tag", { repo, remote, name });
}

export function remoteDeleteTag(repo: string, remote: string, name: string): Promise<void> {
  return invoke("remote_delete_tag", { repo, remote, name });
}

/** Stops the fetch, pull, push or clone that is running on `repo` (for a clone: its destination folder). */
export function cancelNetwork(repo: string): Promise<void> {
  return invoke("cancel_network", { repo });
}

/** Answers a question of git (a password...); `null` cancels it. */
export function askpassAnswer(id: number, answer: string | null): Promise<void> {
  return invoke("askpass_answer", { id, answer });
}

/** A step in the life of a git command (mirrors `CommandEvent` in crates/git). */
export type GitCommandEvent =
  | { kind: "started"; id: number; repo: string | null; command: string; readOnly: boolean }
  | { kind: "progress"; id: number; line: string }
  | { kind: "finished"; id: number; ok: boolean; cancelled: boolean; code: number | null; millis: number; error: string | null };

/** Calls `onEvent` for every git command that starts, progresses and ends. Returns the way to stop. */
export async function onGitCommand(onEvent: (event: GitCommandEvent) => void): Promise<() => void> {
  if (!inTauri()) return () => {};
  return listen<GitCommandEvent>("git-command", (e) => onEvent(e.payload));
}

/** Calls `onAsk` whenever git asks the user something. Returns the way to stop. */
export async function onAskpassRequest(onAsk: (request: AskpassRequest) => void): Promise<() => void> {
  if (!inTauri()) return () => {};
  return listen<AskpassRequest>("askpass-request", (e) => onAsk(e.payload));
}
