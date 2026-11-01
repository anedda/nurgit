import { describe, expect, it } from "vitest";
import type { GitCommandEvent } from "../api";
import { applyEvent, cancellable, duration, listed, MAX_ENTRIES, toShow, type Entry } from "./gitActivity";

const ROOT = "/home/u/repo";
const started = (id: number, command = "git push", readOnly = false, repo: string | null = ROOT): GitCommandEvent => ({ kind: "started", id, repo, command, readOnly });
const finished = (id: number, over: Partial<Extract<GitCommandEvent, { kind: "finished" }>> = {}): GitCommandEvent => ({ kind: "finished", id, ok: true, cancelled: false, code: 0, millis: 2000, error: null, ...over });

describe("applyEvent", () => {
  it("follows a command from its start to its end", () => {
    let e = applyEvent([], started(1), ROOT, 100);
    expect(e).toMatchObject([{ id: 1, state: "running", line: null, startedAt: 100 }]);
    e = applyEvent(e, { kind: "progress", id: 1, line: "Receiving objects: 40%" }, ROOT, 200);
    expect(e[0].line).toBe("Receiving objects: 40%");
    e = applyEvent(e, finished(1), ROOT, 300);
    expect(e[0]).toMatchObject({ state: "ok", millis: 2000, endedAt: 300 });
  });

  it("tells a failure and a cancellation from a success", () => {
    let e = applyEvent([], started(1), ROOT, 0);
    e = applyEvent(e, finished(1, { ok: false, code: 128, error: "fatal: nope" }), ROOT, 5);
    expect(e[0]).toMatchObject({ state: "failed", error: "fatal: nope" });
    e = applyEvent(e, started(2), ROOT, 6);
    e = applyEvent(e, finished(2, { ok: false, cancelled: true, code: null }), ROOT, 7);
    expect(e[1].state).toBe("cancelled");
  });

  it("only keeps the commands of this repository", () => {
    expect(applyEvent([], started(1, "git x", false, "/other/repo"), ROOT, 0)).toEqual([]);
    expect(applyEvent([], started(2, "git x", false, null), ROOT, 0)).toEqual([]);
    expect(applyEvent([], started(3, "git x", false, ROOT + "/sub"), ROOT, 0)).toHaveLength(1);
    // A sibling folder with the same beginning is not this repository.
    expect(applyEvent([], started(4, "git x", false, ROOT + "-other"), ROOT, 0)).toEqual([]);
  });

  it("ignores the news of a command it never saw", () => {
    const e = applyEvent([], { kind: "progress", id: 9, line: "x" }, ROOT, 0);
    expect(e).toEqual([]);
    expect(applyEvent([], finished(9), ROOT, 0)).toEqual([]);
  });

  it("drops the oldest past the limit", () => {
    let e: Entry[] = [];
    for (let i = 1; i <= MAX_ENTRIES + 5; i++) e = applyEvent(e, started(i), ROOT, i);
    expect(e).toHaveLength(MAX_ENTRIES);
    expect(e[0].id).toBe(6);
  });
});

describe("listed and toShow", () => {
  const make = (over: Partial<Entry>): Entry => ({ id: 1, command: "git push", readOnly: false, startedAt: 0, endedAt: null, line: null, state: "running", millis: null, error: null, ...over });

  it("hides the read-only commands unless asked", () => {
    const all = [make({ id: 1 }), make({ id: 2, readOnly: true })];
    expect(listed(all, false).map((e) => e.id)).toEqual([1]);
    expect(listed(all, true).map((e) => e.id)).toEqual([1, 2]);
  });

  it("shows a running command only after a short wait, so the quick ones do not flash", () => {
    const e = [make({ startedAt: 1000 })];
    expect(toShow(e, 1200, new Set())).toEqual([]);
    expect(toShow(e, 1600, new Set())).toHaveLength(1);
  });

  it("never shows a read-only command by itself", () => {
    expect(toShow([make({ readOnly: true, startedAt: 0 })], 99999, new Set())).toEqual([]);
  });

  it("keeps a failure until it is closed, and a long success for a moment", () => {
    const failed = make({ id: 1, state: "failed", endedAt: 10, millis: 100, error: "x" });
    expect(toShow([failed], 100000, new Set())).toHaveLength(1);
    expect(toShow([failed], 100000, new Set([1]))).toEqual([]);
    // Closed while it ran: it stays closed.
    expect(toShow([make({ id: 4, startedAt: 0 })], 9000, new Set([4]))).toEqual([]);
    const ok = make({ id: 2, state: "ok", endedAt: 5000, millis: 3000 });
    expect(toShow([ok], 5500, new Set())).toHaveLength(1);
    expect(toShow([ok], 9000, new Set())).toEqual([]);
    // One that was quick was never shown, and does not appear at the end.
    expect(toShow([make({ id: 3, state: "ok", endedAt: 5000, millis: 80 })], 5100, new Set())).toEqual([]);
  });
});

describe("cancellable", () => {
  it("is for the commands that talk to a server", () => {
    for (const c of ["git fetch --progress --prune --all", "git pull --progress --ff-only", "git push --progress -- origin main", "git clone x y"]) expect(cancellable(c)).toBe(true);
    for (const c of ["git commit -m x", "git pushy", "git status"]) expect(cancellable(c)).toBe(false);
  });
});

describe("duration", () => {
  it("says seconds, then minutes", () => {
    expect(duration(0)).toBe("0 s");
    expect(duration(3400)).toBe("3 s");
    expect(duration(80_000)).toBe("1 min 20 s");
    expect(duration(-5)).toBe("0 s");
  });
});
