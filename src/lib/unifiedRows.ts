import type { Cell, Row } from "../api";

/** One line of the unified view: what it is, the numbers it has in the old and the new file, and its text. */
export interface UnifiedLine {
  kind: "equal" | "del" | "add";
  oldNo: number | null;
  newNo: number | null;
  cell: Cell;
  /** The first line of its row: a modified row is two lines (the old one, then the new one), and the choice of the row sits on the first. */
  first: boolean;
}

/**
 * The lines of a row of the side-by-side view, as the unified view shows them: a row that changed is the old line and then the
 * new one (each with its marked words), a row with one side only is that one line, an equal row is a line of context.
 */
export function rowLines(row: Row): UnifiedLine[] {
  const { left, right } = row;
  switch (row.kind) {
    case "equal":
      return left ? [{ kind: "equal", oldNo: left.number, newNo: right?.number ?? null, cell: left, first: true }] : [];
    case "leftOnly":
      return left ? [{ kind: "del", oldNo: left.number, newNo: null, cell: left, first: true }] : [];
    case "rightOnly":
      return right ? [{ kind: "add", oldNo: null, newNo: right.number, cell: right, first: true }] : [];
    case "changed": {
      const lines: UnifiedLine[] = [];
      if (left) lines.push({ kind: "del", oldNo: left.number, newNo: null, cell: left, first: true });
      if (right) lines.push({ kind: "add", oldNo: null, newNo: right.number, cell: right, first: lines.length === 0 });
      return lines;
    }
  }
}
