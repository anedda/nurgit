import { describe, expect, it } from "vitest";
import { busiestSlot, commitShare, formatBytes, heatLevel, languagePieces, lfsCommand, monthExtremes, nightShare, percentChange, quarterLabel, removeCommand, untrackCommand, chmodCommand, deleteRemoteCommand, deleteLocalCommand, formatGap, percentOf, fixRate, shellQuote, sizeShare } from "./analysisModel";

describe("formatBytes", () => {
  it("picks the unit and keeps the digits few", () => {
    expect(formatBytes(0)).toBe("0 B");
    expect(formatBytes(999)).toBe("999 B");
    expect(formatBytes(1536)).toBe("1.50 KB");
    expect(formatBytes(1024 * 1024 * 12.34)).toBe("12.3 MB");
    expect(formatBytes(1024 ** 3 * 1.83)).toBe("1.83 GB");
    expect(formatBytes(-4)).toBe("0 B");
  });
});

describe("percentChange", () => {
  it("compares with the period before, when there is one", () => {
    expect(percentChange(108, 100)).toBe(8);
    expect(percentChange(50, 100)).toBe(-50);
    expect(percentChange(5, 0)).toBeNull();
    expect(percentChange(5, null)).toBeNull();
  });
});

describe("heat", () => {
  it("levels go from none to the busiest", () => {
    expect(heatLevel(0, 10)).toBe(0);
    expect(heatLevel(1, 10)).toBe(1);
    expect(heatLevel(10, 10)).toBe(4);
    expect(heatLevel(5, 0)).toBe(0);
  });
  it("finds the busiest stretch and the night share", () => {
    const heat = Array(7 * 24).fill(0);
    heat[3 * 24 + 10] = 6; // Thursday 10
    heat[3 * 24 + 11] = 3;
    heat[0 * 24 + 23] = 1; // Monday 23
    expect(busiestSlot(heat)).toEqual({ day: 3, from: 9, to: 12, share: 90 });
    expect(nightShare(heat)).toBe(10);
    expect(busiestSlot(Array(7 * 24).fill(0))).toBeNull();
    expect(busiestSlot([1, 2])).toBeNull();
  });
});

describe("months, shares and pieces", () => {
  it("finds the peak and the low", () => {
    const m = [{ month: "2026-01", commits: 4 }, { month: "2026-02", commits: 9 }, { month: "2026-03", commits: 1 }];
    expect(monthExtremes(m)).toEqual({ peak: m[1], low: m[2] });
    expect(monthExtremes([])).toEqual({ peak: null, low: null });
  });
  it("shares of the commits", () => {
    expect(commitShare({ name: "a", email: "", commits: 3, added: 0, removed: 0, files: 0 }, 4)).toBe(75);
    expect(commitShare({ name: "a", email: "", commits: 3, added: 0, removed: 0, files: 0 }, 0)).toBe(0);
  });
  it("the languages: five pieces and the rest together", () => {
    const list = Array.from({ length: 8 }, (_, i) => ({ name: `L${i}`, lines: 100 - i }));
    const p = languagePieces(list);
    expect(p).toHaveLength(6);
    expect(p[5]).toEqual({ name: "", lines: 95 + 94 + 93, rest: true });
    expect(languagePieces(list.slice(0, 3))).toHaveLength(3);
  });
});

describe("the commands the size page suggests", () => {
  it("quote the path for the shell", () => {
    expect(shellQuote("a b/c.mp4")).toBe("'a b/c.mp4'");
    expect(shellQuote("it's")).toBe("'it'\\''s'");
    expect(shellQuote("$(rm -rf ~)")).toBe("'$(rm -rf ~)'");
  });
  it("are one line each", () => {
    expect(lfsCommand("assets/video/promo intro.mp4")).toBe("git lfs migrate import --include='assets/video/promo intro.mp4' --everything");
    expect(removeCommand("data/dump.sql")).toBe("git filter-repo --invert-paths --path 'data/dump.sql'");
  });
  it("label a quarter and share a size", () => {
    expect(quarterLabel("2026-Q3")).toBe("Q3 26");
    expect(quarterLabel("odd")).toBe("odd");
    expect(sizeShare(1, 3)).toBe(33);
    expect(sizeShare(1, 0)).toBe(0);
  });
});

describe("the process numbers", () => {
  it("a gap in hours and minutes", () => {
    expect(formatGap(3 * 3600 + 20 * 60)).toBe("3 h 20 min");
    expect(formatGap(45 * 60)).toBe("45 min");
    expect(formatGap(2 * 3600)).toBe("2 h");
    expect(formatGap(20)).toBe("< 1 min");
    expect(formatGap(null)).toBe("—");
  });
  it("parts and rates", () => {
    expect(percentOf(17, 100)).toBe(17);
    expect(percentOf(1, 0)).toBe(0);
    expect(fixRate({ commits: 20, quickFixes: 3 })).toBeCloseTo(0.15);
    expect(fixRate({ commits: 0, quickFixes: 0 })).toBe(0);
  });
});

describe("the commands of the hygiene page", () => {
  it("are one line each, with the names quoted", () => {
    expect(untrackCommand("logs/debug it.log")).toBe("git rm --cached -- 'logs/debug it.log'");
    expect(chmodCommand("notes.md")).toBe("git update-index --chmod=-x -- 'notes.md'");
    expect(deleteRemoteCommand("origin", "feature/x")).toBe("git push 'origin' --delete 'feature/x'");
    expect(deleteLocalCommand("old; rm -rf ~")).toBe("git branch -d 'old; rm -rf ~'");
  });
});
