import { describe, expect, it } from "vitest";
import { buildRows, type TreeRow } from "./sidebarTree";

const e = (label: string) => ({ label });
const none = new Map<string, boolean>();
const names = (rows: TreeRow<{ label: string }>[]) => rows.map((r) => (r.kind === "folder" ? `${r.name}/(${r.count}${r.open ? "" : ",closed"})` : r.name));

describe("buildRows", () => {
  const list = [e("master"), e("backup/old"), e("backup/older"), e("feature/ui/login"), e("svil")];

  it("puts the folders first and keeps the order of the entries", () => {
    expect(names(buildRows(list, { filter: "", chosen: none, openByDefault: true }))).toEqual([
      "backup/(2)", "old", "older", "feature/(1)", "ui/(1)", "login", "master", "svil",
    ]);
  });

  it("closes the folders by default and hides what they hold", () => {
    const rows = buildRows(list, { filter: "", chosen: none, openByDefault: false });
    expect(names(rows)).toEqual(["backup/(2,closed)", "feature/(1,closed)", "master", "svil"]);
  });

  it("opens a closed folder that holds the entry to keep", () => {
    const rows = buildRows(list, { filter: "", chosen: none, openByDefault: false, keep: (x) => x.label === "feature/ui/login" });
    expect(names(rows)).toEqual(["backup/(2,closed)", "feature/(1)", "ui/(1)", "login", "master", "svil"]);
  });

  it("lets what the user chose win over the default, and over the entry to keep", () => {
    expect(names(buildRows(list, { filter: "", chosen: new Map([["backup", true]]), openByDefault: false }))).toContain("old");
    expect(names(buildRows(list, { filter: "", chosen: new Map([["backup", false]]), openByDefault: true }))).not.toContain("old");
    const kept = buildRows(list, { filter: "", chosen: new Map([["feature", false]]), openByDefault: false, keep: (x) => x.label === "feature/ui/login" });
    expect(names(kept)).toContain("feature/(1,closed)");
  });

  it("gives nested folders a path from the root", () => {
    const rows = buildRows(list, { filter: "", chosen: new Map([["feature/ui", false]]), openByDefault: true });
    expect(names(rows)).toContain("ui/(1,closed)");
  });

  it("filters on the full name, any case, and opens what has matches", () => {
    const rows = buildRows(list, { filter: "LOGIN", chosen: none, openByDefault: false });
    expect(names(rows)).toEqual(["feature/(1)", "ui/(1)", "login"]);
    expect(names(buildRows(list, { filter: "backup/old", chosen: none, openByDefault: false }))).toEqual(["backup/(2)", "old", "older"]);
    expect(buildRows(list, { filter: "zzz", chosen: none, openByDefault: true })).toEqual([]);
  });

  it("gives each entry its depth, and the entry itself", () => {
    const rows = buildRows([e("a/b/c")], { filter: "", chosen: none, openByDefault: true });
    expect(rows.map((r) => r.depth)).toEqual([0, 1, 2]);
    const last = rows[2];
    expect(last.kind === "item" && last.entry.label).toBe("a/b/c");
  });

  it("copes with a leading or doubled slash", () => {
    expect(names(buildRows([e("/x"), e("a//b")], { filter: "", chosen: none, openByDefault: true }))).toEqual(["a/(1)", "b", "x"]);
  });
});

describe("buildRows: the pinned entry and the prefixes", () => {
  const cur = { label: "feature/login", current: true };
  const list = [e("zeta"), cur, e("backup-old"), e("backup-older"), e("backup-x/y"), e("solo-one"), e("a_b"), e("a_c"), e("-odd"), e("end-")];

  it("puts the pinned entry first, with its full name, and out of its folder", () => {
    const rows = buildRows(list, { filter: "", chosen: none, openByDefault: true, pin: (x) => (x as typeof cur).current === true });
    expect(names(rows)[0]).toBe("feature/login");
    expect(names(rows)).not.toContain("feature/(1)");
  });

  it("does not pin what the filter hides", () => {
    const rows = buildRows(list, { filter: "zeta", chosen: none, openByDefault: true, pin: (x) => (x as typeof cur).current === true });
    expect(names(rows)).toEqual(["zeta"]);
  });

  it("groups names that share a first word, two at least, in one level", () => {
    const rows = buildRows(list, { filter: "", chosen: none, openByDefault: true, groupByPrefix: true });
    expect(names(rows)).toEqual([
      "feature/(1)", "login", "backup-x/(1)", "y",
      "backup/(2)", "backup-old", "backup-older", "a/(2)", "a_b", "a_c",
      "zeta", "solo-one", "-odd", "end-",
    ]);
  });

  it("leaves the names alone when the option is off", () => {
    const rows = buildRows(list, { filter: "", chosen: none, openByDefault: true });
    expect(names(rows)).not.toContain("backup/(2)");
  });

  it("closes a prefix folder by default and opens it when it holds the entry to keep", () => {
    expect(names(buildRows(list, { filter: "", chosen: none, openByDefault: false, groupByPrefix: true }))).toContain("backup/(2,closed)");
    const kept = buildRows(list, { filter: "", chosen: none, openByDefault: false, groupByPrefix: true, keep: (x) => x.label === "backup-old" });
    expect(names(kept)).toContain("backup/(2)");
  });

  const all = { filter: "", chosen: none, openByDefault: true, groupByPrefix: true };

  it("names the folder of a prefix up to its last letter or number, and the entries in full", () => {
    expect(names(buildRows([e("ESGR0-101"), e("ESGR0-102"), e("été--a"), e("été_-b")], all))).toEqual([
      "ESGR0/(2)", "ESGR0-101", "ESGR0-102", "été/(2)", "été--a", "été_-b",
    ]);
  });

  it("puts a prefix in the folder of the same name when there is one", () => {
    const rows = buildRows([e("fix/a"), e("fix-b"), e("other")], all);
    expect(names(rows)).toEqual(["fix/(2)", "a", "fix-b", "other"]);
  });

  it("leaves what comes before a slash to the folders, and keeps the prefix in the name", () => {
    const rows = buildRows([e("feature/login"), e("feature/X1-a"), e("feature/X1-b")], all);
    expect(names(rows)).toEqual(["feature/(3)", "X1/(2)", "X1-a", "X1-b", "login"]);
  });
});
