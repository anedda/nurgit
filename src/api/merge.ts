// Merge, rebase, the operation waiting on conflicts, and the resolution of the conflicts.
import { invoke } from "@tauri-apps/api/core";

/** What a merge, rebase, cherry-pick or revert came to. */
export type Outcome = "done" | "upToDate" | "conflicts";
export type OperationKind = "merge" | "rebase" | "cherryPick" | "revert";
export type MergeMode = "auto" | "noFastForward" | "fastForwardOnly" | "squash";
export type PullMode = "fastForwardOnly" | "merge" | "rebase" | "squash";

/** An operation that stopped and waits for the conflicts to be resolved. */
export interface Operation {
  kind: OperationKind;
  /** Rebase: the commit being applied (1-based) and how many there are. */
  step: number | null;
  total: number | null;
}

export type Segment =
  | { kind: "text"; lines: string[] }
  | { kind: "conflict"; ours: string[]; base: string[] | null; theirs: string[]; oursLabel: string; theirsLabel: string };

export interface ConflictFile {
  path: string;
  segments: Segment[];
  conflicts: number;
  crlf: boolean;
}

/** What to put in place of one conflict. */
export type Choice = { kind: "ours" } | { kind: "theirs" } | { kind: "both" } | { kind: "custom"; text: string };
export type Resolution = "ours" | "theirs" | "delete";

export function operationState(repo: string): Promise<Operation | null> {
  return invoke<Operation | null>("operation_state", { repo });
}

export function mergeBranch(repo: string, target: string, mode: MergeMode): Promise<Outcome> {
  return invoke<Outcome>("merge_branch", { repo, target, mode });
}

export function rebaseOnto(repo: string, onto: string): Promise<Outcome> {
  return invoke<Outcome>("rebase_onto", { repo, onto });
}

/** A commit an interactive rebase would replay. */
export interface PlanCommit {
  oid: string;
  subject: string;
  /** The whole message, to start from when it is reworded. */
  message: string;
}

export type StepAction = "pick" | "reword" | "squash" | "fixup" | "drop";

/** One line of the plan; `message` only for `reword`. */
export interface RebaseStep {
  action: StepAction;
  oid: string;
  message: string | null;
}

/** The commits between `onto` and HEAD, the oldest first. */
export function rebasePlan(repo: string, onto: string): Promise<PlanCommit[]> {
  return invoke<PlanCommit[]>("rebase_plan", { repo, onto });
}

/** Replays the commits as the steps say (the same commits as `rebasePlan`, in the new order). */
export function rebaseInteractive(repo: string, onto: string, steps: RebaseStep[]): Promise<Outcome> {
  return invoke<Outcome>("rebase_interactive", { repo, onto, steps });
}

/** Finishes the operation once the conflicts are resolved (the merge commit gets `message`, or git's own). */
export function operationContinue(repo: string, message: string | null): Promise<Outcome> {
  return invoke<Outcome>("operation_continue", { repo, message });
}

export function operationAbort(repo: string): Promise<void> {
  return invoke("operation_abort", { repo });
}

/** Rebase only: drops the commit that conflicts. */
export function operationSkip(repo: string): Promise<Outcome> {
  return invoke<Outcome>("operation_skip", { repo });
}

export function mergeMessage(repo: string): Promise<string | null> {
  return invoke<string | null>("merge_message", { repo });
}

export function conflictRead(repo: string, path: string): Promise<ConflictFile> {
  return invoke<ConflictFile>("conflict_read", { repo, path });
}

/** One choice per conflict of the file, in order; the file is written and staged. */
export function conflictResolve(repo: string, path: string, choices: Choice[]): Promise<void> {
  return invoke("conflict_resolve", { repo, path, choices });
}

export function conflictResolveWhole(repo: string, path: string, resolution: Resolution): Promise<void> {
  return invoke("conflict_resolve_whole", { repo, path, resolution });
}
