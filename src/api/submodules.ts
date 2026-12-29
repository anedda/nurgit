// Submodules: the repositories inside a repository.
import { invoke } from "@tauri-apps/api/core";

/** `missing`: never downloaded; `moved`: at another commit than the one recorded; `conflict`: a merge left two. */
export type SubmoduleState = "missing" | "current" | "moved" | "conflict";

export interface Submodule {
  name: string;
  path: string;
  url: string;
  /** The branch that "update to the latest" follows, when `.gitmodules` says one. */
  branch: string | null;
  /** The commit this repository records. */
  recorded: string | null;
  /** The commit checked out in it. */
  head: string | null;
  state: SubmoduleState;
}

export function submodulesList(repo: string): Promise<Submodule[]> {
  return invoke<Submodule[]>("submodules_list", { repo });
}

/** Downloads a submodule (all of them with `null`) if needed and takes it to the commit recorded. */
export function submoduleUpdate(repo: string, path: string | null): Promise<void> {
  return invoke("submodule_update", { repo, path });
}

/** Takes a submodule to the last commit of its branch on the server. */
export function submoduleAdvance(repo: string, path: string): Promise<void> {
  return invoke("submodule_advance", { repo, path });
}

/** Takes the address in `.gitmodules` as the one to download from. */
export function submoduleSync(repo: string, path: string): Promise<void> {
  return invoke("submodule_sync", { repo, path });
}

export function submoduleAdd(repo: string, url: string, path: string): Promise<void> {
  return invoke("submodule_add", { repo, url, path });
}

export function submoduleRemove(repo: string, path: string): Promise<void> {
  return invoke("submodule_remove", { repo, path });
}
