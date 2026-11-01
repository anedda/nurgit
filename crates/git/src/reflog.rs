//! The reflog of `HEAD`: where it has been, newest first.

use std::path::Path;

use serde::Serialize;

use crate::runner::{run_git, GitError};

/// A reflog longer than this is cut (and `truncated` says so).
pub const MAX_REFLOG_ENTRIES: usize = 1000;

/// One place `HEAD` was at.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReflogEntry {
    /// How far back it is: `HEAD@{index}`.
    pub index: usize,
    pub oid: String,
    /// What moved it, as git wrote it: `commit: …`, `checkout: moving from a to b`, `reset: moving to …`, `rebase (finish): …`.
    pub action: String,
    /// The subject of the commit `HEAD` was at.
    pub subject: String,
    /// When it moved there (seconds since 1970).
    pub time: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reflog {
    pub entries: Vec<ReflogEntry>,
    pub truncated: bool,
}

fn unexpected(detail: impl Into<String>) -> GitError {
    GitError::UnexpectedOutput {
        what: "git reflog".into(),
        detail: detail.into(),
    }
}

/// `HEAD@{1700000000}` (the selector with `--date=unix`) gives the time.
fn time_of(selector: &str) -> Option<i64> {
    selector.split_once("@{")?.1.strip_suffix('}')?.parse().ok()
}

fn reflog_limited(program: &str, repo: &Path, max: usize) -> Result<Reflog, GitError> {
    let out = run_git(
        program,
        Some(repo),
        &[
            "reflog",
            "show",
            "--date=unix",
            "-z",
            &format!("--max-count={}", max + 1),
            "--format=%H%x1f%gd%x1f%gs%x1f%s",
            "HEAD",
            "--",
        ],
    );
    let out = match out {
        Ok(o) => o,
        // A repository without a first commit has no `HEAD` to speak of, so no reflog.
        Err(GitError::Failed { stderr, .. })
            if stderr.contains("ambiguous argument")
                || stderr.contains("unknown revision")
                || stderr.contains("bad revision") =>
        {
            return Ok(Reflog {
                entries: Vec::new(),
                truncated: false,
            })
        }
        Err(e) => return Err(e),
    };
    let mut entries = Vec::new();
    for raw in out.stdout.split(|&b| b == 0).filter(|r| !r.is_empty()) {
        let text = String::from_utf8_lossy(raw);
        let mut f = text.trim_start_matches('\n').splitn(4, '\u{1f}');
        let (Some(oid), Some(selector), Some(action), Some(subject)) =
            (f.next(), f.next(), f.next(), f.next())
        else {
            return Err(unexpected(text.to_string()));
        };
        entries.push(ReflogEntry {
            index: entries.len(),
            oid: oid.to_string(),
            action: action.to_string(),
            subject: subject.to_string(),
            time: time_of(selector).unwrap_or(0),
        });
    }
    let truncated = entries.len() > max;
    entries.truncate(max);
    Ok(Reflog { entries, truncated })
}

/// Where `HEAD` has been, the newest first.
pub fn reflog(program: &str, repo: &Path) -> Result<Reflog, GitError> {
    reflog_limited(program, repo, MAX_REFLOG_ENTRIES)
}

#[cfg(test)]
mod tests;
