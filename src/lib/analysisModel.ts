/** The pure parts of the analysis page: the numbers it shows, from what Rust sent (no browser, so they are tested). */
import type { AuthorStat, MonthCount } from "../api";

/** `1536` → `1.5 KB`; the size of the repository, a file. */
export function formatBytes(n: number): string {
  if (!Number.isFinite(n) || n < 0) return "0 B";
  const units = ["B", "KB", "MB", "GB", "TB"];
  let v = n;
  let i = 0;
  while (v >= 1024 && i < units.length - 1) {
    v /= 1024;
    i++;
  }
  return `${i === 0 ? v : v < 10 ? v.toFixed(2) : v < 100 ? v.toFixed(1) : Math.round(v)} ${units[i]}`.replace(/\.?0+ (?=[KMGT]?B)/, (m) => (m.startsWith(".") ? " " : m));
}

/** The change from `before` to `now`, as a whole percent; `null` when there is nothing to compare with. */
export function percentChange(now: number, before: number | null): number | null {
  if (before === null || before <= 0) return null;
  return Math.round(((now - before) / before) * 100);
}

/** Which of `levels` steps (0 = none) a count falls in, against the busiest slot. */
export function heatLevel(value: number, max: number, levels = 4): number {
  if (value <= 0 || max <= 0) return 0;
  return Math.max(1, Math.min(levels, Math.ceil((value / max) * levels)));
}

/** The busiest and the quietest month of the list (the quietest counts only the months inside the history). */
export function monthExtremes(months: readonly MonthCount[]): { peak: MonthCount | null; low: MonthCount | null } {
  if (months.length === 0) return { peak: null, low: null };
  let peak = months[0];
  let low = months[0];
  for (const m of months) {
    if (m.commits > peak.commits) peak = m;
    if (m.commits < low.commits) low = m;
  }
  return { peak, low };
}

/** The busiest day and the busiest 3-hour stretch of the week, from a 7×24 grid (Monday first); `null` when it is empty. */
export function busiestSlot(heat: readonly number[]): { day: number; from: number; to: number; share: number } | null {
  const total = heat.reduce((a, b) => a + b, 0);
  if (heat.length !== 7 * 24 || total === 0) return null;
  let best = { day: 0, from: 0, count: -1 };
  for (let d = 0; d < 7; d++) {
    for (let h = 0; h < 24; h++) {
      let sum = 0;
      for (let k = 0; k < 3; k++) sum += heat[d * 24 + ((h + k) % 24)];
      if (sum > best.count) best = { day: d, from: h, count: sum };
    }
  }
  return { day: best.day, from: best.from, to: (best.from + 3) % 24, share: Math.round((best.count / total) * 100) };
}

/** The share of the commits after 22:00 or before 6:00, as a whole percent. */
export function nightShare(heat: readonly number[]): number {
  const total = heat.reduce((a, b) => a + b, 0);
  if (heat.length !== 7 * 24 || total === 0) return 0;
  let night = 0;
  for (let d = 0; d < 7; d++) for (let h = 0; h < 24; h++) if (h >= 22 || h < 6) night += heat[d * 24 + h];
  return Math.round((night / total) * 100);
}

/** What part of the commits one person wrote, as a whole percent. */
export function commitShare(author: AuthorStat, total: number): number {
  return total > 0 ? Math.round((author.commits / total) * 100) : 0;
}

/** The languages as pieces of a bar: the biggest five, the rest together as "Other". */
export function languagePieces<T extends { name: string; lines: number }>(list: readonly T[], keep = 5): { name: string; lines: number; rest: boolean }[] {
  const head = list.slice(0, keep).map((l) => ({ name: l.name, lines: l.lines, rest: false }));
  const tail = list.slice(keep).reduce((a, l) => a + l.lines, 0);
  return tail > 0 ? [...head, { name: "", lines: tail, rest: true }] : head;
}

/** A month label's short name from `2026-09` (the locale gives the words). */
export function monthLabel(month: string, locale: string | undefined, withYear = false): string {
  const [y, m] = month.split("-").map(Number);
  if (!y || !m) return month;
  return new Intl.DateTimeFormat(locale, { month: "short", ...(withYear ? { year: "2-digit" } : {}) , timeZone: "UTC" }).format(new Date(Date.UTC(y, m - 1, 1)));
}

/** A word for a shell: in single quotes, with a quote inside closed and written escaped. */
export function shellQuote(s: string): string {
  return `'${s.replace(/'/g, `'\\''`)}'`;
}

/** The command that moves a file's versions to Git LFS in every commit (it rewrites history). Only shown, never run. */
export function lfsCommand(path: string): string {
  return `git lfs migrate import --include=${shellQuote(path)} --everything`;
}

/** The command that removes a file from every commit (it rewrites history). Only shown, never run. */
export function removeCommand(path: string): string {
  return `git filter-repo --invert-paths --path ${shellQuote(path)}`;
}

/** `2026-Q3` as the quarter and the year, short: `Q3 26`. */
export function quarterLabel(quarter: string): string {
  const m = /^(\d{4})-Q([1-4])$/.exec(quarter);
  return m ? `Q${m[2]} ${m[1].slice(2)}` : quarter;
}

/** What part of the whole a size is, as a whole percent (0 when the whole is empty). */
export function sizeShare(part: number, whole: number): number {
  return whole > 0 ? Math.round((part / whole) * 100) : 0;
}

/** A gap between commits as hours and minutes: `3 h 20 min`, `45 min`, `2 h`. */
export function formatGap(secs: number | null): string {
  if (secs === null || !Number.isFinite(secs) || secs < 0) return "—";
  const minutes = Math.round(secs / 60);
  if (minutes < 1) return "< 1 min";
  const h = Math.floor(minutes / 60);
  const m = minutes % 60;
  return h === 0 ? `${m} min` : m === 0 ? `${h} h` : `${h} h ${m} min`;
}

/** A part of the commits as a whole percent, 0 when there are none. */
export function percentOf(part: number, whole: number): number {
  return whole > 0 ? Math.round((part / whole) * 100) : 0;
}

/** The rate of quick corrections of a month, as a fraction (0..1). */
export function fixRate(month: { commits: number; quickFixes: number }): number {
  return month.commits > 0 ? month.quickFixes / month.commits : 0;
}

/** Stops git tracking a file, leaving it on the disk (it is for `.gitignore` to keep it out afterwards). */
export function untrackCommand(path: string): string {
  return `git rm --cached -- ${shellQuote(path)}`;
}

/** Takes the executable bit off a file. */
export function chmodCommand(path: string): string {
  return `git update-index --chmod=-x -- ${shellQuote(path)}`;
}

/** Deletes a branch on the server. */
export function deleteRemoteCommand(remote: string, branch: string): string {
  return `git push ${shellQuote(remote)} --delete ${shellQuote(branch)}`;
}

/** Deletes a local branch that is already merged (git refuses when it is not). */
export function deleteLocalCommand(name: string): string {
  return `git branch -d ${shellQuote(name)}`;
}
