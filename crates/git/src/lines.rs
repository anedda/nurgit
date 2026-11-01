//! Staging, unstaging and discarding by rows (or by whole hunks, which are runs of rows).
//!
//! No patches: git's `apply` needs the context to match to the letter, and that breaks on line endings and
//! near other changes. Instead the new content of the file is built from the two sides we already compare:
//! every changed row takes the text of one side or the other, every equal row stays as it is. The result goes
//! to the index (`hash-object` + `update-index`) or to the working tree (a plain write).
//!
//! | action  | list shown | the result is | rows selected take | the others keep |
//! |---------|------------|---------------|--------------------|-----------------|
//! | stage   | unstaged   | new index     | working tree       | the index       |
//! | unstage | staged     | new index     | HEAD               | the index       |
//! | discard | unstaged   | new file      | the index          | working tree    |
//!
//! The row numbers refer to the rows of `file_diff`; the `token` it returned must come back with them:
//! if the file changed in the meantime the operation is refused instead of touching other lines.

use std::collections::HashSet;
use std::ffi::OsString;
use std::fs;
use std::path::Path;

use nurgit_diff::{encode, Row, RowKind};
use serde::Deserialize;

use crate::file_diff::{load_sides, plain_rows, text_of, token, Area};
use crate::pathbytes::to_os;
use crate::runner::{refused, run_git, run_git_input, GitError};
use crate::status::{status, StatusEntry};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LineAction {
    Stage,
    Unstage,
    Discard,
}

impl LineAction {
    fn area(self) -> Area {
        match self {
            LineAction::Unstage => Area::Staged,
            _ => Area::Unstaged,
        }
    }
}

/// The lines of a text, each with its own terminator (`""` for a last line without one).
/// It splits exactly like `split_lines`, so that line `n` here is row cell `n` there.
fn split_keep(text: &str) -> Vec<(&str, &str)> {
    let bytes = text.as_bytes();
    let mut lines = Vec::new();
    let (mut start, mut i) = (0, 0);
    while i < bytes.len() {
        match bytes[i] {
            b'\n' => {
                lines.push((&text[start..i], &text[i..=i]));
                start = i + 1;
            }
            b'\r' => {
                let end = if bytes.get(i + 1) == Some(&b'\n') {
                    i + 2
                } else {
                    i + 1
                };
                lines.push((&text[start..i], &text[i..end]));
                i = end - 1;
                start = end;
            }
            _ => {}
        }
        i += 1;
    }
    if start < text.len() {
        lines.push((&text[start..], ""));
    }
    lines
}

/// Builds the new text. `take_right`: a selected row takes the right side (stage) instead of the left (unstage, discard).
/// `base_left`: the equal rows come from the left side (stage) instead of the right one.
fn merge(
    left: &str,
    right: &str,
    rows: &[Row],
    selected: &HashSet<usize>,
    take_right: bool,
    base_left: bool,
) -> String {
    let (lk, rk) = (split_keep(left), split_keep(right));
    // The terminator for a line that has none but is no longer the last one: the one the base side uses most.
    let base = if base_left { &lk } else { &rk };
    let fallback = base
        .iter()
        .map(|l| l.1)
        .find(|t| !t.is_empty())
        .unwrap_or("\n");

    let mut out: Vec<(&str, &str)> = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        let side_pick = |use_right: bool| {
            let (cell, lines) = if use_right {
                (&row.right, &rk)
            } else {
                (&row.left, &lk)
            };
            cell.as_ref().and_then(|c| lines.get(c.number - 1)).copied()
        };
        let line = if row.kind == RowKind::Equal {
            side_pick(!base_left)
        } else {
            // Selected rows take one side, the others the other one.
            let use_right = if selected.contains(&i) {
                take_right
            } else {
                !take_right
            };
            side_pick(use_right)
        };
        out.extend(line);
    }
    let last = out.len().saturating_sub(1);
    let mut text = String::with_capacity(left.len().max(right.len()));
    for (n, (content, term)) in out.iter().enumerate() {
        text.push_str(content);
        text.push_str(if term.is_empty() && n != last {
            fallback
        } else {
            term
        });
    }
    text
}

/// The mode of the file as the index (or, failing that, `HEAD`) has it; `None` if neither knows it.
fn known_mode(program: &str, repo: &Path, path: &str) -> Result<Option<String>, GitError> {
    let p = to_os(path);
    let first = |out: &[u8]| {
        String::from_utf8_lossy(out)
            .split_whitespace()
            .next()
            .map(str::to_string)
    };
    let args = |cmd: &[&str]| -> Vec<OsString> {
        let mut v: Vec<OsString> = vec!["--literal-pathspecs".into()];
        v.extend(cmd.iter().map(OsString::from));
        v.push("--".into());
        v.push(p.clone());
        v
    };
    if let Some(m) = first(&run_git(program, Some(repo), &args(&["ls-files", "-s"]))?.stdout) {
        return Ok(Some(m));
    }
    if crate::stage::has_head(program, repo)? {
        if let Some(m) = first(&run_git(program, Some(repo), &args(&["ls-tree", "HEAD"]))?.stdout) {
            return Ok(Some(m));
        }
    }
    Ok(None)
}

fn write_index(
    program: &str,
    repo: &Path,
    path: &str,
    mode: &str,
    content: &[u8],
) -> Result<(), GitError> {
    let oid = run_git_input(
        program,
        Some(repo),
        &["hash-object", "-w", "--stdin"],
        content,
    )?;
    let oid = String::from_utf8_lossy(&oid.stdout).trim().to_string();
    let mut cacheinfo = OsString::from(format!("{mode},{oid},"));
    cacheinfo.push(to_os(path));
    let args: Vec<OsString> = vec![
        "--literal-pathspecs".into(),
        "update-index".into(),
        "--add".into(),
        "--cacheinfo".into(),
        cacheinfo,
    ];
    run_git(program, Some(repo), &args).map(|_| ())
}

fn remove_from_index(program: &str, repo: &Path, path: &str) -> Result<(), GitError> {
    let args: Vec<OsString> = vec![
        "--literal-pathspecs".into(),
        "update-index".into(),
        "--force-remove".into(),
        "--".into(),
        to_os(path),
    ];
    run_git(program, Some(repo), &args).map(|_| ())
}

#[cfg(unix)]
fn exec_bit(repo: &Path, path: &str) -> bool {
    use std::os::unix::fs::PermissionsExt;
    fs::metadata(repo.join(to_os(path))).is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
}
#[cfg(not(unix))]
fn exec_bit(_repo: &Path, _path: &str) -> bool {
    false
}

/// Applies `action` to the rows `selected` (indexes into the rows of `file_diff` for the same list) of `path`.
/// `token` is the one `file_diff` returned with those rows.
pub fn apply_rows(
    program: &str,
    repo: &Path,
    path: &str,
    action: LineAction,
    selected: &[usize],
    token_seen: &str,
) -> Result<(), GitError> {
    let current = status(program, repo, None)?;
    let entry: &StatusEntry = current
        .entries
        .iter()
        .find(|e| e.path == path)
        .ok_or_else(|| GitError::NoChange {
            path: path.to_string(),
        })?;
    if entry.conflict.is_some() || entry.submodule {
        return Err(refused("err.stage.notRegular", path));
    }
    // A symbolic link is not text to edit by rows.
    if let Ok(meta) = fs::symlink_metadata(repo.join(to_os(path))) {
        if meta.file_type().is_symlink() {
            return Err(refused("err.stage.notRegular", path));
        }
    }
    let known = known_mode(program, repo, path)?;
    if known
        .as_deref()
        .is_some_and(|m| m != "100644" && m != "100755")
    {
        return Err(refused("err.stage.notRegular", path));
    }

    let (left, right) = load_sides(program, repo, entry, action.area())?;
    if token(&left, &right) != token_seen {
        return Err(refused("err.stage.stale", path));
    }
    let (lt, rt) = (text_of(&left, path)?, text_of(&right, path)?);
    let (ltext, rtext) = (
        lt.as_ref().map(|t| t.text.as_str()).unwrap_or_default(),
        rt.as_ref().map(|t| t.text.as_str()).unwrap_or_default(),
    );
    let rows = plain_rows(ltext, rtext);
    let selected: HashSet<usize> = selected.iter().copied().collect();
    if selected.is_empty()
        || selected
            .iter()
            .any(|&i| rows.get(i).is_none_or(|r| r.kind == RowKind::Equal))
    {
        return Err(refused("err.stage.badSelection", path));
    }
    let all_changes_selected = rows
        .iter()
        .enumerate()
        .all(|(i, r)| r.kind == RowKind::Equal || selected.contains(&i));

    let stage = action == LineAction::Stage;
    let (take_right, base_left) = (stage, stage);
    // The encoding of the base side is kept; the other side must agree, or characters would be lost.
    let (base, other) = if base_left { (&lt, &rt) } else { (&rt, &lt) };
    let encoding = match (base, other) {
        (Some(b), Some(o)) if b.encoding != o.encoding => {
            return Err(refused("err.stage.encoding", path))
        }
        (Some(b), _) => b.encoding,
        (None, Some(o)) => o.encoding,
        (None, None) => nurgit_diff::Encoding::Utf8,
    };
    let merged = merge(ltext, rtext, &rows, &selected, take_right, base_left);
    let bytes = encode(&merged, encoding).map_err(|_| refused("err.stage.encoding", path))?;

    match action {
        LineAction::Discard => {
            let file = repo.join(to_os(path));
            // Discarding every change of a file that is not in the index is removing it.
            if lt.is_none() && merged.is_empty() && all_changes_selected {
                fs::remove_file(&file).map_err(|e| GitError::Failed {
                    code: None,
                    stderr: format!("{path}: {e}"),
                })?;
            } else {
                fs::write(&file, &bytes).map_err(|e| GitError::Failed {
                    code: None,
                    stderr: format!("{path}: {e}"),
                })?;
            }
            Ok(())
        }
        LineAction::Stage | LineAction::Unstage => {
            let leaves_index = merged.is_empty()
                && all_changes_selected
                && if stage { rt.is_none() } else { lt.is_none() };
            if leaves_index {
                // Everything that was added is taken back (or everything that was deleted is staged): no file.
                return remove_from_index(program, repo, path);
            }
            let mode = match known {
                Some(m) => m,
                None if exec_bit(repo, path) => "100755".to_string(),
                None => "100644".to_string(),
            };
            write_index(program, repo, path, &mode, &bytes)
        }
    }
}

#[cfg(test)]
mod tests;
