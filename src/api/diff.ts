// The difference of one file, as the engine of Rust gives it.
import { invoke } from "@tauri-apps/api/core";
import { diffWhitespace } from "../settings";

/** Range of a line that changed, in UTF-16 units (what JavaScript strings count). */
export interface Mark {
  start: number;
  end: number;
}

export interface Cell {
  number: number;
  text: string;
  marks?: Mark[];
}

export type RowKind = "equal" | "changed" | "leftOnly" | "rightOnly";

/** One row of the side-by-side view (mirrors `Row` in crates/diff). */
export interface Row {
  kind: RowKind;
  left: Cell | null;
  right: Cell | null;
}

export interface DiffStats {
  equal: number;
  changed: number;
  leftOnly: number;
  rightOnly: number;
}

export interface Hunk {
  start: number;
  end: number;
}

export type Eol = "lf" | "crlf" | "cr" | "mixed" | "none";

export interface SideInfo {
  exists: boolean;
  encoding: string | null;
  eol: Eol | null;
}

/** The difference of one file (mirrors `FileDiff` in crates/git). */
export type FileDiff =
  | { kind: "text"; rows: Row[]; stats: DiffStats; hunks: Hunk[]; left: SideInfo; right: SideInfo; token: string }
  | { kind: "binary" }
  | { kind: "tooLarge"; bytes: number }
  | { kind: "submodule" };

/** Which list of the status a file is shown from. */
export type Area = "staged" | "unstaged";

export function fileDiff(repo: string, path: string, area: Area): Promise<FileDiff> {
  return invoke<FileDiff>("file_diff", { repo, path, area, whitespace: diffWhitespace() });
}
