import { describe, expect, it } from "vitest";
import { segments } from "./segments";

describe("segments", () => {
  it("senza marcature è una riga sola", () => {
    expect(segments("hello", undefined)).toEqual([{ text: "hello", marked: false }]);
    expect(segments("hello", [])).toEqual([{ text: "hello", marked: false }]);
    expect(segments("", [])).toEqual([{ text: "", marked: false }]);
  });

  it("divide in parti normali e marcate", () => {
    expect(segments("line 2 changed", [{ start: 6, end: 14 }])).toEqual([
      { text: "line 2", marked: false },
      { text: " changed", marked: true },
    ]);
    expect(segments("abcdef", [{ start: 0, end: 2 }, { start: 4, end: 6 }])).toEqual([
      { text: "ab", marked: true },
      { text: "cd", marked: false },
      { text: "ef", marked: true },
    ]);
  });

  it("unisce marcature sovrapposte o contigue e le mette in ordine", () => {
    expect(segments("abcdef", [{ start: 3, end: 5 }, { start: 1, end: 3 }, { start: 2, end: 4 }])).toEqual([
      { text: "a", marked: false },
      { text: "bcde", marked: true },
      { text: "f", marked: false },
    ]);
  });

  it("taglia le marcature fuori dalla riga e ignora quelle vuote", () => {
    expect(segments("abc", [{ start: 2, end: 99 }])).toEqual([
      { text: "ab", marked: false },
      { text: "c", marked: true },
    ]);
    expect(segments("abc", [{ start: 5, end: 9 }, { start: 1, end: 1 }])).toEqual([{ text: "abc", marked: false }]);
  });

  it("conta in unità UTF-16, come gli indici di JavaScript", () => {
    // the emoji takes two units: the mark on "é" starts after them
    const text = "😀é!";
    expect(text.length).toBe(4);
    expect(segments(text, [{ start: 2, end: 3 }])).toEqual([
      { text: "😀", marked: false },
      { text: "é", marked: true },
      { text: "!", marked: false },
    ]);
  });
});
