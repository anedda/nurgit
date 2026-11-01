//! The Code health page: where the changes pile up (hotspots), which files always change together (temporal
//! coupling), who writes most of each folder, and the commits that deserve a second look.
//!
//! One `git log --numstat` gives every commit with its files; the complexity of the hotspots is read from the
//! files as they are now (`cat-file --batch`). Nothing here uses `git blame`: the share of a folder is counted in
//! commits of the period, not in lines still alive, and the page says so.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::{cached, is_generated, language_of, MAX_ANALYSED_COMMITS};
use crate::runner::{refused, run_git, run_git_input, text, GitError};
use crate::stage::has_head;

/// Hotspots listed.
const MAX_HOTSPOTS: usize = 8;
/// Files whose complexity is read: the most changed ones.
const COMPLEXITY_POOL: usize = 60;
/// Largest file whose text is read for the complexity.
const MAX_COMPLEX_BYTES: usize = 512 * 1024;
/// Commits touching more files than this say nothing about which files go together (bulk changes).
const MAX_FILES_FOR_COUPLING: usize = 30;
/// Only the most changed files are looked at in pairs (the pairs of a big history would not fit).
const COUPLING_POOL: usize = 300;
const MIN_SHARED: u32 = 5;
const MIN_COUPLING_PERCENT: u32 = 30;
const MAX_COUPLING: usize = 6;
/// A folder needs this many commits to be said anything about.
const MIN_FOLDER_COMMITS: u32 = 10;
const MAX_FOLDERS: usize = 8;
/// A commit touching this many files or more is looked at.
const MANY_FILES: usize = 100;
const MAX_SUSPECTS: usize = 10;

#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthQuery {
    /// A branch (or tag, or commit id); `None` is every branch.
    pub branch: Option<String>,
    /// The last N months; 0 is the whole history.
    #[serde(default)]
    pub months: u32,
    /// Only what touches this folder or file, from the root of the repository.
    pub path: Option<String>,
    /// Leave lockfiles, generated and vendored files out.
    #[serde(default)]
    pub exclude_generated: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Level {
    High,
    Medium,
    Low,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Hotspot {
    pub path: String,
    pub commits: u32,
    /// An estimate from the indentation of the file as it is now (see [`complexity`]).
    pub complexity: u64,
    /// Commits times complexity, as a percent of the highest of the list.
    pub score: u32,
    pub level: Level,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CouplingKind {
    /// A file and its test.
    Test,
    /// Both in the same folder.
    SameFolder,
    /// In different folders: a dependency that no import shows may be behind it.
    OtherFolder,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Coupling {
    pub a: String,
    pub b: String,
    /// Commits that changed both.
    pub shared: u32,
    /// `shared` over the average of the commits of each, as a whole percent.
    pub percent: u32,
    pub kind: CouplingKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderRisk {
    pub name: String,
    pub commits: u32,
    /// Who made the most commits touching the folder, and what share of them.
    pub author: String,
    pub share: u32,
    pub level: Level,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SuspectReason {
    /// No message at all.
    Empty,
    /// "wip", "fix", "update"…
    Generic,
    /// A very high number of files.
    ManyFiles,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Suspect {
    pub oid: String,
    pub subject: String,
    pub author: String,
    pub time: i64,
    pub files: u32,
    pub reason: SuspectReason,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthReport {
    pub query: HealthQuery,
    pub commits: u64,
    pub hotspots: Vec<Hotspot>,
    pub coupling: Vec<Coupling>,
    pub folders: Vec<FolderRisk>,
    pub suspects: Vec<Suspect>,
    pub truncated: bool,
}

struct Commit {
    oid: String,
    time: i64,
    author: String,
    subject: String,
    files: Vec<String>,
}

/// A rough measure of how hard a file is to read: every non-blank line counts one, plus one for each level of
/// indentation (4 spaces, or a tab). A long file with deep nesting scores high; a flat one scores its length.
pub fn complexity(content: &str) -> u64 {
    content
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| {
            let mut width = 0u64;
            for c in l.chars() {
                match c {
                    ' ' => width += 1,
                    '\t' => width += 4,
                    _ => break,
                }
            }
            1 + width / 4
        })
        .sum()
}

/// The messages that say nothing: a word or two like "wip", "fix", "update", "changes".
pub fn is_generic_message(subject: &str) -> bool {
    let s = subject.trim().trim_end_matches(['.', '!']).to_lowercase();
    const WORDS: [&str; 20] = [
        "wip", "fix", "fixes", "update", "updates", "changes", "change", "misc", "stuff", "temp",
        "tmp", "test", "tests", "asdf", "work", "more", "commit", "save", "fixed", "minor",
    ];
    s.is_empty()
        || s == "-"
        || s == "."
        || WORDS.contains(&s.as_str())
        || s.chars().all(|c| !c.is_alphanumeric())
}

/// `src/a.ts` and `src/a.test.ts` (or `a_test.py`, `test_a.py`, `tests/a.py`) are a file and its test.
fn is_test_pair(a: &str, b: &str) -> bool {
    fn stem(path: &str) -> String {
        let name = path.rsplit('/').next().unwrap_or(path);
        let base = name.split('.').next().unwrap_or(name).to_lowercase();
        let base = base.strip_prefix("test_").unwrap_or(&base);
        let base = base.strip_suffix("_test").unwrap_or(base);
        base.to_string()
    }
    fn looks_like_test(path: &str) -> bool {
        let lower = path.to_lowercase();
        lower.contains(".test.")
            || lower.contains(".spec.")
            || lower.contains("_test.")
            || lower.contains("test_")
            || lower
                .split('/')
                .any(|d| d == "tests" || d == "test" || d == "__tests__")
    }
    stem(a) == stem(b) && looks_like_test(a) != looks_like_test(b)
}

fn dir_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(d, _)| d)
}

fn read_commits(
    program: &str,
    repo: &Path,
    q: &HealthQuery,
) -> Result<(Vec<Commit>, bool), GitError> {
    let mut args: Vec<String> = vec![
        "-c".into(),
        "core.quotepath=off".into(),
        "log".into(),
        "--no-merges".into(),
        "--no-renames".into(),
        "--numstat".into(),
        format!("--max-count={}", MAX_ANALYSED_COMMITS + 1),
        "--format=%x01%H%x1f%at%x1f%aN%x1f%s".into(),
    ];
    if q.months > 0 {
        args.push(format!("--since={} months ago", q.months));
    }
    args.push(q.branch.clone().unwrap_or_else(|| "--all".into()));
    args.push("--".into());
    if let Some(p) = q.path.as_deref().filter(|p| !p.is_empty()) {
        args.push(p.to_string());
    }
    let out = run_git(program, Some(repo), &args)?;
    let log = text(&out.stdout);
    let mut commits = Vec::new();
    for chunk in log.split('\u{1}').skip(1) {
        let (head, rest) = chunk.split_once('\n').unwrap_or((chunk, ""));
        let f: Vec<&str> = head.split('\u{1f}').collect();
        if f.len() < 4 {
            continue;
        }
        let files = rest
            .lines()
            .filter(|l| !l.is_empty())
            .filter_map(|l| l.splitn(3, '\t').nth(2))
            .filter(|p| !(q.exclude_generated && is_generated(p)))
            .map(str::to_string)
            .collect();
        commits.push(Commit {
            oid: f[0].to_string(),
            time: f[1].parse().unwrap_or(0),
            author: f[2].to_string(),
            subject: f[3].trim().to_string(),
            files,
        });
    }
    let truncated = commits.len() > MAX_ANALYSED_COMMITS;
    commits.truncate(MAX_ANALYSED_COMMITS);
    Ok((commits, truncated))
}

/// The text of files at `rev`, by path; what is missing, binary or too big is left out.
fn read_files(
    program: &str,
    repo: &Path,
    rev: &str,
    paths: &[&str],
) -> Result<HashMap<String, String>, GitError> {
    if paths.is_empty() {
        return Ok(HashMap::new());
    }
    let input: String = paths.iter().map(|p| format!("{rev}:{p}\n")).collect();
    let out = run_git_input(
        program,
        Some(repo),
        &["cat-file", "--batch"],
        input.as_bytes(),
    )?;
    let bytes = out.stdout;
    let mut result = HashMap::new();
    let mut at = 0usize;
    for path in paths {
        let Some(nl) = bytes[at..].iter().position(|b| *b == b'\n') else {
            break;
        };
        let header = String::from_utf8_lossy(&bytes[at..at + nl]).into_owned();
        at += nl + 1;
        let mut f = header.split(' ');
        let size = match (f.next(), f.next(), f.next()) {
            (Some(_), Some("blob"), Some(n)) => n.parse::<usize>().ok(),
            _ => None,
        };
        // A missing path has only the header line; a blob has its content and a newline after it.
        let Some(size) = size else { continue };
        let body = &bytes[at..(at + size).min(bytes.len())];
        at += size + 1;
        if size <= MAX_COMPLEX_BYTES && !body.contains(&0) {
            result.insert(
                (*path).to_string(),
                String::from_utf8_lossy(body).into_owned(),
            );
        }
    }
    Ok(result)
}

fn level_of(score: u32) -> Level {
    match score {
        50.. => Level::High,
        20.. => Level::Medium,
        _ => Level::Low,
    }
}

fn compute(program: &str, repo: &Path, q: &HealthQuery) -> Result<HealthReport, GitError> {
    let mut r = HealthReport {
        query: q.clone(),
        commits: 0,
        hotspots: Vec::new(),
        coupling: Vec::new(),
        folders: Vec::new(),
        suspects: Vec::new(),
        truncated: false,
    };
    if !has_head(program, repo)? {
        return Ok(r);
    }
    let (commits, truncated) = read_commits(program, repo, q)?;
    r.truncated = truncated;
    r.commits = commits.len() as u64;

    // Commits by file.
    let mut per_file: HashMap<&str, u32> = HashMap::new();
    for c in &commits {
        for f in &c.files {
            *per_file.entry(f.as_str()).or_default() += 1;
        }
    }

    // Hotspots: the files changed most, weighed by how hard they are to read now.
    let mut by_count: Vec<(&str, u32)> = per_file.iter().map(|(f, n)| (*f, *n)).collect();
    by_count.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    let rev = q.branch.as_deref().unwrap_or("HEAD");
    let pool: Vec<&str> = by_count
        .iter()
        .filter(|(f, _)| !matches!(language_of(f), "Markdown and text" | "Config"))
        .take(COMPLEXITY_POOL)
        .map(|(f, _)| *f)
        .collect();
    let contents = read_files(program, repo, rev, &pool)?;
    let mut scored: Vec<(String, u32, u64)> = pool
        .iter()
        .filter_map(|f| {
            let c = complexity(contents.get(*f)?);
            Some(((*f).to_string(), per_file[f], c.max(1)))
        })
        .collect();
    scored.sort_by(|a, b| {
        (b.1 as u64 * b.2)
            .cmp(&(a.1 as u64 * a.2))
            .then(a.0.cmp(&b.0))
    });
    scored.truncate(MAX_HOTSPOTS);
    let top = scored.first().map_or(1, |s| s.1 as u64 * s.2).max(1);
    r.hotspots = scored
        .into_iter()
        .map(|(path, commits, complexity)| {
            let score = ((commits as u64 * complexity * 100) / top) as u32;
            Hotspot {
                path,
                commits,
                complexity,
                score,
                level: level_of(score),
            }
        })
        .collect();

    // Temporal coupling: the pairs of the most changed files that change in the same commits.
    let pool: HashMap<&str, usize> = by_count
        .iter()
        .take(COUPLING_POOL)
        .enumerate()
        .map(|(i, (f, _))| (*f, i))
        .collect();
    let mut pairs: HashMap<(usize, usize), u32> = HashMap::new();
    for c in &commits {
        if c.files.len() > MAX_FILES_FOR_COUPLING {
            continue;
        }
        let mut ids: Vec<usize> = c
            .files
            .iter()
            .filter_map(|f| pool.get(f.as_str()).copied())
            .collect();
        ids.sort_unstable();
        ids.dedup();
        for (i, a) in ids.iter().enumerate() {
            for b in &ids[i + 1..] {
                *pairs.entry((*a, *b)).or_default() += 1;
            }
        }
    }
    let names: Vec<&str> = {
        let mut v = vec![""; pool.len()];
        for (f, i) in &pool {
            v[*i] = f;
        }
        v
    };
    let mut coupling: Vec<Coupling> = pairs
        .into_iter()
        .filter(|(_, shared)| *shared >= MIN_SHARED)
        .filter_map(|((a, b), shared)| {
            let (ca, cb) = (per_file[names[a]], per_file[names[b]]);
            let percent = ((shared as u64 * 200) / (ca as u64 + cb as u64)) as u32;
            (percent >= MIN_COUPLING_PERCENT).then(|| Coupling {
                a: names[a].to_string(),
                b: names[b].to_string(),
                shared,
                percent: percent.min(100),
                kind: if is_test_pair(names[a], names[b]) {
                    CouplingKind::Test
                } else if dir_of(names[a]) == dir_of(names[b]) {
                    CouplingKind::SameFolder
                } else {
                    CouplingKind::OtherFolder
                },
            })
        })
        .collect();
    coupling.sort_by(|x, y| {
        y.percent
            .cmp(&x.percent)
            .then(y.shared.cmp(&x.shared))
            .then(x.a.cmp(&y.a))
            .then(x.b.cmp(&y.b))
    });
    coupling.truncate(MAX_COUPLING);
    r.coupling = coupling;

    // Who writes each folder: the first folder of the path, by commits that touched it.
    let mut folders: HashMap<String, (u32, HashMap<&str, u32>)> = HashMap::new();
    for c in &commits {
        let touched: HashSet<&str> = c
            .files
            .iter()
            .filter_map(|f| f.split_once('/').map(|(d, _)| d))
            .collect();
        for d in touched {
            let e = folders.entry(format!("{d}/")).or_default();
            e.0 += 1;
            *e.1.entry(c.author.as_str()).or_default() += 1;
        }
    }
    let mut risks: Vec<FolderRisk> = folders
        .into_iter()
        .filter(|(_, (n, _))| *n >= MIN_FOLDER_COMMITS)
        .map(|(name, (commits, authors))| {
            let (author, top) = authors
                .iter()
                .max_by(|a, b| a.1.cmp(b.1).then(b.0.cmp(a.0)))
                .map(|(a, n)| ((*a).to_string(), *n))
                .unwrap_or_default();
            let share = (top * 100 / commits.max(1)).min(100);
            let level = match share {
                80.. => Level::High,
                60.. => Level::Medium,
                _ => Level::Low,
            };
            FolderRisk {
                name,
                commits,
                author,
                share,
                level,
            }
        })
        .collect();
    risks.sort_by(|a, b| {
        b.share
            .cmp(&a.share)
            .then(b.commits.cmp(&a.commits))
            .then(a.name.cmp(&b.name))
    });
    risks.truncate(MAX_FOLDERS);
    r.folders = risks;

    // Commits worth a second look, the newest first.
    r.suspects = commits
        .iter()
        .filter_map(|c| {
            let reason = if c.subject.is_empty() {
                SuspectReason::Empty
            } else if is_generic_message(&c.subject) {
                SuspectReason::Generic
            } else if c.files.len() >= MANY_FILES {
                SuspectReason::ManyFiles
            } else {
                return None;
            };
            Some(Suspect {
                oid: c.oid.clone(),
                subject: c.subject.clone(),
                author: c.author.clone(),
                time: c.time,
                files: c.files.len() as u32,
                reason,
            })
        })
        .take(MAX_SUSPECTS)
        .collect();
    Ok(r)
}

/// The numbers of the Code health page for `query` (kept in `.git/nurgit/`; `fresh` reads again).
pub fn health_report(
    program: &str,
    repo: &Path,
    query: &HealthQuery,
    fresh: bool,
) -> Result<HealthReport, GitError> {
    let mut q = query.clone();
    q.branch = q.branch.filter(|b| !b.trim().is_empty());
    q.path = q
        .path
        .map(|p| p.trim().trim_matches('/').to_string())
        .filter(|p| !p.is_empty());
    if let Some(b) = &q.branch {
        super::check_branch(program, repo, b)?;
    }
    if q.months > 1200 {
        return Err(refused("err.analysis.period", q.months.to_string()));
    }
    cached(program, repo, "health", &q, fresh, || {
        compute(program, repo, &q)
    })
}

#[cfg(test)]
mod tests;
