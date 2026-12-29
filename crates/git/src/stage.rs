//! Staging, unstaging and discarding whole files. Staging by rows is in `lines`.
//!
//! Paths are always literal (`--literal-pathspecs`): a file called `*.txt` or `a[1].txt` is that file, not a pattern.

use std::ffi::OsString;
use std::path::Path;

use crate::pathbytes::to_os;
use crate::runner::{refused, run_git, GitError};
use crate::status::status;

fn literal(args: &[&str], paths: &[String]) -> Vec<OsString> {
    let mut v: Vec<OsString> = vec!["--literal-pathspecs".into()];
    v.extend(args.iter().map(OsString::from));
    v.push("--".into());
    v.extend(paths.iter().map(|p| to_os(p)));
    v
}

/// Is there a `HEAD`? A repository without commits has none, and some commands need another form there.
pub(crate) fn has_head(program: &str, repo: &Path) -> Result<bool, GitError> {
    match run_git(
        program,
        Some(repo),
        &["rev-parse", "--verify", "-q", "HEAD"],
    ) {
        Ok(_) => Ok(true),
        Err(GitError::Failed { code: Some(1), .. }) => Ok(false),
        Err(e) => Err(e),
    }
}

/// Puts the changes of these files in the index (additions, modifications and deletions).
pub fn stage(program: &str, repo: &Path, paths: &[String]) -> Result<(), GitError> {
    if paths.is_empty() {
        return Ok(());
    }
    run_git(program, Some(repo), &literal(&["add", "-A"], paths)).map(|_| ())
}

/// Stages everything, new files included.
pub fn stage_all(program: &str, repo: &Path) -> Result<(), GitError> {
    run_git(program, Some(repo), &["add", "-A"]).map(|_| ())
}

/// Takes these files out of the index, leaving the working tree as it is.
pub fn unstage(program: &str, repo: &Path, paths: &[String]) -> Result<(), GitError> {
    if paths.is_empty() {
        return Ok(());
    }
    let args = if has_head(program, repo)? {
        literal(&["restore", "--staged"], paths)
    } else {
        // Without commits there is no HEAD to restore from: the files just leave the index.
        literal(&["rm", "--cached", "-r", "-q", "--ignore-unmatch"], paths)
    };
    run_git(program, Some(repo), &args).map(|_| ())
}

pub fn unstage_all(program: &str, repo: &Path) -> Result<(), GitError> {
    if has_head(program, repo)? {
        run_git(program, Some(repo), &["restore", "--staged", "--", "."]).map(|_| ())
    } else {
        run_git(
            program,
            Some(repo),
            &["rm", "--cached", "-r", "-q", "--ignore-unmatch", "--", "."],
        )
        .map(|_| ())
    }
}

/// Throws away the changes of the working tree of these files: tracked files go back to what the index has
/// (what is staged stays staged), new files are deleted. **Not undoable.** Conflicted files are left alone.
/// The list is read again from git, so a file that was committed or reverted meanwhile is simply skipped.
pub fn discard(program: &str, repo: &Path, paths: &[String]) -> Result<(), GitError> {
    let current = status(program, repo, None)?;
    let mut restore = Vec::new();
    let mut clean = Vec::new();
    for path in paths {
        let Some(e) = current.entries.iter().find(|e| &e.path == path) else {
            continue;
        };
        if e.conflict.is_some() {
            continue;
        }
        // `git restore` leaves a submodule as it is, and says nothing: it is taken back by updating it.
        if e.submodule {
            return Err(refused("err.submodule.discard", path.clone()));
        }
        if e.untracked {
            clean.push(path.clone());
        } else if e.worktree.is_some() {
            restore.push(path.clone());
        }
    }
    if !restore.is_empty() {
        run_git(program, Some(repo), &literal(&["restore"], &restore))?;
    }
    if !clean.is_empty() {
        run_git(
            program,
            Some(repo),
            &literal(&["clean", "-f", "-q"], &clean),
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
