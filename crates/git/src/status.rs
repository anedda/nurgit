//! `git status --porcelain=v2 -z --branch`: the state of the working tree and of the current branch.
//!
//! Format (see `git help status`, "Porcelain Format Version 2"). With `-z` every record ends with NUL and
//! paths are not quoted, so any file name can be read: spaces, Unicode, even a newline.
//!
//! ```text
//! # branch.oid <commit> | (initial)
//! # branch.head <name> | (detached)
//! # branch.upstream <upstream>
//! # branch.ab +<ahead> -<behind>
//! 1 <XY> <sub> <mH> <mI> <mW> <hH> <hI> <path>
//! 2 <XY> <sub> <mH> <mI> <mW> <hH> <hI> <X><score> <path> NUL <origPath>
//! u <XY> <sub> <m1> <m2> <m3> <mW> <h1> <h2> <h3> <path>
//! ? <path>
//! ```
//!
//! Paths are read as UTF-8 with replacement characters for the bytes that are not valid;
//! a file whose name is not UTF-8 is shown, but operations on it will need the raw bytes (to do when they arrive).

use std::path::Path;

use serde::Serialize;

use crate::pathbytes;
use crate::runner::{run_git, run_git_cancellable, CancelToken, GitError};

/// What happened to a file, in the index (staged) or in the working tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Change {
    Modified,
    Added,
    Deleted,
    Renamed,
    Copied,
    TypeChanged,
}

impl Change {
    fn from_letter(c: char) -> Option<Change> {
        match c {
            'M' => Some(Change::Modified),
            'A' => Some(Change::Added),
            'D' => Some(Change::Deleted),
            'R' => Some(Change::Renamed),
            'C' => Some(Change::Copied),
            'T' => Some(Change::TypeChanged),
            _ => None,
        }
    }
}

/// Why a file is in conflict (the two letters of `XY` in an `u` record).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Conflict {
    BothModified,
    BothAdded,
    BothDeleted,
    AddedByUs,
    AddedByThem,
    DeletedByUs,
    DeletedByThem,
}

impl Conflict {
    fn from_xy(x: char, y: char) -> Option<Conflict> {
        match (x, y) {
            ('U', 'U') => Some(Conflict::BothModified),
            ('A', 'A') => Some(Conflict::BothAdded),
            ('D', 'D') => Some(Conflict::BothDeleted),
            ('A', 'U') => Some(Conflict::AddedByUs),
            ('U', 'A') => Some(Conflict::AddedByThem),
            ('D', 'U') => Some(Conflict::DeletedByUs),
            ('U', 'D') => Some(Conflict::DeletedByThem),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusEntry {
    pub path: String,
    /// For a rename or a copy: where the file came from.
    pub orig_path: Option<String>,
    /// Change recorded in the index (staged), if any.
    pub index: Option<Change>,
    /// Change in the working tree (not staged), if any.
    pub worktree: Option<Change>,
    pub conflict: Option<Conflict>,
    pub untracked: bool,
    pub submodule: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BranchInfo {
    /// Commit HEAD points to; `None` in a repository without commits.
    pub oid: Option<String>,
    /// Name of the current branch; `None` when HEAD is detached.
    pub head: Option<String>,
    pub detached: bool,
    pub upstream: Option<String>,
    pub ahead: Option<u32>,
    pub behind: Option<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub branch: BranchInfo,
    pub entries: Vec<StatusEntry>,
}

impl Status {
    /// Files with a change in the index (conflicts are listed apart).
    pub fn staged(&self) -> Vec<&StatusEntry> {
        self.entries
            .iter()
            .filter(|e| e.conflict.is_none() && e.index.is_some())
            .collect()
    }

    /// Files modified in the working tree and not staged (untracked files are listed apart).
    pub fn unstaged(&self) -> Vec<&StatusEntry> {
        self.entries
            .iter()
            .filter(|e| e.conflict.is_none() && e.worktree.is_some())
            .collect()
    }

    pub fn untracked(&self) -> Vec<&StatusEntry> {
        self.entries.iter().filter(|e| e.untracked).collect()
    }

    pub fn conflicted(&self) -> Vec<&StatusEntry> {
        self.entries
            .iter()
            .filter(|e| e.conflict.is_some())
            .collect()
    }

    pub fn is_clean(&self) -> bool {
        self.entries.is_empty()
    }
}

fn bad(record: &str) -> GitError {
    GitError::UnexpectedOutput {
        what: "git status".into(),
        detail: record.to_string(),
    }
}

/// Reads the output of `git status --porcelain=v2 -z --branch`.
pub fn parse_status(output: &[u8]) -> Result<Status, GitError> {
    let mut status = Status::default();
    let mut records = output
        .split(|&b| b == 0)
        .filter(|r| !r.is_empty())
        .map(pathbytes::encode);

    while let Some(rec) = records.next() {
        if let Some(header) = rec.strip_prefix("# ") {
            parse_header(header, &mut status.branch).ok_or_else(|| bad(&rec))?;
            continue;
        }
        let kind = rec.chars().next().ok_or_else(|| bad(&rec))?;
        match kind {
            '1' => {
                let f: Vec<&str> = rec.splitn(9, ' ').collect();
                if f.len() != 9 {
                    return Err(bad(&rec));
                }
                status.entries.push(entry(f[1], f[2], f[8], None, &rec)?);
            }
            '2' => {
                let f: Vec<&str> = rec.splitn(10, ' ').collect();
                if f.len() != 10 {
                    return Err(bad(&rec));
                }
                // With -z the original path is the next record.
                let orig = records.next().ok_or_else(|| bad(&rec))?;
                status
                    .entries
                    .push(entry(f[1], f[2], f[9], Some(orig), &rec)?);
            }
            'u' => {
                let f: Vec<&str> = rec.splitn(11, ' ').collect();
                if f.len() != 11 {
                    return Err(bad(&rec));
                }
                status.entries.push(entry(f[1], f[2], f[10], None, &rec)?);
            }
            '?' => {
                let path = rec.get(2..).ok_or_else(|| bad(&rec))?;
                status.entries.push(StatusEntry {
                    path: path.to_string(),
                    orig_path: None,
                    index: None,
                    worktree: None,
                    conflict: None,
                    untracked: true,
                    submodule: false,
                });
            }
            // Ignored files (`!`) are only printed on request: not shown.
            '!' => {}
            _ => return Err(bad(&rec)),
        }
    }
    Ok(status)
}

fn parse_header(header: &str, branch: &mut BranchInfo) -> Option<()> {
    let (key, value) = header.split_once(' ')?;
    match key {
        "branch.oid" => {
            branch.oid = (value != "(initial)").then(|| value.to_string());
        }
        "branch.head" => {
            if value == "(detached)" {
                branch.detached = true;
            } else {
                branch.head = Some(value.to_string());
            }
        }
        "branch.upstream" => branch.upstream = Some(value.to_string()),
        "branch.ab" => {
            let (a, b) = value.split_once(' ')?;
            branch.ahead = Some(a.strip_prefix('+')?.parse().ok()?);
            branch.behind = Some(b.strip_prefix('-')?.parse().ok()?);
        }
        // Headers added by newer versions of git are ignored.
        _ => {}
    }
    Some(())
}

fn entry(
    xy: &str,
    sub: &str,
    path: &str,
    orig_path: Option<String>,
    record: &str,
) -> Result<StatusEntry, GitError> {
    let mut chars = xy.chars();
    let (x, y) = match (chars.next(), chars.next(), chars.next()) {
        (Some(x), Some(y), None) => (x, y),
        _ => return Err(bad(record)),
    };
    let conflict = Conflict::from_xy(x, y);
    Ok(StatusEntry {
        path: path.to_string(),
        orig_path,
        index: if conflict.is_some() {
            None
        } else {
            Change::from_letter(x)
        },
        worktree: if conflict.is_some() {
            None
        } else {
            Change::from_letter(y)
        },
        conflict,
        untracked: false,
        submodule: sub.starts_with('S'),
    })
}

/// Runs `git status` in the repository and reads the result.
pub fn status(
    program: &str,
    repo: &Path,
    cancel: Option<&CancelToken>,
) -> Result<Status, GitError> {
    let args = [
        "status",
        "--porcelain=v2",
        "-z",
        "--branch",
        "--untracked-files=all",
    ];
    let out = match cancel {
        Some(token) => run_git_cancellable(program, Some(repo), &args, token)?,
        None => run_git(program, Some(repo), &args)?,
    };
    parse_status(&out.stdout)
}

#[cfg(test)]
mod tests;
