// The pages of the analysis of the repository.
import { invoke } from "@tauri-apps/api/core";

/** What the Overview page looks at. */
export interface OverviewQuery {
  /** A branch; `null` is every branch. */
  branch: string | null;
  /** The last N months; 0 is the whole history. */
  months: number;
  author: string | null;
  /** A folder or file, from the root of the repository. */
  path: string | null;
  /** Leave lockfiles, generated and vendored files out of the lines. */
  excludeGenerated: boolean;
}

export interface MonthCount {
  /** `2026-09`. */
  month: string;
  commits: number;
}

export interface AuthorStat {
  name: string;
  email: string;
  commits: number;
  added: number;
  removed: number;
  files: number;
}

export interface Language {
  name: string;
  lines: number;
  files: number;
}

/** Mirrors `Overview` in crates/git/src/analysis.rs. */
export interface Overview {
  query: OverviewQuery;
  commits: number;
  commitsBefore: number | null;
  contributors: number;
  activeLastMonth: number;
  repoBytes: number;
  looseObjects: number;
  prunableObjects: number;
  garbageBytes: number;
  branches: number;
  staleBranches: number;
  mergedBranches: number;
  byMonth: MonthCount[];
  /** 7 days (Monday first) × 24 hours, row by row. */
  heat: number[];
  authors: AuthorStat[];
  allAuthors: string[];
  busFactor: number;
  languages: Language[];
  totalLines: number;
  truncated: boolean;
}

/** The numbers of the Overview page. The same question is answered from `.git/nurgit/` while no branch moved; `fresh` reads again. */
export function analysisOverview(repo: string, query: OverviewQuery, fresh = false): Promise<Overview> {
  return invoke<Overview>("analysis_overview", { repo, query, fresh });
}

/** What the Size page looks at. */
export interface SizeQuery {
  /** `all`: every branch, tag and stash; `current`: what the current branch reaches. */
  scope: "all" | "current";
  /** The files of the list weigh at least this much (bytes). */
  minBytes: number;
  /** Also what the reflog still reaches. */
  includeReflog: boolean;
}

export interface FolderSize {
  /** The first folder of the path; `.` for the files at the root; empty for all the other folders together. */
  name: string;
  disk: number;
  logical: number;
  files: number;
  topExtensions: string[];
}

export interface QuarterSize {
  /** `2026-Q3`. */
  quarter: string;
  added: number;
  cumulative: number;
}

export interface BigFile {
  path: string;
  size: number;
  disk: number;
  cumulativeDisk: number;
  versions: number;
  inHead: boolean;
  commit: string | null;
  author: string | null;
  time: number | null;
  subject: string | null;
}

/** Mirrors `SizeReport` in crates/git/src/analysis/size.rs. */
export interface SizeReport {
  query: SizeQuery;
  repoBytes: number;
  objects: number;
  unreachableObjects: number;
  unreachableBytes: number;
  totalDisk: number;
  totalLogical: number;
  folders: FolderSize[];
  growth: QuarterSize[];
  files: BigFile[];
  over10: number;
  over50: number;
  over100: number;
  historyOnlyBytes: number;
}

/** Where the weight of the repository is. It reads every object: the answer is kept in `.git/nurgit/` while no branch moves. */
export function analysisSize(repo: string, query: SizeQuery, fresh = false): Promise<SizeReport> {
  return invoke<SizeReport>("analysis_size", { repo, query, fresh });
}

/** What the Process page looks at. */
export interface ProcessQuery {
  /** A branch; `null` is every branch. */
  branch: string | null;
  /** The last N months; 0 is the whole history. */
  months: number;
  excludeGenerated: boolean;
}

export interface TypeCount {
  name: string;
  count: number;
}

export interface FixMonth {
  /** `2026-09`. */
  month: string;
  commits: number;
  /** Corrections of files that were changed in the 7 days before. */
  quickFixes: number;
}

export interface TagInfo {
  name: string;
  time: number;
  daysSincePrevious: number | null;
  commits: number | null;
}

export type BranchState = "active" | "stale" | "merged" | "behind";

export interface ProcessBranch {
  name: string;
  time: number;
  author: string;
  ahead: number;
  behind: number;
  state: BranchState;
}

/** Mirrors `ProcessReport` in crates/git/src/analysis/process.rs. */
export interface ProcessReport {
  query: ProcessQuery;
  commits: number;
  conforming: number;
  byType: TypeCount[];
  badExamples: TypeCount[];
  /** Commits up to 10, 50, 200 and 1000 lines changed, and over 1000. */
  sizeBuckets: number[];
  medianLines: number;
  p90Lines: number;
  medianGapSecs: number | null;
  fixMonths: FixMonth[];
  tags: TagInfo[];
  medianTagDays: number | null;
  branches: ProcessBranch[];
  branchCount: number;
  flaggedBranches: number;
  truncated: boolean;
}

/** How the work is done: messages, size of the commits, quick corrections, releases, branches left behind. */
export function analysisProcess(repo: string, query: ProcessQuery, fresh = false): Promise<ProcessReport> {
  return invoke<ProcessReport>("analysis_process", { repo, query, fresh });
}

/** What the Code health page looks at. */
export interface HealthQuery {
  /** A branch; `null` is every branch. */
  branch: string | null;
  /** The last N months; 0 is the whole history. */
  months: number;
  /** A folder or file, from the root of the repository. */
  path: string | null;
  excludeGenerated: boolean;
}

export type Level = "high" | "medium" | "low";

export interface Hotspot {
  path: string;
  commits: number;
  /** An estimate from the indentation of the file as it is now. */
  complexity: number;
  /** Commits times complexity, as a percent of the highest of the list. */
  score: number;
  level: Level;
}

export type CouplingKind = "test" | "sameFolder" | "otherFolder";

export interface Coupling {
  a: string;
  b: string;
  shared: number;
  percent: number;
  kind: CouplingKind;
}

export interface FolderRisk {
  name: string;
  commits: number;
  author: string;
  share: number;
  level: Level;
}

export type SuspectReason = "empty" | "generic" | "manyFiles";

export interface Suspect {
  oid: string;
  subject: string;
  author: string;
  time: number;
  files: number;
  reason: SuspectReason;
}

/** Mirrors `HealthReport` in crates/git/src/analysis/health.rs. */
export interface HealthReport {
  query: HealthQuery;
  commits: number;
  hotspots: Hotspot[];
  coupling: Coupling[];
  folders: FolderRisk[];
  suspects: Suspect[];
  truncated: boolean;
}

/** Where changes pile up and what deserves a look: hotspots, files that change together, folders, odd commits. */
export function analysisHealth(repo: string, query: HealthQuery, fresh = false): Promise<HealthReport> {
  return invoke<HealthReport>("analysis_health", { repo, query, fresh });
}

export type NameProblem = "reserved" | "trailingDotOrSpace" | "badCharacter" | "tooLong" | "notUtf8";

export interface BadName {
  path: string;
  problems: NameProblem[];
}

export interface CaseGroup {
  paths: string[];
}

export interface EolCounts {
  lf: number;
  crlf: number;
  mixed: number;
}

export interface CleanBranch {
  /** `origin/feature`. */
  name: string;
  remote: string;
  time: number;
  author: string;
  ahead: number;
  behind: number;
  state: BranchState;
}

export interface GoneBranch {
  name: string;
  upstream: string;
  /** All of it is in the current branch. */
  merged: boolean;
  ahead: number;
}

/** Mirrors `HygieneReport` in crates/git/src/analysis/hygiene.rs. */
export interface HygieneReport {
  files: number;
  trackedIgnored: string[];
  trackedIgnoredTotal: number;
  caseGroups: CaseGroup[];
  badNames: BadName[];
  badNamesTotal: number;
  eol: EolCounts;
  mixedEol: string[];
  oddExec: string[];
  oddExecTotal: number;
  remoteBranches: CleanBranch[];
  remoteBranchCount: number;
  remoteFlagged: number;
  goneBranches: GoneBranch[];
}

/** Files and names that are a nuisance (as in the index), and the branches to clean up. */
export function analysisHygiene(repo: string): Promise<HygieneReport> {
  return invoke<HygieneReport>("analysis_hygiene", { repo });
}
