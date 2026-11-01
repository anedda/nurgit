import { describe, expect, it } from "vitest";
import { authorHue, initials } from "./authors";

describe("initials", () => {
  it("takes the first letter of the first and the last word", () => {
    expect(initials("Valentino Anedda")).toBe("VA");
    expect(initials("ada king lovelace")).toBe("AL");
  });
  it("uses two letters of a single name", () => {
    expect(initials("madonna")).toBe("MA");
    expect(initials("x")).toBe("X");
  });
  it("copes with spaces, accents and nothing at all", () => {
    expect(initials("  élodie   dupont ")).toBe("ÉD");
    expect(initials("")).toBe("?");
    expect(initials("   ")).toBe("?");
  });
});

describe("authorHue", () => {
  it("is the same for the same person, whatever the case", () => {
    expect(authorHue("a@x.org")).toBe(authorHue("A@X.org"));
  });
  it("stays in 0-359 and tells people apart", () => {
    const hues = ["a@x.org", "b@x.org", "c@y.org", "d@z.org"].map(authorHue);
    for (const h of hues) {
      expect(h).toBeGreaterThanOrEqual(0);
      expect(h).toBeLessThan(360);
    }
    expect(new Set(hues).size).toBeGreaterThan(1);
  });
});
