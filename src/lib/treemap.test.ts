import { describe, expect, it } from "vitest";
import { boxDetail, groupSmall, treemap } from "./treemap";

describe("treemap", () => {
  it("fills the area: the boxes add up to it and stay inside", () => {
    const items = [10, 6, 6, 4, 3, 2, 1].map((weight, i) => ({ id: `n${i}`, weight }));
    const boxes = treemap(items, 100, 60);
    expect(boxes).toHaveLength(7);
    expect(boxes.reduce((a, b) => a + b.w * b.h, 0)).toBeCloseTo(6000, 4);
    for (const b of boxes) {
      expect(b.x).toBeGreaterThanOrEqual(-1e-9);
      expect(b.y).toBeGreaterThanOrEqual(-1e-9);
      expect(b.x + b.w).toBeLessThanOrEqual(100 + 1e-9);
      expect(b.y + b.h).toBeLessThanOrEqual(60 + 1e-9);
    }
  });
  it("areas follow the weights, and the biggest is first", () => {
    const boxes = treemap([{ id: "a", weight: 1 }, { id: "b", weight: 3 }], 100, 100);
    expect(boxes.map((b) => b.id)).toEqual(["b", "a"]);
    expect(boxes[0].w * boxes[0].h).toBeCloseTo(7500, 4);
    expect(boxes[1].w * boxes[1].h).toBeCloseTo(2500, 4);
  });
  it("boxes do not overlap", () => {
    const boxes = treemap(Array.from({ length: 12 }, (_, i) => ({ id: `n${i}`, weight: 12 - i })), 100, 60);
    for (let i = 0; i < boxes.length; i++) {
      for (let j = i + 1; j < boxes.length; j++) {
        const a = boxes[i];
        const b = boxes[j];
        const overlapW = Math.min(a.x + a.w, b.x + b.w) - Math.max(a.x, b.x);
        const overlapH = Math.min(a.y + a.h, b.y + b.h) - Math.max(a.y, b.y);
        expect(overlapW > 1e-6 && overlapH > 1e-6).toBe(false);
      }
    }
  });
  it("no weight or no room gives no boxes", () => {
    expect(treemap([], 100, 100)).toEqual([]);
    expect(treemap([{ id: "a", weight: 0 }], 100, 100)).toEqual([]);
    expect(treemap([{ id: "a", weight: 1 }], 0, 100)).toEqual([]);
    expect(treemap([{ id: "a", weight: 1 }], 100, 50)).toEqual([{ id: "a", x: 0, y: 0, w: 100, h: 50 }]);
  });
});

describe("groupSmall", () => {
  const items = [{ id: "a", weight: 90 }, { id: "b", weight: 6 }, { id: "c", weight: 3 }, { id: "d", weight: 1 }];
  it("adds the small ones up as one, last", () => {
    expect(groupSmall(items, 0.05, "~")).toEqual([{ id: "a", weight: 90 }, { id: "b", weight: 6 }, { id: "~", weight: 4 }]);
  });
  it("leaves a single small one alone, and nothing for no weight", () => {
    expect(groupSmall(items, 0.02, "~").map((i) => i.id)).toEqual(["a", "b", "c", "d"]);
    expect(groupSmall([{ id: "a", weight: 0 }], 0.05, "~")).toEqual([]);
  });
});

describe("boxDetail", () => {
  it("says how much fits", () => {
    expect(boxDetail(40, 200)).toBe(0);
    expect(boxDetail(200, 30)).toBe(0);
    expect(boxDetail(100, 60)).toBe(1);
    expect(boxDetail(300, 200)).toBe(2);
  });
});
