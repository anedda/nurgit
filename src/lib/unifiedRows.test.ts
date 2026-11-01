import { describe, expect, it } from "vitest";
import type { Row } from "../api";
import { rowLines } from "./unifiedRows";

const cell = (number: number, text: string) => ({ number, text });

describe("rowLines", () => {
  it("is one line of context for an equal row, with both numbers", () => {
    const row: Row = { kind: "equal", left: cell(4, "same"), right: cell(5, "same") };
    expect(rowLines(row)).toEqual([{ kind: "equal", oldNo: 4, newNo: 5, cell: cell(4, "same"), first: true }]);
  });

  it("is the old line and then the new one for a modified row", () => {
    const row: Row = { kind: "changed", left: cell(3, "gamma"), right: cell(3, "GAMMA") };
    const lines = rowLines(row);
    expect(lines.map((l) => [l.kind, l.oldNo, l.newNo, l.cell.text, l.first])).toEqual([
      ["del", 3, null, "gamma", true],
      ["add", null, 3, "GAMMA", false],
    ]);
  });

  it("is a single removed or added line when a side has nothing", () => {
    expect(rowLines({ kind: "leftOnly", left: cell(7, "gone"), right: null }).map((l) => [l.kind, l.oldNo, l.newNo])).toEqual([["del", 7, null]]);
    expect(rowLines({ kind: "rightOnly", left: null, right: cell(8, "new") }).map((l) => [l.kind, l.oldNo, l.newNo])).toEqual([["add", null, 8]]);
  });

  it("keeps the marked words of each side on its own line", () => {
    const row: Row = {
      kind: "changed",
      left: { number: 1, text: "a b", marks: [{ start: 2, end: 3 }] },
      right: { number: 1, text: "a c", marks: [{ start: 2, end: 3 }] },
    };
    const [del, add] = rowLines(row);
    expect(del.cell.marks).toEqual([{ start: 2, end: 3 }]);
    expect(add.cell.text).toBe("a c");
  });

  it("gives nothing for a row without the cell its kind needs", () => {
    expect(rowLines({ kind: "leftOnly", left: null, right: null })).toEqual([]);
    expect(rowLines({ kind: "changed", left: null, right: null })).toEqual([]);
  });
});
