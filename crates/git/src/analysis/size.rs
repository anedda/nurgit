//! The Size page: where the weight of the repository is, and what history keeps that the files no longer have.
//!
//! One `rev-list --objects` lists every object with the path it was first seen under, `cat-file --batch-check` gives
//! each its size and its size in the packs, and one `log --raw` tells which commit brought each file in. Nothing is
//! ever changed: the page suggests a command to copy (`git lfs migrate`), it does not run it.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::cached;
use crate::runner::{run_git, run_git_input, text, GitError};
use crate::stage::has_head;

/// The files of the list: the biggest ones, no more.
pub const MAX_BIG_FILES: usize = 500;
/// The folders of the map; the rest is added up as one.
const MAX_FOLDERS: usize = 12;

/// Which commits the objects are looked for from.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SizeScope {
    /// Every branch, tag and stash.
    #[default]
    All,
    /// What the current branch reaches.
    Current,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SizeQuery {
    #[serde(default)]
    pub scope: SizeScope,
    /// The files of the list weigh at least this much (the biggest version counts).
    #[serde(default)]
    pub min_bytes: u64,
    /// Also what the reflog still reaches.
    #[serde(default)]
    pub include_reflog: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderSize {
    /// The first folder of the path; `.` for the files at the root.
    pub name: String,
    /// What every version of every file takes in the packs, and what it is worth uncompressed.
    pub disk: u64,
    pub logical: u64,
    pub files: u32,
    /// The extensions that weigh most here, heaviest first.
    pub top_extensions: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuarterSize {
    /// `2026-Q3`.
    pub quarter: String,
    /// What the new objects of the quarter take on disk, and the total so far.
    pub added: u64,
    pub cumulative: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BigFile {
    pub path: String,
    /// Its biggest version.
    pub size: u64,
    pub disk: u64,
    /// All its versions together, on disk.
    pub cumulative_disk: u64,
    pub versions: u32,
    /// The file is in the last commit of the branch (or `HEAD`).
    pub in_head: bool,
    /// The commit that brought in its biggest version.
    pub commit: Option<String>,
    pub author: Option<String>,
    pub time: Option<i64>,
    pub subject: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SizeReport {
    pub query: SizeQuery,
    /// What `.git` takes.
    pub repo_bytes: u64,
    pub objects: u64,
    /// Objects nothing reaches (not even the reflog) and what they take: `git gc` removes them after two weeks.
    pub unreachable_objects: u64,
    pub unreachable_bytes: u64,
    pub total_disk: u64,
    pub total_logical: u64,
    pub folders: Vec<FolderSize>,
    pub growth: Vec<QuarterSize>,
    /// The biggest files, biggest first, at least `min_bytes` each.
    pub files: Vec<BigFile>,
    /// How many files (by path) have a version over 10, 50 and 100 MB.
    pub over_10: u32,
    pub over_50: u32,
    pub over_100: u32,
    /// What the files of the list that are no longer in `HEAD` take on disk, all their versions: what would go away
    /// if the history lost them.
    pub history_only_bytes: u64,
}

const MB: u64 = 1024 * 1024;

struct Obj {
    size: u64,
    disk: u64,
    path: String,
}

/// Every blob of the repository from `scope`, with the first path it was seen under.
fn blobs(
    program: &str,
    repo: &Path,
    scope: SizeScope,
    reflog: bool,
) -> Result<HashMap<String, Obj>, GitError> {
    let mut args = vec!["-c", "core.quotepath=off", "rev-list", "--objects"];
    args.push(match scope {
        SizeScope::All => "--all",
        SizeScope::Current => "HEAD",
    });
    if reflog {
        args.push("--reflog");
    }
    let listed = run_git(program, Some(repo), &args)?;
    // `cat-file` takes "<oid> <path>": the path comes back in `%(rest)`.
    let checked = run_git_input(
        program,
        Some(repo),
        &[
            "cat-file",
            "--batch-check=%(objecttype) %(objectname) %(objectsize) %(objectsize:disk) %(rest)",
        ],
        &listed.stdout,
    )?;
    let mut out = HashMap::new();
    for line in text(&checked.stdout).lines() {
        let mut f = line.splitn(5, ' ');
        let (Some("blob"), Some(oid), Some(size), Some(disk)) =
            (f.next(), f.next(), f.next(), f.next())
        else {
            continue;
        };
        out.entry(oid.to_string()).or_insert_with(|| Obj {
            size: size.parse().unwrap_or(0),
            disk: disk.parse().unwrap_or(0),
            path: f.next().unwrap_or("").to_string(),
        });
    }
    Ok(out)
}

/// The commit that first brought in each blob (the oldest one wins), for the blobs asked for (all when `wanted` is
/// `None`).
struct Intro {
    oid: String,
    author: String,
    time: i64,
    subject: String,
}

fn introductions(
    program: &str,
    repo: &Path,
    scope: SizeScope,
    reflog: bool,
) -> Result<HashMap<String, Intro>, GitError> {
    let mut args = vec![
        "-c",
        "core.quotepath=off",
        "log",
        "--raw",
        "--no-abbrev",
        "--no-renames",
        "--diff-filter=AM",
        "--format=%x01%H%x1f%aN%x1f%at%x1f%s",
    ];
    args.push(match scope {
        SizeScope::All => "--all",
        SizeScope::Current => "HEAD",
    });
    if reflog {
        args.push("--reflog");
    }
    let out = run_git(program, Some(repo), &args)?;
    let log = text(&out.stdout);
    let mut by_blob: HashMap<String, Intro> = HashMap::new();
    // Newest first: a later (older) commit that brings in the same blob replaces the one before.
    for chunk in log.split('\u{1}').skip(1) {
        let (head, rest) = chunk.split_once('\n').unwrap_or((chunk, ""));
        let f: Vec<&str> = head.split('\u{1f}').collect();
        if f.len() < 4 {
            continue;
        }
        for line in rest.lines().filter(|l| l.starts_with(':')) {
            let new = line.split_whitespace().nth(3).unwrap_or("");
            if new.is_empty() || new.bytes().all(|b| b == b'0') {
                continue;
            }
            by_blob.insert(
                new.to_string(),
                Intro {
                    oid: f[0].to_string(),
                    author: f[1].to_string(),
                    time: f[2].parse().unwrap_or(0),
                    subject: f[3].to_string(),
                },
            );
        }
    }
    Ok(by_blob)
}

/// `2026-Q3` of a time in seconds (UTC).
fn quarter_of(secs: i64) -> String {
    let month: u32 = super::month_of(secs)[5..7].parse().unwrap_or(1);
    format!("{}-Q{}", &super::month_of(secs)[..4], (month - 1) / 3 + 1)
}

fn extension_of(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    match name.rsplit_once('.') {
        Some((stem, e)) if !stem.is_empty() => format!(".{}", e.to_ascii_lowercase()),
        _ => String::new(),
    }
}

/// How many objects there are, how many nothing reaches (not even the reflog) and what those take on disk.
fn unreachable(program: &str, repo: &Path) -> Result<(u64, u64, u64), GitError> {
    let all = run_git(
        program,
        Some(repo),
        &[
            "cat-file",
            "--batch-all-objects",
            "--batch-check=%(objectname) %(objectsize:disk)",
        ],
    )?;
    let listed = run_git(
        program,
        Some(repo),
        &[
            "rev-list",
            "--objects",
            "--all",
            "--reflog",
            "--no-object-names",
        ],
    )?;
    let listed = text(&listed.stdout);
    let reachable: HashSet<&str> = listed.lines().collect();
    let all = text(&all.stdout);
    let (mut objects, mut count, mut bytes) = (0u64, 0u64, 0u64);
    for line in all.lines() {
        let Some((oid, disk)) = line.split_once(' ') else {
            continue;
        };
        objects += 1;
        if !reachable.contains(oid) {
            count += 1;
            bytes += disk.parse::<u64>().unwrap_or(0);
        }
    }
    Ok((objects, count, bytes))
}
fn compute(program: &str, repo: &Path, q: &SizeQuery) -> Result<SizeReport, GitError> {
    let objects = run_git(program, Some(repo), &["count-objects", "-v"])?;
    let get = |k: &str| {
        text(&objects.stdout)
            .lines()
            .find_map(|l| {
                let (key, v) = l.split_once(':')?;
                (key.trim() == k).then(|| v.trim().parse::<u64>().ok())?
            })
            .unwrap_or(0)
    };
    let repo_bytes = (get("size") + get("size-pack") + get("size-garbage")) * 1024;
    let mut report = SizeReport {
        query: q.clone(),
        repo_bytes,
        objects: 0,
        unreachable_objects: 0,
        unreachable_bytes: 0,
        total_disk: 0,
        total_logical: 0,
        folders: Vec::new(),
        growth: Vec::new(),
        files: Vec::new(),
        over_10: 0,
        over_50: 0,
        over_100: 0,
        history_only_bytes: 0,
    };
    if !has_head(program, repo)? {
        return Ok(report);
    }

    let all = blobs(program, repo, q.scope, q.include_reflog)?;
    let intro = introductions(program, repo, q.scope, q.include_reflog)?;
    // The paths of the last commit: a file is "in HEAD" when its path is there.
    let tree = run_git(
        program,
        Some(repo),
        &[
            "-c",
            "core.quotepath=off",
            "ls-tree",
            "-r",
            "--name-only",
            "HEAD",
        ],
    )?;
    let tree = text(&tree.stdout);
    let in_head: HashSet<&str> = tree.lines().collect();

    // The weight by folder, the weight by quarter, and each path with all its versions.
    struct Agg<'a> {
        size: u64,
        disk: u64,
        cumulative: u64,
        versions: u32,
        oid: &'a str,
    }
    struct Folder {
        disk: u64,
        logical: u64,
        paths: HashSet<String>,
        exts: HashMap<String, u64>,
    }
    let mut paths: HashMap<&str, Agg> = HashMap::new();
    let mut folders: HashMap<String, Folder> = HashMap::new();
    let mut quarters: BTreeMap<String, u64> = BTreeMap::new();
    for (oid, o) in &all {
        if o.path.is_empty() {
            continue;
        }
        report.total_disk += o.disk;
        report.total_logical += o.size;
        let a = paths.entry(o.path.as_str()).or_insert(Agg {
            size: 0,
            disk: 0,
            cumulative: 0,
            versions: 0,
            oid: oid.as_str(),
        });
        a.cumulative += o.disk;
        a.versions += 1;
        if o.size >= a.size {
            (a.size, a.disk, a.oid) = (o.size, o.disk, oid.as_str());
        }
        let name = o.path.split_once('/').map_or(".", |(first, _)| first);
        let f = folders.entry(name.to_string()).or_insert(Folder {
            disk: 0,
            logical: 0,
            paths: HashSet::new(),
            exts: HashMap::new(),
        });
        f.disk += o.disk;
        f.logical += o.size;
        f.paths.insert(o.path.clone());
        *f.exts.entry(extension_of(&o.path)).or_default() += o.size;
        if let Some(i) = intro.get(oid) {
            *quarters.entry(quarter_of(i.time)).or_default() += o.disk;
        }
    }

    let mut list: Vec<(String, Folder)> = folders.into_iter().collect();
    list.sort_by(|a, b| b.1.disk.cmp(&a.1.disk).then(a.0.cmp(&b.0)));
    let mut rest = FolderSize {
        name: String::new(),
        disk: 0,
        logical: 0,
        files: 0,
        top_extensions: Vec::new(),
    };
    for (i, (name, f)) in list.into_iter().enumerate() {
        if i < MAX_FOLDERS {
            let mut exts: Vec<(String, u64)> =
                f.exts.into_iter().filter(|(e, _)| !e.is_empty()).collect();
            exts.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
            report.folders.push(FolderSize {
                name,
                disk: f.disk,
                logical: f.logical,
                files: f.paths.len() as u32,
                top_extensions: exts.into_iter().take(3).map(|(e, _)| e).collect(),
            });
        } else {
            rest.disk += f.disk;
            rest.logical += f.logical;
            rest.files += f.paths.len() as u32;
        }
    }
    if rest.files > 0 {
        report.folders.push(rest);
    }

    // Every quarter from the first to the last, also the empty ones, with the total so far.
    if let (Some(first), Some(last)) = (quarters.keys().next(), quarters.keys().next_back()) {
        let step = |(y, qn): (i32, u32)| if qn == 4 { (y + 1, 1) } else { (y, qn + 1) };
        let parse = |s: &str| {
            (
                s[..4].parse::<i32>().unwrap_or(0),
                s[6..].parse::<u32>().unwrap_or(1),
            )
        };
        let (mut cur, end) = (parse(first), parse(last));
        let mut sum = 0u64;
        while cur <= end && report.growth.len() < 400 {
            let key = format!("{:04}-Q{}", cur.0, cur.1);
            let added = quarters.get(&key).copied().unwrap_or(0);
            sum += added;
            report.growth.push(QuarterSize {
                quarter: key,
                added,
                cumulative: sum,
            });
            cur = step(cur);
        }
    }

    for a in paths.values() {
        if a.size >= 10 * MB {
            report.over_10 += 1;
        }
        if a.size >= 50 * MB {
            report.over_50 += 1;
        }
        if a.size >= 100 * MB {
            report.over_100 += 1;
        }
    }
    let mut files: Vec<BigFile> = paths
        .iter()
        .filter(|(_, a)| a.size >= q.min_bytes)
        .map(|(path, a)| {
            let i = intro.get(a.oid);
            BigFile {
                path: path.to_string(),
                size: a.size,
                disk: a.disk,
                cumulative_disk: a.cumulative,
                versions: a.versions,
                in_head: in_head.contains(path),
                commit: i.map(|i| i.oid.clone()),
                author: i.map(|i| i.author.clone()),
                time: i.map(|i| i.time),
                subject: i.map(|i| i.subject.clone()),
            }
        })
        .collect();
    files.sort_by(|a, b| b.size.cmp(&a.size).then(a.path.cmp(&b.path)));
    report.history_only_bytes = files
        .iter()
        .filter(|f| !f.in_head)
        .map(|f| f.cumulative_disk)
        .sum();
    files.truncate(MAX_BIG_FILES);
    report.files = files;

    (
        report.objects,
        report.unreachable_objects,
        report.unreachable_bytes,
    ) = unreachable(program, repo)?;
    Ok(report)
}

/// The numbers of the Size page for `query` (kept in `.git/nurgit/` like the overview; `fresh` reads again).
pub fn size_report(
    program: &str,
    repo: &Path,
    query: &SizeQuery,
    fresh: bool,
) -> Result<SizeReport, GitError> {
    cached(program, repo, "size", query, fresh, || {
        compute(program, repo, query)
    })
}

#[cfg(test)]
mod tests;
