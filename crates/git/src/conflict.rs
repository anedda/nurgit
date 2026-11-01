//! Resolving conflicts: the blocks of a conflicted text file, and the choice for each; or a whole-file choice.
//!
//! git leaves the conflicts in the file as markers (`<<<<<<<`, `=======`, `>>>>>>>`, and `|||||||` with the
//! common ancestor when `merge.conflictStyle` is `diff3` or `zdiff3`). They are read from there, so what the user
//! sees is exactly what git produced. A file that is not text, or is not UTF-8, is resolved whole.
//!
//! "Ours" is the side that was checked out when the operation started; "theirs" is what comes in.
//! **In a rebase they are the other way round from what one expects**: "ours" is the branch being rebased onto,
//! "theirs" is the commit being replayed. The UI says which is which from the labels git writes in the markers.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::pathbytes::to_os;
use crate::runner::refused;
use crate::runner::{run_git, GitError};
use crate::status::{status, Conflict};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Segment {
    /// Lines both sides agree on.
    Text { lines: Vec<String> },
    #[serde(rename_all = "camelCase")]
    Conflict {
        ours: Vec<String>,
        /// The common ancestor, only when git wrote it (diff3 style).
        base: Option<Vec<String>>,
        theirs: Vec<String>,
        ours_label: String,
        theirs_label: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConflictFile {
    pub path: String,
    pub segments: Vec<Segment>,
    /// How many of the segments are conflicts.
    pub conflicts: usize,
    /// The file uses CRLF line endings (written back the same way).
    pub crlf: bool,
}

/// What to put in place of one conflict.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "text", rename_all = "camelCase")]
pub enum Choice {
    Ours,
    Theirs,
    /// Ours, then theirs.
    Both,
    /// Whatever the user wrote.
    Custom(String),
}

/// A choice for the whole file, for the conflicts that are not about the contents (one side deleted the file)
/// and for files that are not text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Resolution {
    Ours,
    Theirs,
    Delete,
}

struct Parsed {
    segments: Vec<Segment>,
    final_newline: bool,
    crlf: bool,
}

fn parse(bytes: &[u8]) -> Result<Parsed, GitError> {
    if bytes.contains(&0) {
        return Err(refused("err.conflict.notText", ""));
    }
    let Ok(text) = std::str::from_utf8(bytes) else {
        return Err(refused("err.conflict.notText", ""));
    };
    let crlf = text.contains("\r\n");
    let final_newline = text.ends_with('\n');
    let mut lines: Vec<&str> = text.split('\n').collect();
    if final_newline {
        lines.pop();
    }
    let lines: Vec<String> = lines
        .into_iter()
        .map(|l| l.strip_suffix('\r').unwrap_or(l).to_string())
        .collect();

    enum State {
        Text,
        Ours,
        Base,
        Theirs,
    }
    let malformed = || refused("err.conflict.malformed", "");
    let mut segments = Vec::new();
    let mut plain: Vec<String> = Vec::new();
    let mut state = State::Text;
    let (mut ours, mut base, mut theirs): (Vec<String>, Option<Vec<String>>, Vec<String>) =
        (Vec::new(), None, Vec::new());
    let mut ours_label = String::new();
    let label = |l: &str, mark: &str| l[mark.len()..].trim().to_string();
    for line in lines {
        let starts = |m: &str| line == m || line.starts_with(&format!("{m} "));
        match state {
            State::Text if starts("<<<<<<<") => {
                if !plain.is_empty() {
                    segments.push(Segment::Text {
                        lines: std::mem::take(&mut plain),
                    });
                }
                ours_label = label(&line, "<<<<<<<");
                (ours, base, theirs) = (Vec::new(), None, Vec::new());
                state = State::Ours;
            }
            State::Text => plain.push(line),
            State::Ours if starts("|||||||") => {
                base = Some(Vec::new());
                state = State::Base;
            }
            State::Ours | State::Base if line == "=======" => state = State::Theirs,
            State::Ours => ours.push(line),
            State::Base => base.get_or_insert_with(Vec::new).push(line),
            State::Theirs if starts(">>>>>>>") => {
                let theirs_label = label(&line, ">>>>>>>");
                segments.push(Segment::Conflict {
                    ours: std::mem::take(&mut ours),
                    base: base.take(),
                    theirs: std::mem::take(&mut theirs),
                    ours_label: std::mem::take(&mut ours_label),
                    theirs_label,
                });
                state = State::Text;
            }
            State::Theirs => theirs.push(line),
        }
    }
    if !matches!(state, State::Text) {
        return Err(malformed());
    }
    if !plain.is_empty() {
        segments.push(Segment::Text { lines: plain });
    }
    Ok(Parsed {
        segments,
        final_newline,
        crlf,
    })
}

fn read_file(repo: &Path, path: &str) -> Result<Vec<u8>, GitError> {
    std::fs::read(repo.join(to_os(path))).map_err(|e| GitError::Failed {
        code: None,
        stderr: format!("{path}: {e}"),
    })
}

fn conflict_kind(program: &str, repo: &Path, path: &str) -> Result<Conflict, GitError> {
    status(program, repo, None)?
        .entries
        .into_iter()
        .find(|e| e.path == path)
        .and_then(|e| e.conflict)
        .ok_or_else(|| refused("err.conflict.notConflicted", path))
}

/// The conflicts of a file, read from the markers in the working tree.
pub fn read_conflict(program: &str, repo: &Path, path: &str) -> Result<ConflictFile, GitError> {
    conflict_kind(program, repo, path)?;
    let parsed = parse(&read_file(repo, path)?)?;
    let conflicts = parsed
        .segments
        .iter()
        .filter(|s| matches!(s, Segment::Conflict { .. }))
        .count();
    Ok(ConflictFile {
        path: path.to_string(),
        segments: parsed.segments,
        conflicts,
        crlf: parsed.crlf,
    })
}

fn custom_lines(text: &str) -> Vec<String> {
    let mut lines: Vec<String> = text
        .split('\n')
        .map(|l| l.strip_suffix('\r').unwrap_or(l).to_string())
        .collect();
    if lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    lines
}

/// Replaces every conflict with the choice made for it (in order), writes the file and stages it.
/// The file is read again here: if it has a different number of conflicts than the choices, it changed
/// since the user looked at it, and nothing is written.
pub fn resolve_conflict(
    program: &str,
    repo: &Path,
    path: &str,
    choices: &[Choice],
) -> Result<(), GitError> {
    conflict_kind(program, repo, path)?;
    let parsed = parse(&read_file(repo, path)?)?;
    let count = parsed
        .segments
        .iter()
        .filter(|s| matches!(s, Segment::Conflict { .. }))
        .count();
    if count != choices.len() {
        return Err(refused("err.conflict.changed", path));
    }
    let mut out: Vec<String> = Vec::new();
    let mut next = choices.iter();
    for seg in &parsed.segments {
        match seg {
            Segment::Text { lines } => out.extend(lines.iter().cloned()),
            Segment::Conflict { ours, theirs, .. } => match next.next() {
                Some(Choice::Ours) => out.extend(ours.iter().cloned()),
                Some(Choice::Theirs) => out.extend(theirs.iter().cloned()),
                Some(Choice::Both) => {
                    out.extend(ours.iter().cloned());
                    out.extend(theirs.iter().cloned());
                }
                Some(Choice::Custom(text)) => out.extend(custom_lines(text)),
                None => unreachable!("counted above"),
            },
        }
    }
    let eol = if parsed.crlf { "\r\n" } else { "\n" };
    let mut text = out.join(eol);
    if parsed.final_newline && !out.is_empty() {
        text.push_str(eol);
    }
    std::fs::write(repo.join(to_os(path)), text).map_err(|e| GitError::Failed {
        code: None,
        stderr: format!("{path}: {e}"),
    })?;
    run_git(
        program,
        Some(repo),
        &[
            std::ffi::OsString::from("--literal-pathspecs"),
            "add".into(),
            "--".into(),
            to_os(path),
        ],
    )
    .map(|_| ())
}

/// Resolves a file as a whole: our version, their version, or no file at all. Where the chosen side has
/// no file (it deleted it), the result is that the file is removed.
pub fn resolve_whole(
    program: &str,
    repo: &Path,
    path: &str,
    resolution: Resolution,
) -> Result<(), GitError> {
    let kind = conflict_kind(program, repo, path)?;
    // The side that has no file: `git checkout --ours` would fail on it.
    let ours_missing = matches!(
        kind,
        Conflict::DeletedByUs | Conflict::BothDeleted | Conflict::AddedByThem
    );
    let theirs_missing = matches!(
        kind,
        Conflict::DeletedByThem | Conflict::BothDeleted | Conflict::AddedByUs
    );
    let remove = match resolution {
        Resolution::Delete => true,
        Resolution::Ours => ours_missing,
        Resolution::Theirs => theirs_missing,
    };
    let lit = std::ffi::OsString::from("--literal-pathspecs");
    if remove {
        return run_git(
            program,
            Some(repo),
            &[
                lit,
                "rm".into(),
                "-q".into(),
                "-f".into(),
                "--".into(),
                to_os(path),
            ],
        )
        .map(|_| ());
    }
    let side = if resolution == Resolution::Ours {
        "--ours"
    } else {
        "--theirs"
    };
    run_git(
        program,
        Some(repo),
        &[
            lit.clone(),
            "checkout".into(),
            side.into(),
            "--".into(),
            to_os(path),
        ],
    )?;
    run_git(
        program,
        Some(repo),
        &[lit, "add".into(), "--".into(), to_os(path)],
    )
    .map(|_| ())
}

#[cfg(test)]
mod tests;
