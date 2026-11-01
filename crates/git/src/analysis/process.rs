//! The Process page: how the work is done — the messages, the size of the commits, how often a change is corrected
//! soon after, the releases and the branches that have been left behind.
//!
//! One `git log --numstat` for the commits (merges left out: their message and their lines are not work), `for-each-ref`
//! for the tags and the branches (`%(ahead-behind:HEAD)` gives the distance of every branch in one go), and one
//! `rev-list --count` for each of the latest tags.

use std::collections::HashMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::{cached, is_generated, month_of, month_range, now, MAX_ANALYSED_COMMITS};
use crate::runner::{refused, run_git, text, GitError};
use crate::stage::has_head;

/// The conventional types, in the order the page shows them.
pub const CONVENTIONAL_TYPES: [&str; 11] = [
    "feat", "fix", "docs", "style", "refactor", "perf", "test", "build", "ci", "chore", "revert",
];
/// A correction this soon after a change to the same files counts as "quick".
const QUICK_FIX_DAYS: i64 = 7;
/// Pauses longer than this between two commits (nights, weekends, holidays) do not count as a gap.
const MAX_GAP_SECS: i64 = 24 * 3600;
const STALE_DAYS: i64 = 90;
/// A branch this many commits behind the current one is "far behind".
const FAR_BEHIND: u32 = 30;
const MAX_TAGS: usize = 8;
const MAX_BRANCHES: usize = 40;
/// Size buckets of a commit, in lines changed (added plus removed): up to each limit, and over the last.
pub const SIZE_LIMITS: [u64; 4] = [10, 50, 200, 1000];

#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessQuery {
    /// A branch (or tag, or commit id); `None` is every branch.
    pub branch: Option<String>,
    /// The last N months; 0 is the whole history.
    #[serde(default)]
    pub months: u32,
    /// Leave lockfiles, generated and vendored files out of the lines and of the files.
    #[serde(default)]
    pub exclude_generated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TypeCount {
    pub name: String,
    pub count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FixMonth {
    pub month: String,
    pub commits: u32,
    /// Corrections of files that were changed in the 7 days before.
    pub quick_fixes: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TagInfo {
    pub name: String,
    pub time: i64,
    /// Days since the release before it (`None` for the oldest of the list when nothing is older).
    pub days_since_previous: Option<u32>,
    /// Commits since the release before it.
    pub commits: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BranchState {
    /// Still moving.
    Active,
    /// No commit for a long time.
    Stale,
    /// Everything in it is in the current branch already: it can be deleted.
    Merged,
    /// Far behind the current branch.
    Behind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessBranch {
    pub name: String,
    pub time: i64,
    pub author: String,
    /// Commits it has that the current branch does not, and the other way round.
    pub ahead: u32,
    pub behind: u32,
    pub state: BranchState,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessReport {
    pub query: ProcessQuery,
    /// Commits looked at (no merges).
    pub commits: u64,
    /// How many have a conventional message, and how many by type (every type of the list, also with none).
    pub conforming: u64,
    pub by_type: Vec<TypeCount>,
    /// The messages that are not conventional and are written most, with how many times.
    pub bad_examples: Vec<TypeCount>,
    /// Commits by lines changed, up to each of `SIZE_LIMITS` and over the last (5 numbers).
    pub size_buckets: Vec<u32>,
    pub median_lines: u64,
    pub p90_lines: u64,
    /// The middle gap between two commits in a row, pauses over a day left out.
    pub median_gap_secs: Option<u64>,
    pub fix_months: Vec<FixMonth>,
    pub tags: Vec<TagInfo>,
    pub median_tag_days: Option<u32>,
    /// Local branches other than the current one, the ones to look at first.
    pub branches: Vec<ProcessBranch>,
    pub branch_count: u32,
    /// Branches that are not active (stale, merged or far behind).
    pub flagged_branches: u32,
    pub truncated: bool,
}

struct Commit {
    time: i64,
    subject: String,
    lines: u64,
    files: Vec<String>,
}

/// `type(scope)!: text` → the type, when it is one of the conventional ones.
pub fn conventional_type(subject: &str) -> Option<&'static str> {
    let (head, rest) = subject.split_once(':')?;
    if rest.trim().is_empty() {
        return None;
    }
    let head = head.trim_end_matches('!');
    let kind = match head.split_once('(') {
        Some((k, scope)) if scope.ends_with(')') => k,
        Some(_) => return None,
        None => head,
    };
    CONVENTIONAL_TYPES.iter().find(|t| **t == kind).copied()
}

/// A correction: a conventional `fix` or `revert`, or a message that begins with one of those words.
pub fn is_fix(subject: &str) -> bool {
    if matches!(conventional_type(subject), Some("fix" | "revert")) {
        return true;
    }
    let lower = subject.trim_start().to_lowercase();
    ["fix", "hotfix", "revert", "bugfix"].iter().any(|w| {
        lower
            .strip_prefix(w)
            .is_some_and(|rest| rest.chars().next().is_none_or(|c| !c.is_alphanumeric()))
    })
}

/// The value at `percent` (0..=100) of the sorted list, by the nearest rank; 0 for an empty list.
fn percentile(sorted: &[u64], percent: usize) -> u64 {
    if sorted.is_empty() {
        return 0;
    }
    let rank = (percent * sorted.len()).div_ceil(100).max(1);
    sorted[rank.min(sorted.len()) - 1]
}

fn read_commits(
    program: &str,
    repo: &Path,
    q: &ProcessQuery,
) -> Result<(Vec<Commit>, bool), GitError> {
    let mut args: Vec<String> = vec![
        "-c".into(),
        "core.quotepath=off".into(),
        "log".into(),
        "--no-merges".into(),
        "--no-renames".into(),
        "--numstat".into(),
        format!("--max-count={}", MAX_ANALYSED_COMMITS + 1),
        "--format=%x01%at%x1f%s".into(),
    ];
    if q.months > 0 {
        args.push(format!("--since={} months ago", q.months));
    }
    args.push(q.branch.clone().unwrap_or_else(|| "--all".into()));
    args.push("--".into());
    let out = run_git(program, Some(repo), &args)?;
    let log = text(&out.stdout);
    let mut commits = Vec::new();
    for chunk in log.split('\u{1}').skip(1) {
        let (head, rest) = chunk.split_once('\n').unwrap_or((chunk, ""));
        let Some((at, subject)) = head.split_once('\u{1f}') else {
            continue;
        };
        let mut lines = 0u64;
        let mut files = Vec::new();
        for line in rest.lines().filter(|l| !l.is_empty()) {
            let mut p = line.splitn(3, '\t');
            let (Some(a), Some(r), Some(path)) = (p.next(), p.next(), p.next()) else {
                continue;
            };
            if q.exclude_generated && is_generated(path) {
                continue;
            }
            lines += a.parse::<u64>().unwrap_or(0) + r.parse::<u64>().unwrap_or(0);
            files.push(path.to_string());
        }
        commits.push(Commit {
            time: at.parse().unwrap_or(0),
            subject: subject.trim().to_string(),
            lines,
            files,
        });
    }
    let truncated = commits.len() > MAX_ANALYSED_COMMITS;
    commits.truncate(MAX_ANALYSED_COMMITS);
    Ok((commits, truncated))
}

fn tags(program: &str, repo: &Path) -> Result<(Vec<TagInfo>, Option<u32>), GitError> {
    let out = run_git(
        program,
        Some(repo),
        &[
            "for-each-ref",
            "--sort=-creatordate",
            "--format=%(refname:short)%1f%(creatordate:unix)",
            "refs/tags",
        ],
    )?;
    let all: Vec<(String, i64)> = text(&out.stdout)
        .lines()
        .filter_map(|l| {
            let (name, t) = l.split_once('\u{1f}')?;
            Some((name.to_string(), t.parse().ok()?))
        })
        .collect();
    let mut list = Vec::new();
    let mut gaps = Vec::new();
    for (i, (name, time)) in all.iter().enumerate().take(MAX_TAGS) {
        let previous = all.get(i + 1);
        let days = previous.map(|(_, t)| ((time - t).max(0) / 86_400) as u32);
        let commits = previous.and_then(|(p, _)| {
            let range = format!("{p}..{name}");
            let out = run_git(program, Some(repo), &["rev-list", "--count", &range]).ok()?;
            text(&out.stdout).trim().parse::<u32>().ok()
        });
        if let Some(d) = days {
            gaps.push(d as u64);
        }
        list.push(TagInfo {
            name: name.clone(),
            time: *time,
            days_since_previous: days,
            commits,
        });
    }
    gaps.sort_unstable();
    let median = (!gaps.is_empty()).then(|| percentile(&gaps, 50) as u32);
    Ok((list, median))
}

fn branches(program: &str, repo: &Path) -> Result<(Vec<ProcessBranch>, u32, u32), GitError> {
    let current = run_git(program, Some(repo), &["branch", "--show-current"])
        .map(|o| text(&o.stdout).trim().to_string())
        .unwrap_or_default();
    let out = run_git(
        program,
        Some(repo),
        &[
            "for-each-ref",
            "--format=%(refname:short)%1f%(committerdate:unix)%1f%(authorname)%1f%(ahead-behind:HEAD)",
            "refs/heads",
        ],
    )?;
    let limit = now() - STALE_DAYS * 86_400;
    let mut list = Vec::new();
    for line in text(&out.stdout).lines() {
        let f: Vec<&str> = line.split('\u{1f}').collect();
        if f.len() < 4 || f[0] == current {
            continue;
        }
        let time: i64 = f[1].parse().unwrap_or(0);
        let mut nums = f[3]
            .split_whitespace()
            .map(|n| n.parse::<u32>().unwrap_or(0));
        let (ahead, behind) = (nums.next().unwrap_or(0), nums.next().unwrap_or(0));
        let state = if ahead == 0 {
            BranchState::Merged
        } else if time < limit {
            BranchState::Stale
        } else if behind >= FAR_BEHIND {
            BranchState::Behind
        } else {
            BranchState::Active
        };
        list.push(ProcessBranch {
            name: f[0].to_string(),
            time,
            author: f[2].to_string(),
            ahead,
            behind,
            state,
        });
    }
    let count = list.len() as u32;
    let flagged = list
        .iter()
        .filter(|b| b.state != BranchState::Active)
        .count() as u32;
    // The ones that need a look first: stale, then merged, then far behind, then active; newest last within each.
    let rank = |s: BranchState| match s {
        BranchState::Stale => 0,
        BranchState::Merged => 1,
        BranchState::Behind => 2,
        BranchState::Active => 3,
    };
    list.sort_by(|a, b| rank(a.state).cmp(&rank(b.state)).then(a.time.cmp(&b.time)));
    list.truncate(MAX_BRANCHES);
    Ok((list, count, flagged))
}

fn compute(program: &str, repo: &Path, q: &ProcessQuery) -> Result<ProcessReport, GitError> {
    let mut r = ProcessReport {
        query: q.clone(),
        commits: 0,
        conforming: 0,
        by_type: CONVENTIONAL_TYPES
            .iter()
            .map(|t| TypeCount {
                name: t.to_string(),
                count: 0,
            })
            .collect(),
        bad_examples: Vec::new(),
        size_buckets: vec![0; SIZE_LIMITS.len() + 1],
        median_lines: 0,
        p90_lines: 0,
        median_gap_secs: None,
        fix_months: Vec::new(),
        tags: Vec::new(),
        median_tag_days: None,
        branches: Vec::new(),
        branch_count: 0,
        flagged_branches: 0,
        truncated: false,
    };
    if !has_head(program, repo)? {
        return Ok(r);
    }
    (r.tags, r.median_tag_days) = tags(program, repo)?;
    (r.branches, r.branch_count, r.flagged_branches) = branches(program, repo)?;

    let (mut commits, truncated) = read_commits(program, repo, q)?;
    r.truncated = truncated;
    // Oldest first: the order the work happened in.
    commits.reverse();
    r.commits = commits.len() as u64;

    let mut bad: HashMap<String, u32> = HashMap::new();
    let mut sizes: Vec<u64> = Vec::new();
    for c in &commits {
        match conventional_type(&c.subject) {
            Some(t) => {
                r.conforming += 1;
                if let Some(e) = r.by_type.iter_mut().find(|e| e.name == t) {
                    e.count += 1;
                }
            }
            None => *bad.entry(c.subject.to_lowercase()).or_default() += 1,
        }
        let bucket = SIZE_LIMITS
            .iter()
            .position(|l| c.lines <= *l)
            .unwrap_or(SIZE_LIMITS.len());
        r.size_buckets[bucket] += 1;
        sizes.push(c.lines);
    }
    sizes.sort_unstable();
    r.median_lines = percentile(&sizes, 50);
    r.p90_lines = percentile(&sizes, 90);
    let mut examples: Vec<TypeCount> = bad
        .into_iter()
        .map(|(name, count)| TypeCount { name, count })
        .collect();
    examples.sort_by(|a, b| b.count.cmp(&a.count).then(a.name.cmp(&b.name)));
    examples.truncate(3);
    r.bad_examples = examples;

    let mut gaps: Vec<u64> = commits
        .windows(2)
        .map(|w| w[1].time - w[0].time)
        .filter(|g| (0..=MAX_GAP_SECS).contains(g))
        .map(|g| g as u64)
        .collect();
    gaps.sort_unstable();
    r.median_gap_secs = (!gaps.is_empty()).then(|| percentile(&gaps, 50));

    // Corrections soon after a change to the same files, by month.
    let mut touched: HashMap<&str, i64> = HashMap::new();
    let mut months: HashMap<String, (u32, u32)> = HashMap::new();
    for c in &commits {
        let quick = is_fix(&c.subject)
            && c.files.iter().any(|f| {
                touched
                    .get(f.as_str())
                    .is_some_and(|t| c.time - t <= QUICK_FIX_DAYS * 86_400)
            })
            && !c.files.is_empty();
        let e = months.entry(month_of(c.time)).or_default();
        e.0 += 1;
        e.1 += quick as u32;
        for f in &c.files {
            touched.insert(f.as_str(), c.time);
        }
    }
    if let (Some(first), Some(last)) = (months.keys().min(), months.keys().max()) {
        r.fix_months = month_range(first, last)
            .into_iter()
            .map(|m| {
                let (commits, quick_fixes) = months.get(&m).copied().unwrap_or((0, 0));
                FixMonth {
                    month: m,
                    commits,
                    quick_fixes,
                }
            })
            .collect();
    }
    Ok(r)
}

/// The numbers of the Process page for `query` (kept in `.git/nurgit/`; `fresh` reads again).
pub fn process_report(
    program: &str,
    repo: &Path,
    query: &ProcessQuery,
    fresh: bool,
) -> Result<ProcessReport, GitError> {
    let mut q = query.clone();
    q.branch = q.branch.filter(|b| !b.trim().is_empty());
    if let Some(b) = &q.branch {
        super::check_branch(program, repo, b)?;
    }
    if q.months > 1200 {
        return Err(refused("err.analysis.period", q.months.to_string()));
    }
    cached(program, repo, "process", &q, fresh, || {
        compute(program, repo, &q)
    })
}

#[cfg(test)]
mod tests;
