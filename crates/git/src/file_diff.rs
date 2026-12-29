//! The difference of one file, as the UI shows it: rows side by side with the changed words marked.
//!
//! The two sides depend on which list the file is in:
//!
//! | list      | left            | right          |
//! |-----------|-----------------|----------------|
//! | staged    | `HEAD`          | the index      |
//! | unstaged  | the index       | working tree   |
//! | untracked | nothing         | working tree   |
//! | conflict  | "ours" (stage 2)| working tree   |
//!
//! The comparison is done by the engine copied from NurDiff (`nurgit-diff`), not by `git diff`: the same
//! rows, marks and hunks as in NurDiff, and later the same code for staging by lines.

use std::ffi::OsString;
use std::fs;
use std::path::Path;

use crate::pathbytes::{spec, to_os};

use nurgit_diff::{
    compute_hunks, decode, diff_lines, inline_marks, split_lines, DiffOptions, DiffStats, Encoding,
    Eol, Hunk, Row, RowKind, Whitespace,
};
use serde::{Deserialize, Serialize};

use crate::content::read_blob;
use crate::runner::GitError;
use crate::status::{status, StatusEntry};
use crate::submodule::{status_change, SubmoduleCommit};

/// Above this size (of either side) the file is not compared: the whole answer travels to the UI at once.
/// To be replaced by reading in blocks (M3).
pub const MAX_DIFF_BYTES: u64 = 2 * 1024 * 1024;

/// What is known about one side of the comparison.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SideInfo {
    /// False if the file does not exist on that side (added, deleted, not yet in the index).
    pub exists: bool,
    pub encoding: Option<Encoding>,
    /// Line ending of the file. Two sides that differ only here have equal rows: the UI must say so.
    pub eol: Option<Eol>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum FileDiff {
    #[serde(rename_all = "camelCase")]
    Text {
        rows: Vec<Row>,
        stats: DiffStats,
        hunks: Vec<Hunk>,
        left: SideInfo,
        right: SideInfo,
        /// Identifies the two sides as they were compared: staging by rows sends it back, and is refused
        /// if the file changed in the meantime (the row numbers would point at other lines).
        token: String,
    },
    /// One of the sides is not text (NUL bytes, invalid UTF-16).
    Binary,
    /// One of the sides is larger than `MAX_DIFF_BYTES`.
    #[serde(rename_all = "camelCase")]
    TooLarge { bytes: u64 },
    /// A submodule (a folder that is a repository of its own): the commit it goes from and to (`None`: it is not there).
    #[serde(rename_all = "camelCase")]
    Submodule {
        from: Option<String>,
        to: Option<String>,
        /// The commits between the two, the newest first.
        commits: Vec<SubmoduleCommit>,
        /// There are more than those listed.
        more: bool,
        /// The commits could be read: false when the submodule is not downloaded, or does not have them.
        listed: bool,
        /// There are changes in it that are not committed.
        dirty: bool,
    },
}

/// Which list of the status the file is shown from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Area {
    Staged,
    Unstaged,
}

/// One side, before comparing.
pub(crate) enum Side {
    Missing,
    TooLarge(u64),
    Bytes(Vec<u8>),
}

pub(crate) fn blob(program: &str, repo: &Path, spec: OsString) -> Result<Side, GitError> {
    Ok(match read_blob(program, repo, spec, MAX_DIFF_BYTES)? {
        (Some(bytes), _) => Side::Bytes(bytes),
        (None, size) if size > 0 => Side::TooLarge(size),
        (None, _) => Side::Missing,
    })
}

fn worktree(repo: &Path, rel: &str) -> Result<Side, GitError> {
    let path = repo.join(to_os(rel));
    let meta = match fs::metadata(&path) {
        Ok(m) => m,
        Err(_) => return Ok(Side::Missing),
    };
    if meta.len() > MAX_DIFF_BYTES {
        return Ok(Side::TooLarge(meta.len()));
    }
    fs::read(&path)
        .map(Side::Bytes)
        .map_err(|e| GitError::Failed {
            code: None,
            stderr: format!("{rel}: {e}"),
        })
}

/// The difference of `entry` as shown from `area` (ignored for untracked files and conflicts).
pub fn file_diff(
    program: &str,
    repo: &Path,
    entry: &StatusEntry,
    area: Area,
) -> Result<FileDiff, GitError> {
    file_diff_with(program, repo, entry, area, Whitespace::None)
}

/// Like [`file_diff`], with some whitespace differences not counting. Rows made this way cannot be used to
/// stage by lines: their `token` is not the one of the plain comparison, so staging them is refused.
pub fn file_diff_with(
    program: &str,
    repo: &Path,
    entry: &StatusEntry,
    area: Area,
    whitespace: Whitespace,
) -> Result<FileDiff, GitError> {
    if entry.submodule {
        return status_change(program, repo, &entry.path, area == Area::Staged);
    }
    let (left, right) = load_sides(program, repo, entry, area)?;
    compare_with(left, right, whitespace)
}

/// The two sides of the comparison of `entry` as shown from `area` (see the table at the top).
pub(crate) fn load_sides(
    program: &str,
    repo: &Path,
    entry: &StatusEntry,
    area: Area,
) -> Result<(Side, Side), GitError> {
    let (left, right) = if entry.untracked {
        (Side::Missing, worktree(repo, &entry.path)?)
    } else if entry.conflict.is_some() {
        (
            blob(program, repo, spec(":2:", &entry.path))?,
            worktree(repo, &entry.path)?,
        )
    } else if area == Area::Staged {
        // For a rename the left side is the file under its old name.
        let old = entry.orig_path.as_deref().unwrap_or(&entry.path);
        (
            blob(program, repo, spec("HEAD:", old))?,
            blob(program, repo, spec(":", &entry.path))?,
        )
    } else {
        (
            blob(program, repo, spec(":", &entry.path))?,
            worktree(repo, &entry.path)?,
        )
    };
    Ok((left, right))
}

/// Like [`file_diff`], for a path: the status is read again, so the answer is about the file as it is now.
/// If the file has no change any more the result is `GitError::NoChange`, and the UI refreshes its list.
pub fn file_diff_for_path(
    program: &str,
    repo: &Path,
    path: &str,
    area: Area,
) -> Result<FileDiff, GitError> {
    file_diff_for_path_with(program, repo, path, area, Whitespace::None)
}

/// [`file_diff_for_path`] with some whitespace differences not counting (see [`file_diff_with`]).
pub fn file_diff_for_path_with(
    program: &str,
    repo: &Path,
    path: &str,
    area: Area,
    whitespace: Whitespace,
) -> Result<FileDiff, GitError> {
    let current = status(program, repo, None)?;
    let entry = current
        .entries
        .iter()
        .find(|e| e.path == path)
        .ok_or_else(|| GitError::NoChange {
            path: path.to_string(),
        })?;
    file_diff_with(program, repo, entry, area, whitespace)
}

/// A fingerprint of the bytes of both sides.
pub(crate) fn token(left: &Side, right: &Side) -> String {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for side in [left, right] {
        match side {
            Side::Missing => 0u8.hash(&mut h),
            Side::TooLarge(n) => (1u8, n).hash(&mut h),
            Side::Bytes(b) => (2u8, b).hash(&mut h),
        }
    }
    format!("{:016x}", h.finish())
}

/// Decodes a side as text; `None` if it is missing. Binary or too large is a refusal (`what` says what for).
pub(crate) fn text_of(side: &Side, path: &str) -> Result<Option<nurgit_diff::TextFile>, GitError> {
    match side {
        Side::Missing => Ok(None),
        Side::TooLarge(_) => Err(GitError::Refused {
            code: "err.stage.notText",
            detail: path.to_string(),
        }),
        Side::Bytes(b) => decode(b).map(Some).ok_or_else(|| GitError::Refused {
            code: "err.stage.notText",
            detail: path.to_string(),
        }),
    }
}

/// The rows of the comparison, the way `compare` makes them (without marks): staging by rows must use the same ones.
pub(crate) fn plain_rows(lt: &str, rt: &str) -> Vec<Row> {
    let (la, ra) = (split_lines(lt), split_lines(rt));
    diff_lines(&la, &ra, &DiffOptions::default()).0
}

pub(crate) fn compare_with(
    left: Side,
    right: Side,
    whitespace: Whitespace,
) -> Result<FileDiff, GitError> {
    let mut token = token(&left, &right);
    if whitespace != Whitespace::None {
        // Its rows are not the plain ones: staging by lines must not accept them.
        token.push('~');
    }
    let mut sides = Vec::with_capacity(2);
    for side in [&left, &right] {
        match side {
            Side::TooLarge(bytes) => return Ok(FileDiff::TooLarge { bytes: *bytes }),
            Side::Missing => sides.push(None),
            Side::Bytes(bytes) => match decode(bytes) {
                Some(text) => sides.push(Some(text)),
                None => return Ok(FileDiff::Binary),
            },
        }
    }
    let info = |t: &Option<nurgit_diff::TextFile>| SideInfo {
        exists: t.is_some(),
        encoding: t.as_ref().map(|t| t.encoding),
        eol: t.as_ref().map(|t| t.eol),
    };
    let (left_info, right_info) = (info(&sides[0]), info(&sides[1]));
    let text =
        |t: &Option<nurgit_diff::TextFile>| t.as_ref().map(|t| t.text.clone()).unwrap_or_default();
    let (lt, rt) = (text(&sides[0]), text(&sides[1]));
    let (la, ra) = (split_lines(&lt), split_lines(&rt));

    let opts = DiffOptions {
        whitespace,
        ..DiffOptions::default()
    };
    let (mut rows, stats) = diff_lines(&la, &ra, &opts);
    // The words that changed inside the lines that changed.
    for row in rows.iter_mut().filter(|r| r.kind == RowKind::Changed) {
        if let (Some(l), Some(r)) = (row.left.as_mut(), row.right.as_mut()) {
            let (lm, rm) = inline_marks(&l.text, &r.text, &opts);
            l.marks = lm;
            r.marks = rm;
        }
    }
    let hunks = compute_hunks(&rows);
    Ok(FileDiff::Text {
        rows,
        stats,
        hunks,
        left: left_info,
        right: right_info,
        token,
    })
}

#[cfg(test)]
mod tests;
