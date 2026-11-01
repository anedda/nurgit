import { describe, expect, it } from "vitest";
import { LANE, MAX_LANES, ROW, graphWidth, laneX, moveSelection, pagesToLoad, segmentPath, visibleRange } from "./graph";

describe("segmentPath", () => {
  it("draws a line through a row straight when the column does not change", () => {
    expect(segmentPath({ top: 1, bottom: 1, color: 0 }, 0)).toBe(`M${laneX(1)} 0V${ROW}`);
  });
  it("curves a line that shifts to another column", () => {
    expect(segmentPath({ top: 2, bottom: 1, color: 0 }, 0)).toMatch(/^M.* 0C.*,.* 26$/);
  });
  it("draws the half above the node and the half below it", () => {
    expect(segmentPath({ top: 0, bottom: null, color: 0 }, 0)).toBe(`M${laneX(0)} 0V${ROW / 2}`);
    expect(segmentPath({ top: null, bottom: 0, color: 0 }, 0)).toBe(`M${laneX(0)} ${ROW / 2}V${ROW}`);
  });
  it("joins another column to the node with a curve", () => {
    expect(segmentPath({ top: 1, bottom: null, color: 0 }, 0)).toContain("C");
    expect(segmentPath({ top: null, bottom: 2, color: 0 }, 0)).toContain("C");
  });
});

describe("graphWidth", () => {
  it("is at least one lane and never more than the cap", () => {
    expect(graphWidth(0)).toBe(LANE + 4);
    expect(graphWidth(3)).toBe(3 * LANE + 4);
    expect(graphWidth(500)).toBe(MAX_LANES * LANE + 4);
  });
});

describe("visibleRange", () => {
  it("covers the viewport and a few rows around it", () => {
    expect(visibleRange(0, ROW * 10, 1000, 2)).toEqual({ first: 0, last: 12 });
    expect(visibleRange(ROW * 100, ROW * 10, 1000, 2)).toEqual({ first: 98, last: 112 });
  });
  it("stays inside the list", () => {
    expect(visibleRange(ROW * 995, ROW * 10, 1000, 8)).toEqual({ first: 987, last: 1000 });
    expect(visibleRange(0, 500, 0)).toEqual({ first: 0, last: 0 });
    expect(visibleRange(0, 500, 3, 0).last).toBe(3);
  });
});

describe("pagesToLoad", () => {
  it("asks for the pages that cover the range and are not there yet", () => {
    expect(pagesToLoad({ first: 90, last: 210 }, 100, new Set())).toEqual([0, 1, 2]);
    expect(pagesToLoad({ first: 90, last: 210 }, 100, new Set([1]))).toEqual([0, 2]);
    expect(pagesToLoad({ first: 100, last: 200 }, 100, new Set())).toEqual([1]);
  });
  it("asks for nothing when the range is empty", () => {
    expect(pagesToLoad({ first: 5, last: 5 }, 100, new Set())).toEqual([]);
  });
});

describe("moveSelection", () => {
  it("moves by one, by a page, and to the ends, staying in the list", () => {
    expect(moveSelection("ArrowDown", 3, 10, 5)).toBe(4);
    expect(moveSelection("ArrowDown", 9, 10, 5)).toBe(9);
    expect(moveSelection("ArrowUp", 0, 10, 5)).toBe(0);
    expect(moveSelection("ArrowUp", 4, 10, 5)).toBe(3);
    expect(moveSelection("PageDown", 3, 10, 5)).toBe(8);
    expect(moveSelection("PageDown", 8, 10, 5)).toBe(9);
    expect(moveSelection("PageUp", 3, 10, 5)).toBe(0);
    expect(moveSelection("Home", 7, 10, 5)).toBe(0);
    expect(moveSelection("End", 2, 10, 5)).toBe(9);
  });
  it("starts from the top when nothing is selected, and ignores other keys", () => {
    expect(moveSelection("ArrowDown", null, 10, 5)).toBe(0);
    expect(moveSelection("a", 3, 10, 5)).toBeNull();
    expect(moveSelection("ArrowDown", null, 0, 5)).toBeNull();
  });
});
