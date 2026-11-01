import { describe, expect, it } from "vitest";
import type { RefList } from "../api";
import { branchesAt, buildSections, historyKey, mergeableAt, refOid, remoteTitle } from "./sections";

const refs: RefList = {
  head: "main",
  branches: [{ name: "main", oid: "aaa", current: true, upstream: null, ahead: 0, behind: 0, gone: false }],
  remotes: [{ remote: "origin", name: "origin/main", oid: "bbb" }],
  tags: [{ name: "v1", oid: "ccc", annotated: true }],
  stashes: [{ index: 0, oid: "ddd", message: "wip" }],
};

describe("refOid", () => {
  it("finds the commit of a branch, a remote branch, a tag and a stash", () => {
    expect(refOid(refs, "branches", "main")).toBe("aaa");
    expect(refOid(refs, "remotes", "origin/main")).toBe("bbb");
    expect(refOid(refs, "tags", "v1")).toBe("ccc");
    expect(refOid(refs, "stashes", "0")).toBe("ddd");
  });

  it("is null for a name that is not there, an unknown section or no references", () => {
    expect(refOid(refs, "branches", "gone")).toBeNull();
    expect(refOid(refs, "other", "main")).toBeNull();
    expect(refOid(null, "branches", "main")).toBeNull();
  });
});

describe("branchesAt", () => {
  const two: RefList = {
    ...refs,
    branches: [
      { name: "main", oid: "aaa", current: true, upstream: null, ahead: 0, behind: 0, gone: false },
      { name: "topic", oid: "aaa", current: false, upstream: null, ahead: 0, behind: 0, gone: false },
      { name: "old", oid: "zzz", current: false, upstream: null, ahead: 0, behind: 0, gone: false },
    ],
  };

  it("lists the local branches on a commit, and nothing for a commit without one", () => {
    expect(branchesAt(two, "aaa").map((b) => b.name)).toEqual(["main", "topic"]);
    expect(branchesAt(two, "bbb")).toEqual([]);
    expect(branchesAt(null, "aaa")).toEqual([]);
  });
});

const t = (key: string, params?: Record<string, unknown>) => (params ? `${key} ${JSON.stringify(params)}` : key);

describe("buildSections", () => {
  const withTracking: RefList = {
    ...refs,
    branches: [
      { name: "main", oid: "aaa", current: true, upstream: "origin/main", ahead: 2, behind: 1, gone: false },
      { name: "old", oid: "bbb", current: false, upstream: "origin/old", ahead: 0, behind: 0, gone: true },
      { name: "plain", oid: "ccc", current: false, upstream: null, ahead: 0, behind: 0, gone: false },
    ],
  };
  const remotes = [{ name: "origin", url: "https://example.org/r.git", pushUrl: null }];

  it("makes the four sections in order, with what each one lists", () => {
    const sections = buildSections(withTracking, t, remotes);
    expect(sections.map((s) => s.key)).toEqual(["branches", "remotes", "tags", "stashes"]);
    expect(sections[0].entries?.map((e) => e.id)).toEqual(["main", "old", "plain"]);
    expect(sections[1].entries?.map((e) => e.id)).toEqual(["origin/main"]);
    expect(sections[2].entries?.map((e) => e.id)).toEqual(["v1"]);
    expect(sections[3].entries?.map((e) => e.label)).toEqual(["wip"]);
  });

  it("marks the current branch and shows how far it is from its upstream, or that the upstream is gone", () => {
    const [main, old, plain] = buildSections(withTracking, t, remotes)[0].entries!;
    expect(main.current).toBe(true);
    expect(main.badge).toBe("↑2↓1");
    expect(old.badge).toBe("×");
    expect(plain.badge).toBeUndefined();
  });

  it("gives the remote branches the address of their remote, and the folder of a remote too", () => {
    const remotesSection = buildSections(withTracking, t, remotes)[1];
    expect(remotesSection.entries?.[0].title).toBe("origin/main — https://example.org/r.git");
    expect(remotesSection.folderTitle?.("origin")).toBe("origin — https://example.org/r.git");
    expect(remotesSection.folderTitle?.("elsewhere")).toBeUndefined();
  });

  it("gives empty sections for no references at all", () => {
    const sections = buildSections(null, t);
    expect(sections.map((s) => s.entries?.length)).toEqual([0, 0, 0, 0]);
  });
});

describe("remoteTitle", () => {
  it("adds where pushing goes when it is another place", () => {
    const remotes = [{ name: "origin", url: "a", pushUrl: "b" }, { name: "same", url: "a", pushUrl: "a" }, { name: "empty", url: "", pushUrl: null }];
    expect(remoteTitle(remotes, "origin")).toBe("origin — a\n↑ b");
    expect(remoteTitle(remotes, "same")).toBe("same — a");
    expect(remoteTitle(remotes, "empty")).toBeUndefined();
    expect(remoteTitle(remotes, "none")).toBeUndefined();
  });
});

describe("historyKey", () => {
  const status = { branch: { oid: "o1", head: "main", upstream: "origin/main", ahead: 0, behind: 0 } } as unknown as Parameters<typeof historyKey>[0];

  it("changes with the commit of HEAD, the branch, the references and an explicit request", () => {
    const base = historyKey(status, refs, 0);
    expect(historyKey(status, refs, 0)).toBe(base);
    expect(historyKey(status, refs, 1)).not.toBe(base);
    const moved = { ...status, branch: { ...status!.branch, oid: "o2" } } as unknown as typeof status;
    expect(historyKey(moved, refs, 0)).not.toBe(base);
    const newTag = { ...refs, tags: [...refs.tags, { name: "v2", oid: "eee", annotated: false }] };
    expect(historyKey(status, newTag, 0)).not.toBe(base);
  });

  it("works before anything is read", () => {
    expect(historyKey(null, null, 0)).toBe("||||||0");
  });
});

describe("mergeableAt", () => {
  const list: RefList = {
    ...refs,
    head: "main",
    branches: [
      { name: "main", oid: "aaa", current: true, upstream: null, ahead: 0, behind: 0, gone: false },
      { name: "topic", oid: "aaa", current: false, upstream: null, ahead: 0, behind: 0, gone: false },
      { name: "other", oid: "zzz", current: false, upstream: null, ahead: 0, behind: 0, gone: false },
    ],
    remotes: [
      { remote: "origin", name: "origin/topic", oid: "aaa" },
      { remote: "origin", name: "origin/far", oid: "yyy" },
    ],
  };

  it("lists the local branches on the commit, but the one checked out, and then the remote ones", () => {
    expect(mergeableAt(list, "aaa")).toEqual(["topic", "origin/topic"]);
  });

  it("is empty for a commit with no branch, or with only the one checked out", () => {
    expect(mergeableAt(list, "nothing")).toEqual([]);
    expect(mergeableAt({ ...list, branches: [list.branches[0]], remotes: [] }, "aaa")).toEqual([]);
    expect(mergeableAt(null, "aaa")).toEqual([]);
  });
});
