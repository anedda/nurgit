//! Which branches and tags have a commit in their history: `git for-each-ref --contains`.
//!
//! The detail of a commit says it ("contained in"): the local branches, the remote ones and the tags that can reach it.
//! On a repository with a long history and many references this takes a moment, so the window asks for it only when it
//! shows it; a list is cut at `MAX_PER_KIND` names of each kind and the rest is counted.

use serde::Serialize;
use std::path::Path;

use crate::history::check_oid;
use crate::runner::{run_git, text, GitError};

/// The most names kept of each kind (local branches, remote branches, tags).
pub const MAX_PER_KIND: usize = 200;

/// The references that contain a commit.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Containing {
    /// Local branches, by name.
    pub branches: Vec<String>,
    /// The branch that is checked out, when it is one of them.
    pub current: Option<String>,
    /// Remote branches, with their remote (`origin/main`); the pointer `origin/HEAD` is not a branch.
    pub remotes: Vec<String>,
    pub tags: Vec<String>,
    /// How many names were left out for being past `MAX_PER_KIND`.
    pub more: u32,
}

/// The branches and tags that contain the commit `oid`.
pub fn refs_containing(program: &str, repo: &Path, oid: &str) -> Result<Containing, GitError> {
    refs_containing_up_to(program, repo, oid, MAX_PER_KIND)
}

fn refs_containing_up_to(
    program: &str,
    repo: &Path,
    oid: &str,
    limit: usize,
) -> Result<Containing, GitError> {
    check_oid(oid)?;
    // `%(HEAD)` is `*` on the branch that is checked out and a space on the others.
    let out = run_git(
        program,
        Some(repo),
        &[
            "for-each-ref",
            "--contains",
            oid,
            "--format=%(HEAD)%(refname)",
            "refs/heads",
            "refs/remotes",
            "refs/tags",
        ],
    )?;
    let mut found = Containing::default();
    for line in text(&out.stdout).lines() {
        let (mark, name) = line.split_at(line.len().min(1));
        let (list, name) = if let Some(n) = name.strip_prefix("refs/heads/") {
            (&mut found.branches, n)
        } else if let Some(n) = name.strip_prefix("refs/remotes/") {
            // `origin/HEAD` points to another branch: it is not one.
            if n.ends_with("/HEAD") {
                continue;
            }
            (&mut found.remotes, n)
        } else if let Some(n) = name.strip_prefix("refs/tags/") {
            (&mut found.tags, n)
        } else {
            continue;
        };
        if list.len() >= limit {
            found.more += 1;
            continue;
        }
        if mark == "*" {
            found.current = Some(name.to_string());
        }
        list.push(name.to_string());
    }
    Ok(found)
}

#[cfg(test)]
mod tests;
