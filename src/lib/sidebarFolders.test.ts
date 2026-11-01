import { describe, expect, it } from "vitest";
import { foldersOf, withFolders } from "./sidebarFolders";

describe("sidebar folders kept by repository", () => {
  it("reads back what was written for a repository, and nothing for another", () => {
    const all = withFolders({}, "/r/a", new Map([["branches:feature", true], ["remotes:origin", false]]));
    expect([...foldersOf(all, "/r/a")]).toEqual([["branches:feature", true], ["remotes:origin", false]]);
    expect(foldersOf(all, "/r/b").size).toBe(0);
  });

  it("ignores what it did not write", () => {
    expect(foldersOf(null, "/r/a").size).toBe(0);
    expect(foldersOf([1, 2], "/r/a").size).toBe(0);
    expect([...foldersOf({ "/r/a": { "branches:x": "yes", "branches:y": true } }, "/r/a")]).toEqual([["branches:y", true]]);
  });

  it("keeps only the repositories used last", () => {
    let all: unknown = {};
    for (const r of ["/1", "/2", "/3"]) all = withFolders(all, r, new Map([["branches:f", true]]), 2);
    expect(Object.keys(all as object)).toEqual(["/2", "/3"]);
    all = withFolders(all, "/2", new Map(), 2);
    all = withFolders(all, "/4", new Map(), 2);
    expect(Object.keys(all as object)).toEqual(["/2", "/4"]);
  });
});
