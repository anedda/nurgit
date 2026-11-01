/** The git commands of a repository, as the window follows them: which are running, which ended and how. */
import type { GitCommandEvent } from "../api";

/** The most commands kept: the oldest are dropped. */
export const MAX_ENTRIES = 200;
/** A command shows in the popup only after this long: the quick ones come and go without a flash. */
export const SHOW_AFTER_MS = 500;
/** How long a command that went well stays in the popup after it ends. */
export const LINGER_MS = 1500;

export type EntryState = "running" | "ok" | "failed" | "cancelled";

export interface Entry {
  id: number;
  /** As it would be typed: `git push origin main`. */
  command: string;
  /** It only looks at the repository (a status, a log): the popup hides it unless asked. */
  readOnly: boolean;
  startedAt: number;
  endedAt: number | null;
  /** The last thing git said while it worked. */
  line: string | null;
  state: EntryState;
  millis: number | null;
  error: string | null;
}

const inRepo = (root: string, repo: string | null): boolean =>
  repo !== null && (repo === root || repo.startsWith(root + "/") || repo.startsWith(root + "\\"));

/** The entries after an event. Only the commands of this repository count; an event of a command not known is ignored. */
export function applyEvent(entries: readonly Entry[], event: GitCommandEvent, root: string, now: number): Entry[] {
  if (event.kind === "started") {
    if (!inRepo(root, event.repo)) return entries as Entry[];
    const next: Entry = { id: event.id, command: event.command, readOnly: event.readOnly, startedAt: now, endedAt: null, line: null, state: "running", millis: null, error: null };
    const all = [...entries, next];
    return all.length > MAX_ENTRIES ? all.slice(all.length - MAX_ENTRIES) : all;
  }
  if (!entries.some((e) => e.id === event.id)) return entries as Entry[];
  return entries.map((e) => {
    if (e.id !== event.id) return e;
    if (event.kind === "progress") return { ...e, line: event.line };
    return {
      ...e,
      endedAt: now,
      millis: event.millis,
      error: event.error,
      state: event.cancelled ? "cancelled" : event.ok ? "ok" : "failed",
    };
  });
}

/** The entries to list: the ones that change something or use the network, and the read-only ones when asked. */
export const listed = (entries: readonly Entry[], withReads: boolean): Entry[] => (withReads ? [...entries] : entries.filter((e) => !e.readOnly));

/** What the popup shows by itself: the commands that have been running for a while, and the ones that failed (until closed). */
export function toShow(entries: readonly Entry[], now: number, dismissed: ReadonlySet<number>): Entry[] {
  return entries.filter((e) => {
    if (e.readOnly || dismissed.has(e.id)) return false;
    if (e.state === "running") return now - e.startedAt >= SHOW_AFTER_MS;
    if (e.state === "failed") return true;
    // One that went well stays a moment, only if it was shown while it ran.
    return e.state === "ok" && e.endedAt !== null && e.millis !== null && e.millis >= SHOW_AFTER_MS && now - e.endedAt < LINGER_MS;
  });
}

/** A command that Cancel can stop: the ones that talk to a server. */
export const cancellable = (command: string): boolean => /^git (fetch|pull|push|clone)( |$)/.test(command);

/** "3 s", "1 min 20 s": how long a command has been running or took. */
export function duration(ms: number): string {
  const s = Math.max(0, Math.floor(ms / 1000));
  if (s < 60) return `${s} s`;
  return `${Math.floor(s / 60)} min ${s % 60} s`;
}
