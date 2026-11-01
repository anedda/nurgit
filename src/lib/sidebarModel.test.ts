import { describe, expect, it } from "vitest";
import { clampSidebarWidth, DEFAULT_SIDEBAR, sanitizeSidebar, SIDEBAR_MAX, SIDEBAR_MIN } from "./sidebarModel";

describe("clampSidebarWidth", () => {
  it("keeps the width between the limits and rounds it", () => {
    expect(clampSidebarWidth(10)).toBe(SIDEBAR_MIN);
    expect(clampSidebarWidth(9999)).toBe(SIDEBAR_MAX);
    expect(clampSidebarWidth(300.6)).toBe(301);
  });
});

describe("sanitizeSidebar", () => {
  it("uses the defaults when nothing valid was saved", () => {
    expect(sanitizeSidebar(undefined)).toEqual(DEFAULT_SIDEBAR);
    expect(sanitizeSidebar(null)).toEqual(DEFAULT_SIDEBAR);
    expect(sanitizeSidebar("open")).toEqual(DEFAULT_SIDEBAR);
    expect(sanitizeSidebar({ open: "yes", width: "wide" })).toEqual(DEFAULT_SIDEBAR);
    expect(sanitizeSidebar({ width: Number.NaN })).toEqual(DEFAULT_SIDEBAR);
  });

  it("reads each field on its own", () => {
    expect(sanitizeSidebar({ open: false })).toEqual({ ...DEFAULT_SIDEBAR, open: false });
    expect(sanitizeSidebar({ width: 400 })).toEqual({ ...DEFAULT_SIDEBAR, width: 400 });
    expect(sanitizeSidebar({ open: false, width: 5000 })).toEqual({ ...DEFAULT_SIDEBAR, open: false, width: SIDEBAR_MAX });
  });

  it("keeps the folded sections, without repeats or things that are not names", () => {
    expect(sanitizeSidebar({ collapsed: ["tags", "tags", "", 3, "stashes"] }).collapsed).toEqual(["tags", "stashes"]);
    expect(sanitizeSidebar({ collapsed: "tags" }).collapsed).toEqual([]);
  });
});
