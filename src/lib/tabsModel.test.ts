import { describe, expect, it } from "vitest";
import { closeTab, dropSlot, moveTab, openTab, type Nav } from "./tabsModel";

const r = (root: string) => ({ root });
const nav = (roots: string[], active: number | null): Nav<{ root: string }> => ({ tabs: roots.map(r), active });
const roots = (n: Nav<{ root: string }>) => n.tabs.map((t) => t.root);

describe("openTab", () => {
  it("starts from the start page with no tabs", () => {
    expect(openTab(nav([], null), r("/a"))).toEqual(nav(["/a"], 0));
  });
  it("adds a new repository at the end and brings it to the front", () => {
    expect(openTab(nav(["/a", "/b"], 0), r("/c"))).toEqual(nav(["/a", "/b", "/c"], 2));
  });
  it("a repository that is open already is not opened twice: its tab comes to the front", () => {
    expect(openTab(nav(["/a", "/b"], null), r("/a"))).toEqual(nav(["/a", "/b"], 0));
  });
});

describe("closeTab", () => {
  it("the tab in front: the one that takes its place comes to the front", () => {
    const n = closeTab(nav(["/a", "/b", "/c"], 1), 1);
    expect(roots(n)).toEqual(["/a", "/c"]);
    expect(n.active).toBe(1);
  });
  it("the last tab in front: the one before it", () => {
    expect(closeTab(nav(["/a", "/b"], 1), 1)).toEqual(nav(["/a"], 0));
  });
  it("the only tab: back to the start page", () => {
    expect(closeTab(nav(["/a"], 0), 0)).toEqual(nav([], null));
  });
  it("a tab before the one in front: the same tab stays in front", () => {
    const n = closeTab(nav(["/a", "/b", "/c"], 2), 0);
    expect(roots(n)).toEqual(["/b", "/c"]);
    expect(n.active).toBe(1);
  });
  it("a tab after the one in front: nothing moves", () => {
    expect(closeTab(nav(["/a", "/b", "/c"], 0), 2)).toEqual(nav(["/a", "/b"], 0));
  });
  it("from the start page: stays on the start page", () => {
    expect(closeTab(nav(["/a", "/b"], null), 0)).toEqual(nav(["/b"], null));
  });
  it("an index that does not exist changes nothing", () => {
    const n = nav(["/a"], 0);
    expect(closeTab(n, 5)).toBe(n);
  });
});

describe("dropSlot", () => {
  it("counts the tabs whose centre is left of the pointer", () => {
    expect(dropSlot([50, 150, 250], 10)).toBe(0);
    expect(dropSlot([50, 150, 250], 100)).toBe(1);
    expect(dropSlot([50, 150, 250], 999)).toBe(3);
    expect(dropSlot([], 40)).toBe(0);
  });
});

describe("moveTab", () => {
  it("moves a tab to the slot among the others", () => {
    expect(roots(moveTab(nav(["/a", "/b", "/c"], 0), 0, 2))).toEqual(["/b", "/c", "/a"]);
    expect(roots(moveTab(nav(["/a", "/b", "/c"], 0), 2, 0))).toEqual(["/c", "/a", "/b"]);
    expect(roots(moveTab(nav(["/a", "/b", "/c"], 0), 0, 1))).toEqual(["/b", "/a", "/c"]);
  });
  it("changes nothing when the tab lands where it was", () => {
    const n = nav(["/a", "/b", "/c"], 1);
    expect(moveTab(n, 1, 1)).toBe(n);
  });
  it("keeps the same tab in front, wherever it goes", () => {
    expect(moveTab(nav(["/a", "/b", "/c"], 0), 0, 2).active).toBe(2);
    expect(moveTab(nav(["/a", "/b", "/c"], 1), 2, 0).active).toBe(2);
    expect(moveTab(nav(["/a", "/b", "/c"], 2), 0, 1).active).toBe(2);
  });
  it("leaves the start page in front", () => {
    expect(moveTab(nav(["/a", "/b"], null), 0, 1)).toEqual({ tabs: [r("/b"), r("/a")], active: null });
  });
  it("ignores a tab that does not exist and clamps the slot", () => {
    const n = nav(["/a", "/b"], 0);
    expect(moveTab(n, 5, 0)).toBe(n);
    expect(roots(moveTab(n, 0, 99))).toEqual(["/b", "/a"]);
  });
});
