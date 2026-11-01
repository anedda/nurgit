// Opening, cloning and creating repositories, the status, the identity of the commits, the external diff tool.
import { invoke } from "@tauri-apps/api/core";
import { diffTool } from "../settings";
import type { Area } from "./diff";

/** Opens the diff of a file in the external tool of the settings: of a commit if `oid` is given, else of the staged or unstaged changes. */
export function openDifftool(repo: string, path: string, what: { area: Area } | { oid: string }): Promise<void> {
  return invoke<void>("open_difftool", {
    repo,
    path,
    area: "area" in what ? what.area : null,
    oid: "oid" in what ? what.oid : null,
    tool: diffTool(),
  });
}

/** Who the commits are from (the global configuration of git); null when not set. */
export interface GitIdentity {
  name: string | null;
  email: string | null;
}

export function gitIdentity(): Promise<GitIdentity> {
  return invoke<GitIdentity>("git_identity");
}

export function setGitIdentity(identity: GitIdentity): Promise<void> {
  return invoke<void>("set_git_identity", { identity });
}

/** The identity of one repository: what its own configuration sets, and what git would write in a commit made there. */
export interface RepoIdentity {
  local: GitIdentity;
  effective: GitIdentity;
}

export function repoIdentity(repo: string): Promise<RepoIdentity> {
  return invoke<RepoIdentity>("repo_identity", { repo });
}

/** Saves the name and the email in the repository only; an empty one gives that part back to the global configuration. */
export function setRepoIdentity(repo: string, identity: GitIdentity): Promise<void> {
  return invoke<void>("set_repo_identity", { repo, identity });
}

/** Mirrors `RepoInfo` in crates/git. */
export interface RepoInfo {
  root: string;
  name: string;
}

export type Change = "modified" | "added" | "deleted" | "renamed" | "copied" | "typeChanged";
export type Conflict = "bothModified" | "bothAdded" | "bothDeleted" | "addedByUs" | "addedByThem" | "deletedByUs" | "deletedByThem";

/** Mirrors `StatusEntry` in crates/git. */
export interface StatusEntry {
  path: string;
  origPath: string | null;
  index: Change | null;
  worktree: Change | null;
  conflict: Conflict | null;
  untracked: boolean;
  submodule: boolean;
}

/** Mirrors `Status` in crates/git. */
export interface Status {
  branch: {
    oid: string | null;
    head: string | null;
    detached: boolean;
    upstream: string | null;
    ahead: number | null;
    behind: number | null;
  };
  entries: StatusEntry[];
}

/** Clones `url` into the folder `dest` (new or empty) and opens it. A password is asked in the window; `cancelNetwork` stops it. */
export function cloneRepository(url: string, dest: string): Promise<RepoInfo> {
  return invoke<RepoInfo>("clone_repository", { url, dest });
}

/** Starts a repository in the folder (created if missing). */
export function initRepository(path: string): Promise<RepoInfo> {
  return invoke<RepoInfo>("init_repository", { path });
}

/** Finds the repository that contains `path`; rejects with a `CodedError` (`err.git.notARepository`) if there is none. */
export function openRepository(path: string): Promise<RepoInfo> {
  return invoke<RepoInfo>("open_repository", { path });
}

export function gitStatus(repo: string): Promise<Status> {
  return invoke<Status>("git_status", { repo });
}
