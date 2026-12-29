//! Creating a commit, and amending the last one.
//!
//! The message goes to git on the standard input (`-F -`): no temporary file, no quoting. Hooks run as usual
//! (`pre-commit`, `commit-msg`...): if one rejects the commit, its output is in the error.

use std::path::Path;

use serde::Serialize;

use crate::runner::{refused, run_git, run_git_input, GitError};
use crate::stage::has_head;
use crate::status::status;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitResult {
    /// Abbreviated id of the new commit.
    pub oid: String,
    /// First line of the message.
    pub summary: String,
}

/// Commits what is staged. With `amend` the last commit is replaced by a new one (staged changes included,
/// and the message given here). **Amending a commit already pushed means rewriting history.**
pub fn commit(
    program: &str,
    repo: &Path,
    message: &str,
    amend: bool,
) -> Result<CommitResult, GitError> {
    if message.trim().is_empty() {
        return Err(refused("err.commit.emptyMessage", ""));
    }
    let current = status(program, repo, None)?;
    if !current.conflicted().is_empty() {
        return Err(refused("err.commit.unmerged", ""));
    }
    let merging = run_git(
        program,
        Some(repo),
        &["rev-parse", "-q", "--verify", "MERGE_HEAD"],
    )
    .is_ok();
    if amend {
        if !has_head(program, repo)? {
            return Err(refused("err.commit.nothingToAmend", ""));
        }
    } else if current.staged().is_empty() && !merging {
        return Err(refused("err.commit.nothingStaged", ""));
    }

    let mut text = message.trim_end().to_string();
    text.push('\n');
    let mut args = vec!["commit", "-F", "-"];
    if amend {
        args.push("--amend");
    }
    run_git_input(program, Some(repo), &args, text.as_bytes()).map_err(|e| match e {
        GitError::Failed { ref stderr, .. }
            if stderr.contains("Please tell me who you are")
                || stderr.contains("Author identity unknown")
                || stderr.contains("empty ident name") =>
        {
            refused("err.commit.identity", "")
        }
        other => other,
    })?;

    let out = run_git(program, Some(repo), &["rev-parse", "--short", "HEAD"])?;
    Ok(CommitResult {
        oid: String::from_utf8_lossy(&out.stdout).trim().to_string(),
        summary: message
            .trim()
            .lines()
            .next()
            .unwrap_or_default()
            .to_string(),
    })
}

/// The full message of the last commit, to start an amend from; `None` in a repository without commits.
pub fn last_commit_message(program: &str, repo: &Path) -> Result<Option<String>, GitError> {
    if !has_head(program, repo)? {
        return Ok(None);
    }
    let out = run_git(program, Some(repo), &["log", "-1", "--format=%B"])?;
    Ok(Some(
        String::from_utf8_lossy(&out.stdout).trim_end().to_string(),
    ))
}

/// How many commits are looked at to find the recent messages: enough to skip the repeated ones, and quick on any history.
const RECENT_COMMITS_READ: &str = "-50";

/// The full messages of the last commits of the current branch, the newest first, each one once: at most `count`.
/// Empty in a repository without commits.
pub fn recent_commit_messages(
    program: &str,
    repo: &Path,
    count: usize,
) -> Result<Vec<String>, GitError> {
    if !has_head(program, repo)? {
        return Ok(Vec::new());
    }
    let out = run_git(
        program,
        Some(repo),
        &["log", "-z", RECENT_COMMITS_READ, "--format=%B", "HEAD"],
    )?;
    let text = String::from_utf8_lossy(&out.stdout);
    let mut messages: Vec<String> = Vec::new();
    for message in text.split('\0').map(str::trim) {
        if messages.len() == count {
            break;
        }
        if !message.is_empty() && !messages.iter().any(|m| m == message) {
            messages.push(message.to_string());
        }
    }
    Ok(messages)
}

#[cfg(test)]
mod tests;
