//! The Overview page of the analysis: the numbers behind it (commits over time, who writes, when, in what).
//!
//! Everything comes from a few `git` commands, read once: one `git log --numstat` for the commits and their authors,
//! `git grep -c` for the lines of the files that are there now, `count-objects` for the size. The answer is kept in
//! `.git/nurgit/` and used again while the branches have not moved (see [`overview`]).
//!
//! What it does *not* do: `git blame`. The share of a person is counted in commits and in lines written over the
//! period, not in lines still alive, and the page says so.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::{
    cached, check_branch, is_generated, language_of, month_of, month_range, now,
    MAX_ANALYSED_COMMITS,
};
use crate::runner::{run_git, text, GitError};
use crate::stage::has_head;

/// A branch whose last commit is older than this many days is "stale".
const STALE_DAYS: i64 = 90;

/// The people that together wrote this share of the commits are the "bus factor".
const BUS_SHARE: f64 = 0.75;

/// What to look at.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OverviewQuery {
    /// A branch (or tag, or commit id); `None` is every branch.
    pub branch: Option<String>,
    /// The last N months; 0 is the whole history.
    #[serde(default)]
    pub months: u32,
    /// Only the commits of this person (the name as the list of authors gives it).
    pub author: Option<String>,
    /// Only what touches this folder or file, from the root of the repository.
    pub path: Option<String>,
    /// Leave out lockfiles, generated and vendored files from the lines.
    #[serde(default)]
    pub exclude_generated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonthCount {
    /// `2026-09`.
    pub month: String,
    pub commits: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthorStat {
    pub name: String,
    pub email: String,
    pub commits: u32,
    pub added: u64,
    pub removed: u64,
    /// Files touched, counted once for each commit that touched them.
    pub files: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Language {
    pub name: String,
    pub lines: u64,
    pub files: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    pub query: OverviewQuery,
    pub commits: u64,
    /// The commits of the period before this one (same length); `None` for the whole history or when it cannot be said.
    pub commits_before: Option<u64>,
    pub contributors: u32,
    /// People with a commit in the last 30 days of the period.
    pub active_last_month: u32,
    /// What `.git` takes: loose objects, packs and garbage.
    pub repo_bytes: u64,
    pub loose_objects: u64,
    /// Loose objects that a pack already holds: `git gc` removes them.
    pub prunable_objects: u64,
    pub garbage_bytes: u64,
    /// Local branches, those with no commit for a long time, and those already in `HEAD`.
    pub branches: u32,
    pub stale_branches: u32,
    pub merged_branches: u32,
    /// One entry for each month of the period, also the ones with no commits.
    pub by_month: Vec<MonthCount>,
    /// 7 days (Monday first) × 24 hours, row by row, of the hour the authors wrote down.
    pub heat: Vec<u32>,
    pub authors: Vec<AuthorStat>,
    /// Everybody of the period, for the filter (the list above is cut by the author filter).
    pub all_authors: Vec<String>,
    /// How many people wrote 75% of the commits.
    pub bus_factor: u32,
    pub languages: Vec<Language>,
    /// Lines of the files that are there now, all languages.
    pub total_lines: u64,
    /// More commits than `MAX_ANALYSED_COMMITS`: the oldest were left out.
    pub truncated: bool,
}

/// The `--since` of a period of `months` months before now (git understands "24 months ago").
fn since_arg(months: u32) -> String {
    format!("--since={months} months ago")
}

fn empty(query: &OverviewQuery) -> Overview {
    Overview {
        query: query.clone(),
        commits: 0,
        commits_before: None,
        contributors: 0,
        active_last_month: 0,
        repo_bytes: 0,
        loose_objects: 0,
        prunable_objects: 0,
        garbage_bytes: 0,
        branches: 0,
        stale_branches: 0,
        merged_branches: 0,
        by_month: Vec::new(),
        heat: vec![0; 7 * 24],
        authors: Vec::new(),
        all_authors: Vec::new(),
        bus_factor: 0,
        languages: Vec::new(),
        total_lines: 0,
        truncated: false,
    }
}

struct Commit {
    name: String,
    email: String,
    /// `2026-09`.
    month: String,
    /// 0 = Monday.
    weekday: usize,
    hour: usize,
    time: i64,
    added: u64,
    removed: u64,
    files: u64,
}

/// Reads the commits of the query with their authors, dates and lines.
fn read_commits(
    program: &str,
    repo: &Path,
    q: &OverviewQuery,
) -> Result<(Vec<Commit>, bool), GitError> {
    let mut args: Vec<String> = vec![
        "-c".into(),
        "core.quotepath=off".into(),
        "log".into(),
        "--use-mailmap".into(),
        "--no-renames".into(),
        "--numstat".into(),
        format!("--max-count={}", MAX_ANALYSED_COMMITS + 1),
        "--date=format:%Y-%m %u %H".into(),
        "--format=%x01%at%x1f%aN%x1f%aE%x1f%ad".into(),
    ];
    if q.months > 0 {
        args.push(since_arg(q.months));
    }
    match &q.branch {
        Some(b) => args.push(b.clone()),
        None => args.push("--all".into()),
    }
    args.push("--".into());
    if let Some(p) = q.path.as_deref().filter(|p| !p.is_empty()) {
        args.push(p.to_string());
    }
    let out = run_git(program, Some(repo), &args)?;
    let log = text(&out.stdout);
    let mut commits = Vec::new();
    for chunk in log.split('\u{1}').skip(1) {
        let (head, lines) = chunk.split_once('\n').unwrap_or((chunk, ""));
        let f: Vec<&str> = head.split('\u{1f}').collect();
        if f.len() < 4 {
            continue;
        }
        let when: Vec<&str> = f[3].split(' ').collect();
        if when.len() < 3 {
            continue;
        }
        let (mut added, mut removed, mut files) = (0u64, 0u64, 0u64);
        for line in lines.lines().filter(|l| !l.is_empty()) {
            let mut parts = line.splitn(3, '\t');
            let (Some(a), Some(r), Some(path)) = (parts.next(), parts.next(), parts.next()) else {
                continue;
            };
            if q.exclude_generated && is_generated(path) {
                continue;
            }
            files += 1;
            // A binary file shows "-" for both: it counts as a file, with no lines.
            added += a.parse::<u64>().unwrap_or(0);
            removed += r.parse::<u64>().unwrap_or(0);
        }
        commits.push(Commit {
            name: f[1].to_string(),
            email: f[2].to_string(),
            month: when[0].to_string(),
            weekday: when[1].parse::<usize>().unwrap_or(1).clamp(1, 7) - 1,
            hour: when[2].parse::<usize>().unwrap_or(0).min(23),
            time: f[0].parse().unwrap_or(0),
            added,
            removed,
            files,
        });
    }
    let truncated = commits.len() > MAX_ANALYSED_COMMITS;
    commits.truncate(MAX_ANALYSED_COMMITS);
    Ok((commits, truncated))
}

fn count_objects(program: &str, repo: &Path) -> Result<HashMap<String, u64>, GitError> {
    let out = run_git(program, Some(repo), &["count-objects", "-v"])?;
    Ok(text(&out.stdout)
        .lines()
        .filter_map(|l| {
            let (k, v) = l.split_once(':')?;
            Some((k.trim().to_string(), v.trim().parse::<u64>().ok()?))
        })
        .collect())
}

/// Branches: how many, how many have not moved for a long time, how many `HEAD` already holds.
fn branch_counts(program: &str, repo: &Path) -> Result<(u32, u32, u32), GitError> {
    let out = run_git(
        program,
        Some(repo),
        &[
            "for-each-ref",
            "--format=%(refname:short)%1f%(committerdate:unix)",
            "refs/heads",
        ],
    )?;
    let limit = now() - STALE_DAYS * 86_400;
    let (mut total, mut stale) = (0u32, 0u32);
    for line in text(&out.stdout).lines() {
        total += 1;
        let at: i64 = line
            .split('\u{1f}')
            .nth(1)
            .and_then(|t| t.parse().ok())
            .unwrap_or(0);
        if at < limit {
            stale += 1;
        }
    }
    let merged = if has_head(program, repo)? {
        let out = run_git(
            program,
            Some(repo),
            &["branch", "--merged", "HEAD", "--format=%(refname:short)"],
        )?;
        let current = run_git(program, Some(repo), &["branch", "--show-current"])
            .map(|o| text(&o.stdout).trim().to_string())
            .unwrap_or_default();
        text(&out.stdout)
            .lines()
            .filter(|b| !b.is_empty() && *b != current)
            .count() as u32
    } else {
        0
    };
    Ok((total, stale, merged))
}

/// The lines of the files that are in the index, by language (binary files are not counted).
fn languages(
    program: &str,
    repo: &Path,
    q: &OverviewQuery,
) -> Result<(Vec<Language>, u64), GitError> {
    if !has_head(program, repo)? {
        return Ok((Vec::new(), 0));
    }
    let mut args: Vec<String> = [
        "-c",
        "core.quotepath=off",
        "grep",
        "-I",
        "--cached",
        "-c",
        "-z",
        "-e",
        "",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    args.push("--".into());
    if let Some(p) = q.path.as_deref().filter(|p| !p.is_empty()) {
        args.push(p.to_string());
    }
    let out = match run_git(program, Some(repo), &args) {
        Ok(o) => o,
        // Exit code 1: nothing matched (only empty files).
        Err(GitError::Failed { code: Some(1), .. }) => return Ok((Vec::new(), 0)),
        Err(e) => return Err(e),
    };
    let mut by: BTreeMap<&'static str, (u64, u32)> = BTreeMap::new();
    let mut total = 0u64;
    for line in text(&out.stdout).lines() {
        let Some((path, n)) = line.rsplit_once('\0') else {
            continue;
        };
        if q.exclude_generated && is_generated(path) {
            continue;
        }
        let n: u64 = n.trim().parse().unwrap_or(0);
        let e = by.entry(language_of(path)).or_default();
        e.0 += n;
        e.1 += 1;
        total += n;
    }
    let mut list: Vec<Language> = by
        .into_iter()
        .map(|(name, (lines, files))| Language {
            name: name.to_string(),
            lines,
            files,
        })
        .collect();
    list.sort_by(|a, b| b.lines.cmp(&a.lines).then(a.name.cmp(&b.name)));
    Ok((list, total))
}

fn compute(program: &str, repo: &Path, q: &OverviewQuery) -> Result<Overview, GitError> {
    let mut o = empty(q);
    let objects = count_objects(program, repo)?;
    let get = |k: &str| objects.get(k).copied().unwrap_or(0);
    o.repo_bytes = (get("size") + get("size-pack") + get("size-garbage")) * 1024;
    o.loose_objects = get("count");
    o.prunable_objects = get("prune-packable");
    o.garbage_bytes = get("size-garbage") * 1024;
    (o.branches, o.stale_branches, o.merged_branches) = branch_counts(program, repo)?;
    if !has_head(program, repo)? {
        return Ok(o);
    }
    let (all, truncated) = read_commits(program, repo, q)?;
    o.truncated = truncated;

    // Everybody of the period, for the filter; the rest looks at the chosen person only.
    let mut names: Vec<String> = all
        .iter()
        .map(|c| c.name.clone())
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    names.sort_by_key(|n| n.to_lowercase());
    o.all_authors = names;
    let commits: Vec<&Commit> = all
        .iter()
        .filter(|c| q.author.as_deref().is_none_or(|a| a == c.name))
        .collect();
    o.commits = commits.len() as u64;

    let mut people: HashMap<(&str, &str), AuthorStat> = HashMap::new();
    let mut months: HashMap<&str, u32> = HashMap::new();
    let newest = commits.iter().map(|c| c.time).max().unwrap_or(0);
    let mut recent: HashSet<&str> = HashSet::new();
    for c in &commits {
        let p = people
            .entry((c.name.as_str(), c.email.as_str()))
            .or_insert_with(|| AuthorStat {
                name: c.name.clone(),
                email: c.email.clone(),
                commits: 0,
                added: 0,
                removed: 0,
                files: 0,
            });
        p.commits += 1;
        p.added += c.added;
        p.removed += c.removed;
        p.files += c.files;
        *months.entry(c.month.as_str()).or_default() += 1;
        o.heat[c.weekday * 24 + c.hour] += 1;
        if c.time >= newest - 30 * 86_400 {
            recent.insert(c.name.as_str());
        }
    }
    o.active_last_month = recent.len() as u32;
    // The same person under two e-mails (no .mailmap) is one name here: merge them for the count and the table.
    let mut by_name: HashMap<String, AuthorStat> = HashMap::new();
    for p in people.into_values() {
        by_name
            .entry(p.name.clone())
            .and_modify(|e| {
                e.commits += p.commits;
                e.added += p.added;
                e.removed += p.removed;
                e.files += p.files;
            })
            .or_insert(p);
    }
    let mut authors: Vec<AuthorStat> = by_name.into_values().collect();
    authors.sort_by(|a, b| b.commits.cmp(&a.commits).then(a.name.cmp(&b.name)));
    o.contributors = authors.len() as u32;
    // The people it takes to reach 75% of the commits.
    let mut sum = 0u64;
    for a in &authors {
        o.bus_factor += 1;
        sum += a.commits as u64;
        if sum as f64 >= BUS_SHARE * o.commits as f64 {
            break;
        }
    }
    authors.truncate(50);
    o.authors = authors;

    if let (Some(first), Some(last)) = (
        commits.iter().map(|c| c.month.as_str()).min(),
        commits.iter().map(|c| c.month.as_str()).max(),
    ) {
        // With a period, show all of its months, also the empty ones at the start and at the end.
        let (start, end) = if q.months > 0 {
            let now_month = month_of(now());
            let from = month_of(now() - (q.months as i64 - 1) * 30 * 86_400 - 15 * 86_400);
            (from.min(first.to_string()), now_month.max(last.to_string()))
        } else {
            (first.to_string(), last.to_string())
        };
        o.by_month = month_range(&start, &end)
            .into_iter()
            .map(|m| MonthCount {
                commits: months.get(m.as_str()).copied().unwrap_or(0),
                month: m,
            })
            .collect();
        if q.months > 0 && o.by_month.len() > q.months as usize {
            let cut = o.by_month.len() - q.months as usize;
            o.by_month.drain(..cut);
        }
    }

    // The period before this one: only when the question is only "when".
    if q.months > 0 && q.author.is_none() {
        let mut args: Vec<String> = vec![
            "rev-list".into(),
            "--count".into(),
            format!("--since={} months ago", q.months * 2),
            format!("--until={} months ago", q.months),
        ];
        args.push(q.branch.clone().unwrap_or_else(|| "--all".into()));
        args.push("--".into());
        if let Some(p) = q.path.as_deref().filter(|p| !p.is_empty()) {
            args.push(p.to_string());
        }
        o.commits_before = text(&run_git(program, Some(repo), &args)?.stdout)
            .trim()
            .parse()
            .ok();
    }

    (o.languages, o.total_lines) = languages(program, repo, q)?;
    Ok(o)
}

/// The overview of the repository for `query`. The answer of the same question is read from `.git/nurgit/` while no
/// branch has moved (and it is the same day); `fresh` ignores it and reads everything again.
pub fn overview(
    program: &str,
    repo: &Path,
    query: &OverviewQuery,
    fresh: bool,
) -> Result<Overview, GitError> {
    let mut q = query.clone();
    q.author = q.author.filter(|a| !a.trim().is_empty());
    q.path = q
        .path
        .map(|p| p.trim().trim_matches('/').to_string())
        .filter(|p| !p.is_empty());
    q.branch = q.branch.filter(|b| !b.trim().is_empty());
    if let Some(b) = &q.branch {
        check_branch(program, repo, b)?;
    }
    cached(program, repo, "overview", &q, fresh, || {
        compute(program, repo, &q)
    })
}

#[cfg(test)]
mod tests;
