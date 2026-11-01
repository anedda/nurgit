//! Blame: for each line of a file as it was at a commit, the commit that last changed it.
//!
//! It reads `git blame --porcelain`: a header for every line (`<oid> <line in the old file> <line here> [<lines in the group>]`),
//! the facts about a commit only the first time it appears, then the text of the line after a tab.

use std::collections::HashMap;
use std::ffi::OsString;
use std::path::Path;

use serde::Serialize;

use crate::history::check_oid;
use crate::pathbytes::to_os;
use crate::runner::{run_git, GitError};

/// A file with more lines than this is cut: the rest is not blamed (and `truncated` says so).
pub const MAX_BLAME_LINES: usize = 50_000;

/// The commit that last changed some lines.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BlameCommit {
    pub oid: String,
    pub author: String,
    pub email: String,
    /// Seconds since 1970, as the author wrote them.
    pub time: i64,
    pub summary: String,
    /// The first commit of a history: the lines are as old as the history itself.
    pub boundary: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BlameLine {
    /// The number of the line in the file at the commit asked for (from 1).
    pub number: u32,
    /// Which of `Blame::commits` it comes from.
    pub commit: usize,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Blame {
    /// The distinct commits, in the order they first appear in the file.
    pub commits: Vec<BlameCommit>,
    pub lines: Vec<BlameLine>,
    /// The file has more lines than were blamed.
    pub truncated: bool,
}

fn unexpected(detail: impl Into<String>) -> GitError {
    GitError::UnexpectedOutput {
        what: "git blame".into(),
        detail: detail.into(),
    }
}

/// `<oid> <old line> <new line> [<count>]`: the first word is a full object id (40 or 64 hexadecimal digits).
fn header(line: &[u8]) -> Option<(String, u32)> {
    let text = std::str::from_utf8(line).ok()?;
    let mut words = text.split(' ');
    let oid = words.next()?;
    if !(oid.len() == 40 || oid.len() == 64) || !oid.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let _old: u32 = words.next()?.parse().ok()?;
    let new: u32 = words.next()?.parse().ok()?;
    Some((oid.to_string(), new))
}

/// Reads the porcelain output of `git blame`; at most `max_lines` lines are kept.
pub(crate) fn parse_porcelain(out: &[u8], max_lines: usize) -> Result<Blame, GitError> {
    let mut commits: Vec<BlameCommit> = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();
    let mut lines: Vec<BlameLine> = Vec::new();
    let mut truncated = false;
    // The commit and the line number the header just read is about.
    let mut current: Option<(usize, u32)> = None;

    for raw in out.split(|&b| b == b'\n') {
        if let Some(content) = raw.strip_prefix(b"\t") {
            let Some((commit, number)) = current.take() else {
                return Err(unexpected("a line of text before its header"));
            };
            if content.contains(&0) {
                return Err(GitError::Refused {
                    code: "err.blame.binary",
                    detail: String::new(),
                });
            }
            if lines.len() >= max_lines {
                truncated = true;
                break;
            }
            let content = content.strip_suffix(b"\r").unwrap_or(content);
            lines.push(BlameLine {
                number,
                commit,
                text: String::from_utf8_lossy(content).into_owned(),
            });
        } else if let Some((oid, number)) = header(raw) {
            let at = *index.entry(oid.clone()).or_insert_with(|| {
                commits.push(BlameCommit {
                    oid,
                    author: String::new(),
                    email: String::new(),
                    time: 0,
                    summary: String::new(),
                    boundary: false,
                });
                commits.len() - 1
            });
            current = Some((at, number));
        } else if let Some((at, _)) = current {
            // The facts about the commit of the header just read (they come with its first line only).
            let commit = &mut commits[at];
            let text = String::from_utf8_lossy(raw);
            if let Some(v) = text.strip_prefix("author ") {
                commit.author = v.to_string();
            } else if let Some(v) = text.strip_prefix("author-mail ") {
                commit.email = v.trim_matches(|c| c == '<' || c == '>').to_string();
            } else if let Some(v) = text.strip_prefix("author-time ") {
                commit.time = v.trim().parse().unwrap_or(0);
            } else if let Some(v) = text.strip_prefix("summary ") {
                commit.summary = v.to_string();
            } else if text == "boundary" {
                commit.boundary = true;
            }
        }
    }
    Ok(Blame {
        commits,
        lines,
        truncated,
    })
}

fn blame_limited(
    program: &str,
    repo: &Path,
    oid: &str,
    path: &str,
    max_lines: usize,
) -> Result<Blame, GitError> {
    check_oid(oid)?;
    let args: Vec<OsString> = vec![
        "--literal-pathspecs".into(),
        "blame".into(),
        "--porcelain".into(),
        oid.into(),
        "--".into(),
        to_os(path),
    ];
    let out = run_git(program, Some(repo), &args).map_err(|e| match e {
        GitError::Failed { stderr, .. } if stderr.contains("no such path") => GitError::Refused {
            code: "err.blame.noFile",
            detail: path.to_string(),
        },
        other => other,
    })?;
    parse_porcelain(&out.stdout, max_lines)
}

/// Who last changed each line of `path` as it is at the commit `oid` (renames of the file are followed).
pub fn blame(program: &str, repo: &Path, oid: &str, path: &str) -> Result<Blame, GitError> {
    blame_limited(program, repo, oid, path, MAX_BLAME_LINES)
}

#[cfg(test)]
mod tests;
