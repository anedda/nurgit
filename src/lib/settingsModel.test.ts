import { describe, expect, it } from "vitest";
import { addRecent, recentTimes, baseName, folderNameFromUrl, joinPath, MAX_RECENT, removeRecent, sanitizeSettings } from "./settingsModel";

describe("sanitizeSettings", () => {
  it("falls back to the defaults for anything unexpected", () => {
    for (const raw of [null, undefined, 5, "x", [], {}]) {
      expect(sanitizeSettings(raw)).toEqual({ gitPath: null, theme: "auto", language: "auto", recent: [], recentAt: {}, diffView: "split", diffIgnoreSpace: false, diffWrap: false, diffContext: 3, diffTool: null, editor: null });
    }
  });
  it("keeps what is valid and drops the rest field by field", () => {
    const s = sanitizeSettings({ gitPath: "  /opt/git/bin/git ", theme: "dark", language: "it", recent: ["/a", 3, "", "/b"] });
    expect(s).toEqual({ gitPath: "/opt/git/bin/git", theme: "dark", language: "it", recent: ["/a", "/b"], recentAt: {}, diffView: "split", diffIgnoreSpace: false, diffWrap: false, diffContext: 3, diffTool: null, editor: null });
    expect(sanitizeSettings({ gitPath: "   ", theme: "purple", language: 4 })).toEqual({ gitPath: null, theme: "auto", language: "auto", recent: [], recentAt: {}, diffView: "split", diffIgnoreSpace: false, diffWrap: false, diffContext: 3, diffTool: null, editor: null });
  });
  it("reads the way a diff is drawn, and falls back to side by side", () => {
    expect(sanitizeSettings({ diffView: "unified" }).diffView).toBe("unified");
    expect(sanitizeSettings({ diffView: "split", diffIgnoreSpace: false, diffWrap: false, diffContext: 3, diffTool: null, editor: null }).diffView).toBe("split");
    expect(sanitizeSettings({ diffView: "tabs" }).diffView).toBe("split");
    expect(sanitizeSettings({ diffView: 3 }).diffView).toBe("split");
    expect(sanitizeSettings({ diffTool: "  meld " }).diffTool).toBe("meld");
    expect(sanitizeSettings({ diffTool: "  " }).diffTool).toBeNull();
    expect(sanitizeSettings({ diffTool: 7 }).diffTool).toBeNull();
    expect(sanitizeSettings({ editor: "  code --reuse-window " }).editor).toBe("code --reuse-window");
    expect(sanitizeSettings({ editor: "  " }).editor).toBeNull();
    expect(sanitizeSettings({ editor: 7 }).editor).toBeNull();
  });
  it("reads the options of a diff and falls back to the defaults", () => {
    const s = sanitizeSettings({ diffIgnoreSpace: true, diffWrap: true, diffContext: 10 });
    expect([s.diffIgnoreSpace, s.diffWrap, s.diffContext]).toEqual([true, true, 10]);
    const bad = sanitizeSettings({ diffIgnoreSpace: "yes", diffWrap: 1, diffContext: 4 });
    expect([bad.diffIgnoreSpace, bad.diffWrap, bad.diffContext]).toEqual([false, false, 3]);
  });
  it("cuts a list that is too long", () => {
    const many = Array.from({ length: 30 }, (_, i) => `/r${i}`);
    expect(sanitizeSettings({ recent: many }).recent).toHaveLength(MAX_RECENT);
  });
});

describe("recent repositories", () => {
  it("puts the latest first without repeating", () => {
    expect(addRecent(["/a", "/b", "/c"], "/b")).toEqual(["/b", "/a", "/c"]);
  });
  it("keeps at most MAX_RECENT", () => {
    const full = Array.from({ length: MAX_RECENT }, (_, i) => `/r${i}`);
    const next = addRecent(full, "/new");
    expect(next).toHaveLength(MAX_RECENT);
    expect(next[0]).toBe("/new");
    expect(next).not.toContain(`/r${MAX_RECENT - 1}`);
  });
  it("removes one", () => {
    expect(removeRecent(["/a", "/b"], "/a")).toEqual(["/b"]);
  });
  it("keeps the time of the repositories still listed and sets the one just opened", () => {
    expect(recentTimes({ "/a": 1, "/gone": 2 }, ["/b", "/a"], "/b", 9)).toEqual({ "/b": 9, "/a": 1 });
  });
  it("reads back only the times of listed repositories that are numbers", () => {
    expect(sanitizeSettings({ recent: ["/a", "/b"], recentAt: { "/a": 5, "/b": "x", "/c": 7 } }).recentAt).toEqual({ "/a": 5 });
  });
});

describe("folderNameFromUrl", () => {
  it.each([
    ["https://github.com/anedda/nurgit.git", "nurgit"],
    ["https://github.com/anedda/nurgit", "nurgit"],
    ["https://github.com/anedda/nurgit.git/", "nurgit"],
    ["git@github.com:anedda/nurgit.git", "nurgit"],
    ["ssh://git@host:2222/srv/git/repo.git", "repo"],
    ["/srv/git/project.git", "project"],
    ["C:\\repos\\project", "project"],
    ["   ", ""],
  ])("%s → %s", (url, name) => {
    expect(folderNameFromUrl(url)).toBe(name);
  });
});

describe("paths", () => {
  it("joins with the separator the folder uses", () => {
    expect(joinPath("/home/u", "repo")).toBe("/home/u/repo");
    expect(joinPath("/home/u/", "repo")).toBe("/home/u/repo");
    expect(joinPath("C:\\Users\\u", "repo")).toBe("C:\\Users\\u\\repo");
    expect(joinPath("C:\\Users\\u\\", "repo")).toBe("C:\\Users\\u\\repo");
    expect(joinPath("", "repo")).toBe("repo");
  });
  it("takes the last part", () => {
    expect(baseName("/home/u/repo")).toBe("repo");
    expect(baseName("C:\\Users\\u\\repo\\")).toBe("repo");
    expect(baseName("/")).toBe("/");
  });
});
