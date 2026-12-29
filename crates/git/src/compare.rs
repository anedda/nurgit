//! Two commits compared with each other: which files differ, and how one of them differs.

use std::path::Path;

use serde::Serialize;

use crate::file_diff::{blob, compare_with, FileDiff, Side};
use crate::history::{changed_files, check_oid, CommitFile};
use crate::pathbytes::spec;
use crate::runner::{run_git, GitError};
use crate::submodule::tree_change;
use nurgit_diff::Whitespace;

/// What changed from `from` to `to`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Comparison {
    pub from: String,
    pub to: String,
    pub files: Vec<CommitFile>,
}

/// Is `a` an ancestor of `b` (or the same commit)?
fn is_ancestor(program: &str, repo: &Path, a: &str, b: &str) -> Result<bool, GitError> {
    match run_git(program, Some(repo), &["merge-base", "--is-ancestor", a, b]) {
        Ok(_) => Ok(true),
        Err(GitError::Failed { code: Some(1), .. }) => Ok(false),
        Err(e) => Err(e),
    }
}

/// The files that differ between two commits. The older one is the start when one comes from the other
/// (whatever the order they are given in); otherwise `a` is the start and `b` the end.
pub fn compare_commits(
    program: &str,
    repo: &Path,
    a: &str,
    b: &str,
) -> Result<Comparison, GitError> {
    check_oid(a)?;
    check_oid(b)?;
    let (from, to) =
        if a != b && is_ancestor(program, repo, b, a)? && !is_ancestor(program, repo, a, b)? {
            (b, a)
        } else {
            (a, b)
        };
    let from = full_id(program, repo, from)?;
    let to = full_id(program, repo, to)?;
    let files = changed_files(program, repo, &from, &to)?;
    Ok(Comparison { from, to, files })
}

fn full_id(program: &str, repo: &Path, oid: &str) -> Result<String, GitError> {
    let spec = format!("{oid}^{{commit}}");
    let out = run_git(program, Some(repo), &["rev-parse", "--verify", &spec])?;
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// How one file differs between two commits (`orig_path`: where it was in `from`, after a rename).
pub fn compare_file_diff(
    program: &str,
    repo: &Path,
    from: &str,
    to: &str,
    path: &str,
    orig_path: Option<&str>,
) -> Result<FileDiff, GitError> {
    compare_file_diff_with(program, repo, from, to, path, orig_path, Whitespace::None)
}

/// [`compare_file_diff`] with some whitespace differences not counting.
pub fn compare_file_diff_with(
    program: &str,
    repo: &Path,
    from: &str,
    to: &str,
    path: &str,
    orig_path: Option<&str>,
    whitespace: Whitespace,
) -> Result<FileDiff, GitError> {
    check_oid(from)?;
    check_oid(to)?;
    let left = blob(
        program,
        repo,
        spec(&format!("{from}:"), orig_path.unwrap_or(path)),
    );
    let right = blob(program, repo, spec(&format!("{to}:"), path));
    // A submodule has no file to read: its commit is not an object of this repository.
    let readable = |s: &Result<Side, GitError>| matches!(s, Ok(Side::Bytes(_) | Side::TooLarge(_)));
    if !(readable(&left) && readable(&right)) {
        if let Some(diff) = tree_change(program, repo, Some(from), to, path, orig_path)? {
            return Ok(diff);
        }
    }
    compare_with(left?, right?, whitespace)
}

#[cfg(test)]
mod tests;
