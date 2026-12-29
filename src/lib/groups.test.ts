import { describe, expect, it } from "vitest";
import type { Status, StatusEntry } from "../api";
import { firstItem, groupStatus, reselect } from "./groups";

const base = { origPath: null, index: null, worktree: null, conflict: null, untracked: false, submodule: false };
const e = (path: string, over: Partial<StatusEntry>): StatusEntry => ({ path, ...base, ...over });
const status = (entries: StatusEntry[]): Status => ({
  branch: { oid: null, head: "main", detached: false, upstream: null, ahead: null, behind: null },
  entries,
});

describe("groupStatus", () => {
  it("separa in conflitti, in staging, modificati e non tracciati, in quest'ordine", () => {
    const groups = groupStatus(
      status([
        e("u.txt", { untracked: true }),
        e("w.txt", { worktree: "modified" }),
        e("s.txt", { index: "added" }),
        e("c.txt", { conflict: "bothModified" }),
      ]),
    );
    expect(groups.map((g) => g.key)).toEqual(["conflicts", "staged", "unstaged", "untracked"]);
    expect(groups.map((g) => g.files[0].letter)).toEqual(["U", "A", "M", "?"]);
  });

  it("tiene anche gli elenchi vuoti, tranne quello dei conflitti", () => {
    const always = ["staged", "unstaged", "untracked"];
    expect(groupStatus(status([])).map((g) => [g.key, g.files.length])).toEqual(always.map((k) => [k, 0]));
    expect(groupStatus(status([e("a", { worktree: "deleted" })])).map((g) => g.key)).toEqual(always);
  });

  it("un file in staging e poi modificato di nuovo sta in due elenchi, con confronti diversi", () => {
    const groups = groupStatus(status([e("both.txt", { index: "modified", worktree: "modified" })]));
    expect(groups.flatMap((g) => g.files.map((f) => [g.key, f.area, f.key]))).toEqual([
      ["staged", "staged", "staged:both.txt"],
      ["unstaged", "unstaged", "unstaged:both.txt"],
    ]);
  });

  it("ordina per percorso dentro ogni elenco", () => {
    const g = groupStatus(status([e("b", { worktree: "modified" }), e("a/z", { worktree: "modified" }), e("a", { worktree: "modified" })]));
    expect(g[1].files.map((f) => f.path)).toEqual(["a", "a/z", "b"]);
  });

  it("un conflitto non compare anche tra le modifiche, un non tracciato guarda l'albero di lavoro", () => {
    const g = groupStatus(status([e("c", { conflict: "bothAdded" }), e("n", { untracked: true })]));
    expect(g.flatMap((x) => x.files).map((f) => [f.path, f.area, f.conflict, f.untracked])).toEqual([
      ["c", "unstaged", true, false],
      ["n", "unstaged", false, true],
    ]);
  });

  it("le lettere seguono il tipo di modifica", () => {
    const g = groupStatus(
      status([
        e("r", { index: "renamed", origPath: "old" }),
        e("d", { index: "deleted" }),
        e("t", { index: "typeChanged" }),
        e("c", { index: "copied" }),
      ]),
    );
    expect(g[0].files.map((f) => f.letter)).toEqual(["C", "D", "R", "T"]);
    expect(g[0].files.find((f) => f.path === "r")?.origPath).toBe("old");
  });
});

describe("reselect", () => {
  const groups = groupStatus(status([e("a", { index: "added" }), e("b", { worktree: "modified" })]));

  it("senza selezione prende il primo file", () => {
    expect(reselect(groups, null)?.path).toBe("a");
    expect(firstItem([])).toBeNull();
    expect(firstItem(groupStatus(status([])))).toBeNull();
    expect(firstItem(groupStatus(status([e("w", { worktree: "modified" })])))?.path).toBe("w");
  });

  it("tiene lo stesso file nello stesso elenco", () => {
    expect(reselect(groups, { key: "unstaged:b", path: "b" })?.key).toBe("unstaged:b");
  });

  it("segue il file se è passato in un altro elenco", () => {
    // `b` was staged: it is no longer in the unstaged list
    const after = groupStatus(status([e("a", { index: "added" }), e("b", { index: "modified" })]));
    expect(reselect(after, { key: "unstaged:b", path: "b" })?.key).toBe("staged:b");
  });

  it("se il file non c'è più ripiega sul primo", () => {
    expect(reselect(groups, { key: "unstaged:gone", path: "gone" })?.path).toBe("a");
    expect(reselect([], { key: "x", path: "x" })).toBeNull();
  });
});
