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

export interface SubmoduleCommit {
  oid: string;
  subject: string;
  /** It comes with the change (else it goes away with it). */
  added: boolean;
}

/** The change of a submodule: the commit it goes from and to (`null`: it is not there). */
export interface SubmoduleDiff {
  kind: "submodule";
  from: string | null;
  to: string | null;
  /** The commits between the two, the newest first; there are others if `more`. */
  commits: SubmoduleCommit[];
  more: boolean;
  /** False when the commits could not be read (it is not downloaded, or does not have them). */
  listed: boolean;
  /** There are changes in it that are not committed. */
  dirty: boolean;
}

/** The difference of one file (mirrors `FileDiff` in crates/git). */
export type FileDiff =
  | { kind: "text"; rows: Row[]; stats: DiffStats; hunks: Hunk[]; left: SideInfo; right: SideInfo; token: string }
  | { kind: "binary" }
  | { kind: "tooLarge"; bytes: number }
  | SubmoduleDiff;

/** Which list of the status a file is shown from. */
export type Area = "staged" | "unstaged";

export function fileDiff(repo: string, path: string, area: Area): Promise<FileDiff> {
  return invoke<FileDiff>("file_diff", { repo, path, area, whitespace: diffWhitespace() });
}
