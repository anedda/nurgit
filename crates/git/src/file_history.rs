//! The history of one file (renames followed), and going back to a version of it.

use std::ffi::OsString;
use std::path::Path;

use serde::Serialize;

use crate::history::{check_oid, Person};
use crate::pathbytes::{encode, spec, to_os};
use crate::runner::{run_git, GitError};

/// A history longer than this is cut (and `truncated` says so).
pub const MAX_FILE_COMMITS: usize = 1000;

/// A commit that touched the file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileCommit {
    pub oid: String,
    pub author: Person,
    pub subject: String,
    /// What the commit did to the file: `A`dded, `M`odified, `D`eleted, `R`enamed, `C`opied, `T`ype changed.
    pub status: char,
    /// The name of the file at that commit (it changes along a rename).
    pub path: String,
    /// For a rename or a copy: the name it came from.
    pub orig_path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileHistory {
    /// The newest first.
    pub commits: Vec<FileCommit>,
    pub truncated: bool,
}

fn unexpected(detail: impl Into<String>) -> GitError {
    GitError::UnexpectedOutput {
        what: "git log".into(),
        detail: detail.into(),
    }
}

/// One record of `git log --name-status -z --format=%x1e…`: the header up to the first NUL, then the status and the names.
fn record(raw: &[u8]) -> Result<Option<FileCommit>, GitError> {
    let at = raw
        .iter()
        .position(|&b| b == 0)
        .ok_or_else(|| unexpected("a commit without its end"))?;
    let header = String::from_utf8_lossy(&raw[..at]);
    let mut f = header.splitn(5, '\u{1f}');
    let (Some(oid), Some(name), Some(email), Some(time), Some(subject)) =
        (f.next(), f.next(), f.next(), f.next(), f.next())
    else {
        return Err(unexpected(header.to_string()));
    };
    let rest = raw[at + 1..].strip_prefix(b"\n").unwrap_or(&raw[at + 1..]);
    let mut names = rest.split(|&b| b == 0).filter(|n| !n.is_empty());
    // A commit that shows no change to the file (a merge) is left out.
    let Some(status) = names.next() else {
        return Ok(None);
    };
    let letter = status.first().copied().unwrap_or(b'M') as char;
    let first = names.next().map(encode).unwrap_or_default();
    let (path, orig_path) = if letter == 'R' || letter == 'C' {
        (names.next().map(encode).unwrap_or_default(), Some(first))
    } else {
        (first, None)
    };
    Ok(Some(FileCommit {
        oid: oid.to_string(),
        author: Person {
            name: name.to_string(),
            email: email.to_string(),
            time: time.parse().unwrap_or(0),
        },
        subject: subject.to_string(),
        status: letter,
        path,
        orig_path,
    }))
}

fn history_limited(
    program: &str,
    repo: &Path,
    path: &str,
    max: usize,
) -> Result<FileHistory, GitError> {
    let args: Vec<OsString> = vec![
        "--literal-pathspecs".into(),
        "log".into(),
        "--follow".into(),
        "--name-status".into(),
        "-z".into(),
        "-M".into(),
        "--no-ext-diff".into(),
        "--no-color".into(),
        format!("--max-count={}", max + 1).into(),
        "--format=%x1e%H%x1f%an%x1f%ae%x1f%at%x1f%s".into(),
        "--".into(),
        to_os(path),
    ];
    let out = run_git(program, Some(repo), &args)?;
    let mut commits = Vec::new();
    for raw in out.stdout.split(|&b| b == 0x1e).filter(|r| !r.is_empty()) {
        if let Some(c) = record(raw)? {
            commits.push(c);
        }
    }
    let truncated = commits.len() > max;
    commits.truncate(max);
    Ok(FileHistory { commits, truncated })
}

/// The commits that changed `path`, the newest first, following it through renames.
pub fn file_history(program: &str, repo: &Path, path: &str) -> Result<FileHistory, GitError> {
    history_limited(program, repo, path, MAX_FILE_COMMITS)
}

/// Writes the file as it was at the commit `oid` over the file of the working tree (the index is not touched).
/// Changes not committed in that file are lost: the UI asks before.
pub fn restore_file(program: &str, repo: &Path, oid: &str, path: &str) -> Result<(), GitError> {
    check_oid(oid)?;
    // Git would delete the file of the working tree if it is not in the commit: that is not "going back to a version".
    let there: Vec<OsString> = vec![
        "cat-file".into(),
        "-e".into(),
        spec(&format!("{oid}:"), path),
    ];
    if run_git(program, Some(repo), &there).is_err() {
        return Err(GitError::Refused {
            code: "err.restore.notThere",
            detail: path.to_string(),
        });
    }
    let args: Vec<OsString> = vec![
        "--literal-pathspecs".into(),
        "restore".into(),
        format!("--source={oid}").into(),
        "--worktree".into(),
        "--".into(),
        to_os(path),
    ];
    run_git(program, Some(repo), &args).map(|_| ())
}

#[cfg(test)]
mod tests;
