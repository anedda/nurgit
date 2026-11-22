// The history of the repository, served by windows, and what is read from it: details, blame, comparisons, reflog.
import { invoke } from "@tauri-apps/api/core";
import { diffWhitespace } from "../settings";
import type { FileDiff } from "./diff";
import type { FileContent, RepoFile } from "./files";

export type Scope = "current" | "all";
export type RefKind = "head" | "branch" | "remote" | "tag" | "stash" | "other";

export interface RefLabel {
  name: string;
  kind: RefKind;
  /** The branch that is checked out. */
  current: boolean;
}

/** A line crossing a row of the graph: columns at the upper and lower edge; `null` is the node of the row. */
export interface GraphSegment {
  top: number | null;
  bottom: number | null;
  color: number;
}

export interface GraphRow {
  node: number;
  color: number;
  segments: GraphSegment[];
  width: number;
}

export interface CommitRow {
  oid: string;
  parents: string[];
  author: string;
  email: string;
  /** Seconds since 1970. */
  time: number;
  subject: string;
  refs: RefLabel[];
  graph: GraphRow;
}

export interface HistoryInfo {
  total: number;
  maxWidth: number;
}

export interface Person {
  name: string;
  email: string;
  time: number;
}

export interface CommitFile {
  path: string;
  origPath: string | null;
  /** A, M, D, R, C or T. */
  status: string;
  /** Lines added and removed; null for a file that is not text. */
  additions: number | null;
  deletions: number | null;
}

export interface CommitDetail {
  oid: string;
  parents: string[];
  author: Person;
  committer: Person;
  message: string;
  files: CommitFile[];
}

/** Reads the history again and keeps it in Rust; the rows are then asked for by windows. */
export function historyLoad(repo: string, scope: Scope): Promise<HistoryInfo> {
  return invoke<HistoryInfo>("history_load", { repo, scope });
}

export function historyRows(start: number, count: number): Promise<CommitRow[]> {
  return invoke<CommitRow[]>("history_rows", { start, count });
}

/** Where a search of the history looks: message, author and id together, one of them, or the lines the commits changed. */
export type SearchIn = "any" | "message" | "author" | "content";

export interface HistoryFilter {
  query: string;
  field: SearchIn;
  /** Seconds since 1970 (author date): only the commits from this moment... */
  since: number | null;
  /** ...to this one. */
  until: number | null;
}

/** The row of the next (or previous) commit that matches `filter`, starting after (before) `from`. A search in the content asks git and can take a while. */
export function historySearch(repo: string, scope: Scope, filter: HistoryFilter, from: number | null, forward: boolean): Promise<number | null> {
  return invoke<number | null>("history_search", { repo, scope, filter, from, forward });
}

export function historyPosition(oid: string): Promise<number | null> {
  return invoke<number | null>("history_position", { oid });
}

/** The branches and tags that have a commit in their history (mirrors `Containing` in crates/git). */
export interface Containing {
  branches: string[];
  /** The branch that is checked out, when it has the commit. */
  current: string | null;
  /** With their remote: `origin/main`. */
  remotes: string[];
  tags: string[];
  /** How many names were left out of the lists. */
  more: number;
}

/** Every file of a commit as Git has it (a folder that is a repository of its own ends in `/`); the date is always `null`. */
export function commitFiles(repo: string, oid: string): Promise<RepoFile[]> {
  return invoke<RepoFile[]>("commit_files", { repo, oid });
}

/** The text of one file of a commit. */
export function commitFile(repo: string, oid: string, path: string): Promise<FileContent> {
  return invoke<FileContent>("commit_file", { repo, oid, path });
}

export function commitContaining(repo: string, oid: string): Promise<Containing> {
  return invoke<Containing>("commit_containing", { repo, oid });
}

export function commitDetail(repo: string, oid: string): Promise<CommitDetail> {
  return invoke<CommitDetail>("commit_detail", { repo, oid });
}

/** The commit that last changed some lines of a file. */
export interface BlameCommit {
  oid: string;
  author: string;
  email: string;
  /** Seconds since 1970. */
  time: number;
  summary: string;
  /** The first commit of the history. */
  boundary: boolean;
}

export interface BlameLine {
  number: number;
  /** An index into `Blame.commits`. */
  commit: number;
  text: string;
}

export interface Blame {
  commits: BlameCommit[];
  lines: BlameLine[];
  /** The file has more lines than were blamed. */
  truncated: boolean;
}

/** Who last changed each line of `path` as it is at the commit `oid`. */
export function blame(repo: string, oid: string, path: string): Promise<Blame> {
  return invoke<Blame>("blame", { repo, oid, path });
}

/** What changed from `from` to `to`; the older commit is the start whatever the order of the two ids. */
export interface Comparison {
  from: string;
  to: string;
  files: CommitFile[];
}

export function compareCommits(repo: string, a: string, b: string): Promise<Comparison> {
  return invoke<Comparison>("compare_commits", { repo, a, b });
}

export function compareFileDiff(repo: string, from: string, to: string, path: string, origPath: string | null): Promise<FileDiff> {
  return invoke<FileDiff>("compare_file_diff", { repo, from, to, path, origPath, whitespace: diffWhitespace() });
}

export interface ReflogEntry {
  /** `HEAD@{index}`. */
  index: number;
  oid: string;
  /** What moved HEAD, as git wrote it (`commit: …`, `reset: moving to …`). */
  action: string;
  /** The subject of the commit HEAD was at. */
  subject: string;
  /** When it moved there, in seconds. */
  time: number;
}

export interface Reflog {
  entries: ReflogEntry[];
  truncated: boolean;
}

/** Where HEAD has been, the newest first. */
export function reflog(repo: string): Promise<Reflog> {
  return invoke<Reflog>("reflog", { repo });
}

export function commitFileDiff(repo: string, oid: string, path: string, origPath: string | null): Promise<FileDiff> {
  return invoke<FileDiff>("commit_file_diff", { repo, oid, path, origPath, whitespace: diffWhitespace() });
}
