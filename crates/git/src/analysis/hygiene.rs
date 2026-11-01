//! The Hygiene page: what makes a repository awkward to share and to keep — files git tracks though `.gitignore`
//! says to ignore them, names that break on other systems, line endings in a mess, files that are executable for
//! no reason — and the branches that should have been cleaned up.
//!
//! The files are read as they are in the index (what the next commit has), by a few `ls-files`; the branches by
//! `for-each-ref` (`%(ahead-behind:HEAD)` and `%(upstream:track)` answer for every branch in one go). Nothing is
//! kept in the cache: it is quick, and the index changes with every staging.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::now;
use super::process::BranchState;
use crate::pathbytes::encode;
use crate::runner::{run_git, text, GitError};
use crate::stage::has_head;

/// Names listed in each group; the report says how many there were in all.
const MAX_LISTED: usize = 100;
/// Paths longer than this do not fit in the 260 characters of old Windows, with room for the folder of the clone.
const MAX_PORTABLE_PATH: usize = 200;
const STALE_DAYS: i64 = 90;
const FAR_BEHIND: u32 = 30;
const MAX_BRANCHES: usize = 60;

/// What is wrong with a name for another system.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NameProblem {
    /// A name Windows keeps for devices: `con`, `aux`, `nul`, `com1`…, with or without an extension.
    Reserved,
    /// A part of the path ends with a dot or a space: Windows drops it.
    TrailingDotOrSpace,
    /// A character Windows does not allow: `< > : " | ? *`, a backslash, or a control character.
    BadCharacter,
    /// The path is very long.
    TooLong,
    /// The name is not valid UTF-8.
    NotUtf8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BadName {
    pub path: String,
    pub problems: Vec<NameProblem>,
}

/// A group of files or folders whose names differ only by upper and lower case.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaseGroup {
    pub paths: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EolCounts {
    pub lf: u32,
    pub crlf: u32,
    pub mixed: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanBranch {
    /// `origin/feature`.
    pub name: String,
    pub remote: String,
    pub time: i64,
    pub author: String,
    pub ahead: u32,
    pub behind: u32,
    pub state: BranchState,
}

/// A local branch whose upstream was deleted on the server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoneBranch {
    pub name: String,
    pub upstream: String,
    /// All of it is in the current branch: it can be deleted without losing anything.
    pub merged: bool,
    pub ahead: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HygieneReport {
    pub files: u32,
    /// Tracked files that `.gitignore` would ignore, and how many in all.
    pub tracked_ignored: Vec<String>,
    pub tracked_ignored_total: u32,
    pub case_groups: Vec<CaseGroup>,
    pub bad_names: Vec<BadName>,
    pub bad_names_total: u32,
    pub eol: EolCounts,
    /// Files with both kinds of line ending in them.
    pub mixed_eol: Vec<String>,
    /// Files with the executable bit that are documents, data or images.
    pub odd_exec: Vec<String>,
    pub odd_exec_total: u32,
    pub remote_branches: Vec<CleanBranch>,
    pub remote_branch_count: u32,
    pub remote_flagged: u32,
    pub gone_branches: Vec<GoneBranch>,
}

/// What is wrong with a path for Windows and macOS (an empty list when nothing is).
pub fn name_problems(path: &[u8]) -> Vec<NameProblem> {
    let mut out = BTreeSet::new();
    let Ok(s) = std::str::from_utf8(path) else {
        return vec![NameProblem::NotUtf8];
    };
    if s.chars().count() > MAX_PORTABLE_PATH {
        out.insert(NameProblem::TooLong);
    }
    for part in s.split('/') {
        if part.ends_with('.') || part.ends_with(' ') {
            out.insert(NameProblem::TrailingDotOrSpace);
        }
        if part
            .chars()
            .any(|c| matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*' | '\\') || c.is_control())
        {
            out.insert(NameProblem::BadCharacter);
        }
        let stem = part
            .split('.')
            .next()
            .unwrap_or(part)
            .trim_end()
            .to_ascii_lowercase();
        let reserved = matches!(stem.as_str(), "con" | "prn" | "aux" | "nul")
            || ["com", "lpt"].iter().any(|p| {
                stem.strip_prefix(p)
                    .is_some_and(|n| n.len() == 1 && n.chars().all(|c| ('1'..='9').contains(&c)))
            });
        if reserved {
            out.insert(NameProblem::Reserved);
        }
    }
    out.into_iter().collect()
}

/// An extension of a file that is read or looked at, never run: an executable bit on it is a mistake.
fn is_document(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    let Some((stem, ext)) = name.rsplit_once('.') else {
        return false;
    };
    !stem.is_empty()
        && matches!(
            ext.to_ascii_lowercase().as_str(),
            "md" | "txt"
                | "json"
                | "yml"
                | "yaml"
                | "toml"
                | "xml"
                | "csv"
                | "png"
                | "jpg"
                | "jpeg"
                | "gif"
                | "svg"
                | "ico"
                | "css"
                | "html"
                | "pdf"
                | "lock"
                | "ini"
                | "rst"
        )
}

/// The names of the index, as `pathbytes` strings, with the raw bytes of each kept for the checks.
fn index_files(program: &str, repo: &Path) -> Result<Vec<(Vec<u8>, String)>, GitError> {
    let out = run_git(program, Some(repo), &["ls-files", "-z"])?;
    Ok(out
        .stdout
        .split(|&b| b == 0)
        .filter(|n| !n.is_empty())
        .map(|n| (n.to_vec(), encode(n)))
        .collect())
}

fn case_groups(files: &[(Vec<u8>, String)]) -> Vec<CaseGroup> {
    // Files by their name in lower case, and the folders of every path likewise.
    let mut by_lower: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut folders: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (_, p) in files {
        by_lower
            .entry(p.to_lowercase())
            .or_default()
            .insert(p.clone());
        let mut at = 0;
        while let Some(i) = p[at..].find('/') {
            let dir = &p[..at + i + 1];
            folders
                .entry(dir.to_lowercase())
                .or_default()
                .insert(dir.to_string());
            at += i + 1;
        }
    }
    by_lower
        .into_values()
        .chain(folders.into_values())
        .filter(|set| set.len() > 1)
        .map(|set| CaseGroup {
            paths: set.into_iter().collect(),
        })
        .collect()
}

fn eol_report(program: &str, repo: &Path) -> Result<(EolCounts, Vec<String>), GitError> {
    let out = run_git(program, Some(repo), &["ls-files", "--eol", "-z"])?;
    let mut counts = EolCounts {
        lf: 0,
        crlf: 0,
        mixed: 0,
    };
    let mut mixed = Vec::new();
    for entry in out.stdout.split(|&b| b == 0).filter(|e| !e.is_empty()) {
        let Some(tab) = entry.iter().position(|&b| b == b'\t') else {
            continue;
        };
        let info = String::from_utf8_lossy(&entry[..tab]).into_owned();
        match info.split_whitespace().next() {
            Some("i/lf") => counts.lf += 1,
            Some("i/crlf") => counts.crlf += 1,
            Some("i/mixed") => {
                counts.mixed += 1;
                mixed.push(encode(&entry[tab + 1..]));
            }
            _ => {}
        }
    }
    mixed.sort();
    mixed.truncate(MAX_LISTED);
    Ok((counts, mixed))
}

fn branch_state(ahead: u32, behind: u32, time: i64) -> BranchState {
    if ahead == 0 {
        BranchState::Merged
    } else if time < now() - STALE_DAYS * 86_400 {
        BranchState::Stale
    } else if behind >= FAR_BEHIND {
        BranchState::Behind
    } else {
        BranchState::Active
    }
}

fn ahead_behind(field: &str) -> (u32, u32) {
    let mut n = field
        .split_whitespace()
        .map(|n| n.parse::<u32>().unwrap_or(0));
    (n.next().unwrap_or(0), n.next().unwrap_or(0))
}

fn remote_branches(program: &str, repo: &Path) -> Result<(Vec<CleanBranch>, u32, u32), GitError> {
    let out = run_git(
        program,
        Some(repo),
        &[
            "for-each-ref",
            "--format=%(refname:short)%1f%(committerdate:unix)%1f%(authorname)%1f%(ahead-behind:HEAD)",
            "refs/remotes",
        ],
    )?;
    let mut list = Vec::new();
    for line in text(&out.stdout).lines() {
        let f: Vec<&str> = line.split('\u{1f}').collect();
        // `origin/HEAD` is a pointer, shown by its short name `origin` or `origin/HEAD`.
        let Some((remote, short)) = f.first().and_then(|n| n.split_once('/')) else {
            continue;
        };
        if f.len() < 4 || short == "HEAD" {
            continue;
        }
        let time: i64 = f[1].parse().unwrap_or(0);
        let (ahead, behind) = ahead_behind(f[3]);
        list.push(CleanBranch {
            name: f[0].to_string(),
            remote: remote.to_string(),
            time,
            author: f[2].to_string(),
            ahead,
            behind,
            state: branch_state(ahead, behind, time),
        });
    }
    let total = list.len() as u32;
    let flagged = list
        .iter()
        .filter(|b| b.state != BranchState::Active)
        .count() as u32;
    let rank = |s: BranchState| match s {
        BranchState::Stale => 0,
        BranchState::Merged => 1,
        BranchState::Behind => 2,
        BranchState::Active => 3,
    };
    list.sort_by(|a, b| {
        rank(a.state)
            .cmp(&rank(b.state))
            .then(a.time.cmp(&b.time))
            .then(a.name.cmp(&b.name))
    });
    list.truncate(MAX_BRANCHES);
    Ok((list, total, flagged))
}

fn gone_branches(program: &str, repo: &Path) -> Result<Vec<GoneBranch>, GitError> {
    let out = run_git(
        program,
        Some(repo),
        &[
            "for-each-ref",
            "--format=%(refname:short)%1f%(upstream:short)%1f%(upstream:track)%1f%(ahead-behind:HEAD)%1f%(HEAD)",
            "refs/heads",
        ],
    )?;
    let mut list = Vec::new();
    for line in text(&out.stdout).lines() {
        let f: Vec<&str> = line.split('\u{1f}').collect();
        if f.len() < 5 || f[4] == "*" || !f[2].contains("gone") {
            continue;
        }
        let (ahead, _) = ahead_behind(f[3]);
        list.push(GoneBranch {
            name: f[0].to_string(),
            upstream: f[1].to_string(),
            merged: ahead == 0,
            ahead,
        });
    }
    list.sort_by(|a, b| b.merged.cmp(&a.merged).then(a.name.cmp(&b.name)));
    Ok(list)
}

/// The hygiene of the repository: files as in the index, branches as they are now.
pub fn hygiene_report(program: &str, repo: &Path) -> Result<HygieneReport, GitError> {
    let mut r = HygieneReport {
        files: 0,
        tracked_ignored: Vec::new(),
        tracked_ignored_total: 0,
        case_groups: Vec::new(),
        bad_names: Vec::new(),
        bad_names_total: 0,
        eol: EolCounts {
            lf: 0,
            crlf: 0,
            mixed: 0,
        },
        mixed_eol: Vec::new(),
        odd_exec: Vec::new(),
        odd_exec_total: 0,
        remote_branches: Vec::new(),
        remote_branch_count: 0,
        remote_flagged: 0,
        gone_branches: Vec::new(),
    };
    let files = index_files(program, repo)?;
    r.files = files.len() as u32;

    let ignored = run_git(
        program,
        Some(repo),
        &[
            "ls-files",
            "-z",
            "--cached",
            "--ignored",
            "--exclude-standard",
        ],
    )?;
    let mut ignored: Vec<String> = ignored
        .stdout
        .split(|&b| b == 0)
        .filter(|n| !n.is_empty())
        .map(encode)
        .collect();
    ignored.sort();
    r.tracked_ignored_total = ignored.len() as u32;
    ignored.truncate(MAX_LISTED);
    r.tracked_ignored = ignored;

    r.case_groups = case_groups(&files);
    r.case_groups.truncate(MAX_LISTED);

    let mut bad: Vec<BadName> = files
        .iter()
        .filter_map(|(raw, p)| {
            let problems = name_problems(raw);
            (!problems.is_empty()).then(|| BadName {
                path: p.clone(),
                problems,
            })
        })
        .collect();
    bad.sort_by(|a, b| a.path.cmp(&b.path));
    r.bad_names_total = bad.len() as u32;
    bad.truncate(MAX_LISTED);
    r.bad_names = bad;

    (r.eol, r.mixed_eol) = eol_report(program, repo)?;

    let staged = run_git(program, Some(repo), &["ls-files", "-s", "-z"])?;
    let mut odd: Vec<String> = staged
        .stdout
        .split(|&b| b == 0)
        .filter(|e| e.starts_with(b"100755 "))
        .filter_map(|e| {
            e.iter()
                .position(|&b| b == b'\t')
                .map(|t| encode(&e[t + 1..]))
        })
        .filter(|p| is_document(p))
        .collect();
    odd.sort();
    r.odd_exec_total = odd.len() as u32;
    odd.truncate(MAX_LISTED);
    r.odd_exec = odd;

    if has_head(program, repo)? {
        (r.remote_branches, r.remote_branch_count, r.remote_flagged) =
            remote_branches(program, repo)?;
        r.gone_branches = gone_branches(program, repo)?;
    }
    Ok(r)
}

#[cfg(test)]
mod tests;
