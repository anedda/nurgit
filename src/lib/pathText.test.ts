import { describe, expect, it } from "vitest";
import { displayPath } from "./pathText";

describe("displayPath", () => {
  it("leaves normal names alone", () => {
    expect(displayPath("dir with space/ünï cödé 🎉.txt")).toBe("dir with space/ünï cödé 🎉.txt");
  });
  it("shows each stray byte as the replacement character", () => {
    const stray = String.fromCodePoint(0x10f700 + 0xe9);
    expect(displayPath(`caf${stray}.txt`)).toBe("caf�.txt");
  });
});
