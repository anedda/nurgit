// Branches, tags, stashes and the actions on a commit.
import { invoke } from "@tauri-apps/api/core";
import type { Outcome } from "./merge";

export interface BranchRef {
  name: string;
  oid: string;
  current: boolean;
  upstream: string | null;
  ahead: number;
  behind: number;
  /** The upstream is set but no longer exists. */
  gone: boolean;
}

export interface RemoteBranchRef {
  remote: string;
  /** With the remote in front: `origin/main`. */
  name: string;
  oid: string;
}

export interface TagRef {
  name: string;
  oid: string;
  annotated: boolean;
}

export interface StashRef {
  index: number;
  oid: string;
  message: string;
}

export interface RefList {
  /** The branch HEAD is on; `null` when HEAD is detached. */
  head: string | null;
  branches: BranchRef[];
  remotes: RemoteBranchRef[];
  tags: TagRef[];
  stashes: StashRef[];
}

export type ResetMode = "soft" | "mixed" | "hard";

export function refsList(repo: string): Promise<RefList> {
  return invoke<RefList>("refs_list", { repo });
}

export function branchCreate(repo: string, name: string, start: string | null, switchTo: boolean): Promise<void> {
  return invoke("branch_create", { repo, name, start, switch: switchTo });
}

export function branchSwitch(repo: string, name: string): Promise<void> {
  return invoke("branch_switch", { repo, name });
}

/** Checks out `origin/feature`, creating the local branch that tracks it. */
export function branchSwitchRemote(repo: string, name: string): Promise<void> {
  return invoke("branch_switch_remote", { repo, name });
}

export function switchDetached(repo: string, oid: string): Promise<void> {
  return invoke("switch_detached", { repo, oid });
}

export function branchRename(repo: string, oldName: string, newName: string): Promise<void> {
  return invoke("branch_rename", { repo, old: oldName, new: newName });
}

/** The branch follows the remote branch `upstream` (`origin/main`); with `null` it stops following one. */
export function branchSetUpstream(repo: string, name: string, upstream: string | null): Promise<void> {
  return invoke("branch_set_upstream", { repo, name, upstream });
}

/** Without `force`, a branch with commits that are on no other branch is refused (`err.branch.notMerged`). */
export function branchDelete(repo: string, name: string, force: boolean): Promise<void> {
  return invoke("branch_delete", { repo, name, force });
}

/** With a message the tag is annotated. */
export function tagCreate(repo: string, name: string, target: string | null, message: string | null): Promise<void> {
  return invoke("tag_create", { repo, name, target, message });
}

export function tagDelete(repo: string, name: string): Promise<void> {
  return invoke("tag_delete", { repo, name });
}

export function stashPush(repo: string, message: string | null, untracked: boolean): Promise<void> {
  return invoke("stash_push", { repo, message, untracked });
}

export function stashApply(repo: string, index: number): Promise<void> {
  return invoke("stash_apply", { repo, index });
}

export function stashPop(repo: string, index: number): Promise<void> {
  return invoke("stash_pop", { repo, index });
}

export function stashDrop(repo: string, index: number): Promise<void> {
  return invoke("stash_drop", { repo, index });
}

/** Several commits, the oldest first, one after the other on top of HEAD (a conflict stops at that one). */
export function cherryPickMany(repo: string, oids: string[]): Promise<Outcome> {
  return invoke<Outcome>("cherry_pick_many", { repo, oids });
}

export function cherryPick(repo: string, oid: string): Promise<Outcome> {
  return invoke<Outcome>("cherry_pick", { repo, oid });
}

export function revertCommit(repo: string, oid: string): Promise<Outcome> {
  return invoke<Outcome>("revert_commit", { repo, oid });
}

export function resetTo(repo: string, oid: string, mode: ResetMode): Promise<void> {
  return invoke("reset_to", { repo, oid, mode });
}
