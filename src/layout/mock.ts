// Sample data for the layout preview (`?layout`). Nothing here comes from a real repository.
// The real views take real data (see src/workspace); this is only for looking at the design.

import type { FileDiff, Row, Status, StatusEntry } from "../api";
import { groupStatus } from "../lib/groups";
import type { BranchState } from "./Toolbar";
import type { SidebarSection } from "./Sidebar";

export type FileStatus = "M" | "A" | "D" | "R" | "?";

export const tabs = ["nurdiff", "nurgit", "dotfiles"];

export const branch: BranchState = { name: "main", detached: false, ahead: 2, behind: 0, shortOid: "e6c5370" };

export const sections: SidebarSection[] = [
  { key: "branches", title: "Branches", items: ["main", "feature/i18n", "fix/watch-events"], current: "main" },
  { key: "remotes", title: "Remotes", items: ["origin/main", "origin/feature/i18n"] },
  { key: "tags", title: "Tags", items: ["v0.1.0", "v0.0.9"] },
  { key: "stashes", title: "Stashes", items: ["WIP on main: a1b2c3d Add git_version"] },
];

const base = { origPath: null, index: null, worktree: null, conflict: null, untracked: false, submodule: false };
const entry = (path: string, over: Partial<StatusEntry>): StatusEntry => ({ path, ...base, ...over });

const status: Status = {
  branch: { oid: null, head: "main", detached: false, upstream: "origin/main", ahead: 2, behind: 0 },
  entries: [
    entry("crates/git/src/runner.rs", { index: "modified" }),
    entry("docs/piano.md", { index: "added" }),
    entry("src/App.tsx", { worktree: "modified" }),
    entry("src/App.css", { worktree: "modified" }),
    entry("src/old-title.tsx", { worktree: "deleted" }),
    entry("notes.txt", { untracked: true }),
  ],
};

export const groups = groupStatus(status);

const cell = (number: number, text: string, marks?: { start: number; end: number }[]) => ({ number, text, marks });
const rows: Row[] = [
  { kind: "equal", left: cell(12, "  const t = useT();"), right: cell(12, "  const t = useT();") },
  {
    kind: "changed",
    left: cell(13, "  const version = useGitVersion();", [{ start: 8, end: 15 }, { start: 18, end: 33 }]),
    right: cell(13, "  const [git, setGit] = useState(null);", [{ start: 8, end: 19 }, { start: 22, end: 38 }]),
  },
  { kind: "rightOnly", left: null, right: cell(14, "  useEffect(() => {") },
  { kind: "rightOnly", left: null, right: cell(15, "    let gone = false;") },
  { kind: "equal", left: cell(14, ""), right: cell(16, "") },
  { kind: "equal", left: cell(15, "  return ("), right: cell(17, "  return (") },
  { kind: "leftOnly", left: cell(16, "    <main>"), right: null },
  { kind: "rightOnly", left: null, right: cell(18, '    <main className="home">') },
  { kind: "equal", left: cell(17, "      <Logo size={96} />"), right: cell(19, "      <Logo size={96} />") },
];

export const diff: FileDiff = {
  kind: "text",
  rows,
  stats: { equal: 4, changed: 1, leftOnly: 1, rightOnly: 3 },
  hunks: [],
  left: { exists: true, encoding: "utf8", eol: "lf" },
  right: { exists: true, encoding: "utf8", eol: "lf" },
  token: "sample",
};

export const selectedKey = "unstaged:src/App.tsx";
