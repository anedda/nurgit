import { describe, expect, it } from "vitest";
import { shortcut } from "./shortcuts";

describe("shortcut", () => {
  it("writes Ctrl+key, with Shift when asked", () => {
    expect(shortcut("O", { mac: false })).toBe("Ctrl+O");
    expect(shortcut("O", { shift: true, mac: false })).toBe("Ctrl+Shift+O");
  });
  it("writes the symbols on macOS", () => {
    expect(shortcut("N", { mac: true })).toBe("⌘N");
    expect(shortcut("O", { shift: true, mac: true })).toBe("⇧⌘O");
  });
});
