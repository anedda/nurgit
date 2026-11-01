import { describe, expect, it } from "vitest";
import { arrangeRefs, isHeadRef } from "./refChips";

const r = (name: string, kind = "branch", current = false) => ({ name, kind, current });
const names = (x: { name: string }[]) => x.map((c) => c.name);

describe("isHeadRef", () => {
  it("is the branch that is checked out or a detached HEAD, nothing else", () => {
    expect(isHeadRef(r("main", "branch", true))).toBe(true);
    expect(isHeadRef(r("HEAD", "head"))).toBe(true);
    expect(isHeadRef(r("dev"))).toBe(false);
    expect(isHeadRef(r("origin/main", "remote", true))).toBe(false);
  });
});

describe("arrangeRefs", () => {
  it("shows everything when there are few", () => {
    const { shown, hidden } = arrangeRefs([r("a"), r("origin/a", "remote")]);
    expect(names(shown)).toEqual(["a", "origin/a"]);
    expect(hidden).toEqual([]);
  });

  it("puts the branch that is checked out first, and keeps the order of the others", () => {
    const { shown } = arrangeRefs([r("x"), r("v1", "tag"), r("main", "branch", true), r("y")]);
    expect(names(shown)).toEqual(["main", "x", "v1"]);
  });

  it("puts a detached HEAD first too", () => {
    expect(names(arrangeRefs([r("x"), r("HEAD", "head")]).shown)).toEqual(["HEAD", "x"]);
  });

  it("leaves out what does not fit and says what", () => {
    const { shown, hidden } = arrangeRefs([r("a"), r("b"), r("c"), r("d"), r("e")]);
    expect(names(shown)).toEqual(["a", "b", "c"]);
    expect(names(hidden)).toEqual(["d", "e"]);
  });

  it("never leaves out the current branch", () => {
    const { shown, hidden } = arrangeRefs([r("a"), r("b"), r("c"), r("d"), r("cur", "branch", true)]);
    expect(names(shown)[0]).toBe("cur");
    expect(names(hidden)).toEqual(["c", "d"]);
  });
});
