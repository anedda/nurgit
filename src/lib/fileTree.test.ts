import { describe, expect, it } from "vitest";
import type { StatusEntry } from "../api";
import { ancestorsOf, buildTree, commitMarks, fileMarks, filterPaths, flattenTree, foldersWithMarks, formatBytes, windowOf } from "./fileTree";

const paths = ["README.md", "src/main.rs", "src/deep/er/lib.rs", "docs/a.md", "Docs/b.md", "src/Zeta.rs", "zz.txt"];
const names = (rows: ReturnType<typeof flattenTree>) => rows.map((r) => `${"  ".repeat(r.depth)}${r.name}${r.kind === "folder" ? "/" : ""}`);
const none = new Set<string>();

describe("buildTree", () => {
  it("puts the files in their folders and counts them at every depth", () => {
    const t = buildTree(paths);
    expect([...t.folders.keys()].sort()).toEqual(["Docs", "docs", "src"]);
    expect(t.files.sort()).toEqual(["README.md", "zz.txt"]);
    expect(t.folders.get("src")!.count).toBe(3);
    expect(t.folders.get("src")!.folders.get("deep")!.folders.get("er")!.path).toBe("src/deep/er");
  });

  it("takes a path ending in a slash for a folder with nothing in it", () => {
    const t = buildTree(["lib/", "a.txt"]);
    expect(t.folders.get("lib")!.count).toBe(0);
    expect(t.files).toEqual(["a.txt"]);
  });

  it("copes with an empty list", () => {
    const t = buildTree([]);
    expect(t.folders.size + t.files.length).toBe(0);
  });
});

describe("flattenTree", () => {
  it("shows only the first level when nothing is open: folders first, then files, by name in any case (the capital first when only that differs)", () => {
    expect(names(flattenTree(buildTree(paths), { open: none }))).toEqual(["Docs/", "docs/", "src/", "README.md", "zz.txt"]);
  });

  it("shows what is in the folders that are open", () => {
    const rows = flattenTree(buildTree(paths), { open: new Set(["src", "src/deep"]) });
    expect(names(rows)).toEqual(["Docs/", "docs/", "src/", "  deep/", "    er/", "  main.rs", "  Zeta.rs", "README.md", "zz.txt"]);
    const main = rows.find((r) => r.path === "src/main.rs")!;
    expect(main.kind).toBe("file");
    expect(main.depth).toBe(1);
  });

  it("opens everything when asked", () => {
    const rows = flattenTree(buildTree(paths), { open: none, openAll: true });
    expect(rows.some((r) => r.path === "src/deep/er/lib.rs")).toBe(true);
    expect(rows.filter((r) => r.kind === "folder").every((r) => r.kind === "folder" && r.open)).toBe(true);
  });

  it("says whether a folder is open and how many files it holds", () => {
    const rows = flattenTree(buildTree(paths), { open: new Set(["src"]) });
    const src = rows.find((r) => r.path === "src")!;
    expect(src.kind === "folder" && src.open && src.count).toBe(3);
  });
});

describe("filterPaths", () => {
  it("keeps the paths that contain the text, in any case, and all of them for an empty one", () => {
    expect(filterPaths(paths, "MAIN")).toEqual(["src/main.rs"]);
    expect(filterPaths(paths, "src/")).toEqual(["src/main.rs", "src/deep/er/lib.rs", "src/Zeta.rs"]);
    expect(filterPaths(paths, "  ")).toEqual(paths);
    expect(filterPaths(paths, "zzzz")).toEqual([]);
  });
});

describe("ancestorsOf", () => {
  it("gives the folders from the top", () => {
    expect(ancestorsOf("a/b/c.txt")).toEqual(["a", "a/b"]);
    expect(ancestorsOf("c.txt")).toEqual([]);
  });
});

const entry = (path: string, over: Partial<StatusEntry>): StatusEntry => ({
  path, origPath: null, index: null, worktree: null, conflict: null, untracked: false, submodule: false, ...over,
});

describe("fileMarks", () => {
  it("picks one letter for a file: a conflict, then the disk, then the index, then new", () => {
    const m = fileMarks([
      entry("c", { conflict: "bothModified" }),
      entry("w", { worktree: "modified", index: "added" }),
      entry("i", { index: "renamed" }),
      entry("n", { untracked: true }),
      entry("d", { worktree: "deleted" }),
      entry("t", { worktree: "typeChanged" }),
    ]);
    expect(Object.fromEntries(m)).toEqual({ c: "U", w: "M", i: "R", n: "?", d: "D", t: "M" });
  });

  it("gives nothing for an entry with no state", () => {
    expect(fileMarks([entry("x", {})]).size).toBe(0);
  });
});

describe("foldersWithMarks", () => {
  it("is every folder above a marked file", () => {
    const s = foldersWithMarks(new Map([["a/b/c.txt", "M"], ["top.txt", "?"]]));
    expect([...s].sort()).toEqual(["a", "a/b"]);
  });
});

describe("windowOf", () => {
  it("is the visible rows and a few around", () => {
    expect(windowOf(0, 100, 1000, 20, 2)).toEqual({ first: 0, last: 7 });
    expect(windowOf(400, 100, 1000, 20, 2)).toEqual({ first: 18, last: 27 });
    expect(windowOf(0, 100, 3, 20, 2)).toEqual({ first: 0, last: 3 });
  });
});

describe("formatBytes", () => {
  it("writes a size for people", () => {
    expect(formatBytes(0)).toBe("0 B");
    expect(formatBytes(812)).toBe("812 B");
    expect(formatBytes(3500)).toBe("3.4 KB");
    expect(formatBytes(120 * 1024)).toBe("120 KB");
    expect(formatBytes(1.5 * 1024 * 1024)).toBe("1.5 MB");
  });
});

describe("commitMarks", () => {
  it("marks what a commit added, changed or renamed, and leaves out what it deleted", () => {
    const marks = commitMarks([
      { path: "a.txt", status: "A" },
      { path: "b.txt", status: "M" },
      { path: "c.txt", status: "R" },
      { path: "d.txt", status: "C" },
      { path: "e.txt", status: "T" },
      { path: "gone.txt", status: "D" },
    ]);
    expect(Object.fromEntries(marks)).toEqual({ "a.txt": "A", "b.txt": "M", "c.txt": "R", "d.txt": "A", "e.txt": "M" });
  });

  it("ignores a status it does not know", () => {
    expect(commitMarks([{ path: "x", status: "?" }]).size).toBe(0);
  });
});
