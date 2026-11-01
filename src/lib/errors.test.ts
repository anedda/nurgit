import { describe, expect, it } from "vitest";
import { codeOf } from "./errors";

describe("codeOf", () => {
  it("gives the code of an error that came from Rust", () => {
    expect(codeOf({ code: "err.open.program", params: { name: "x" } })).toBe("err.open.program");
  });

  it("gives nothing for any other error or value", () => {
    expect(codeOf(new Error("boom"))).toBeUndefined();
    expect(codeOf("err.x")).toBeUndefined();
    expect(codeOf(null)).toBeUndefined();
    expect(codeOf(undefined)).toBeUndefined();
    expect(codeOf({})).toBeUndefined();
  });
});
