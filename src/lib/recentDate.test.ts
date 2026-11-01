import { describe, expect, it } from "vitest";
import { whenOpened } from "./recentDate";

const words = { today: "Today", yesterday: "Yesterday" };
const at = (y: number, m: number, d: number, h = 12, min = 0) => new Date(y, m - 1, d, h, min).getTime();

describe("whenOpened", () => {
  it("says today and yesterday by the calendar, with the time", () => {
    const now = at(2026, 11, 1, 0, 30);
    expect(whenOpened(at(2026, 11, 1, 0, 5), now, words, "en-GB")).toBe("Today · 00:05");
    // A few minutes before midnight is yesterday, though less than a day has gone by.
    expect(whenOpened(at(2026, 10, 31, 23, 50), now, words, "en-GB")).toBe("Yesterday · 23:50");
  });

  it("gives the date for the days before", () => {
    expect(whenOpened(at(2026, 10, 28), at(2026, 11, 1), words, "en-GB")).toBe("28 Oct 2026");
  });
});
