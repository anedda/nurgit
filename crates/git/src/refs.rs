//! Branches, tags and stashes: listing them and the operations on them, plus the actions on one commit
//! (cherry-pick, revert, reset). Every operation is a real `git` command.
//!
//! Names typed by the user are checked with `git check-ref-format` before they reach a command line
//! (so a name can never be read as an option), and commit ids must be hexadecimal.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::history::check_oid;
use crate::merge::{refuse_if_busy, run_no_editor, Outcome};
use crate::runner::{refused, run_git, run_git_input, text, GitError};
use crate::stage::has_head;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BranchRef {
    pub name: String,
    pub oid: String,
    /// The branch that is checked out.
    pub current: bool,
    pub upstream: Option<String>,
    pub ahead: u32,
    pub behind: u32,
    /// The upstream is set, but the branch it names no longer exists.
    pub gone: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteBranchRef {
    pub remote: String,
    /// With the remote in front: `origin/main`.
    pub name: String,
    pub oid: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TagRef {
    pub name: String,
    /// The commit the tag points to (for an annotated tag, the commit under the tag object).
    pub oid: String,
    pub annotated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StashRef {
    pub index: u32,
    pub oid: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct RefList {
    /// The branch HEAD is on (it can be a branch with no commit yet); `None` when HEAD is detached.
    pub head: Option<String>,
    pub branches: Vec<BranchRef>,
    pub remotes: Vec<RemoteBranchRef>,
    pub tags: Vec<TagRef>,
    pub stashes: Vec<StashRef>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ResetMode {
    /// Move the branch only.
    Soft,
    /// Move the branch and empty the index; the files keep their contents.
    Mixed,
    /// Move the branch and overwrite the files. **Loses uncommitted changes.**
    Hard,
}

/// `[ahead 1, behind 2]`, `[ahead 3]`, `[gone]` or nothing.
fn parse_track(track: &str) -> (u32, u32, bool) {
    let inner = track.trim().trim_start_matches('[').trim_end_matches(']');
    if inner == "gone" {
        return (0, 0, true);
    }
    let (mut ahead, mut behind) = (0, 0);
    for part in inner.split(',') {
        let part = part.trim();
        if let Some(n) = part.strip_prefix("ahead ") {
            ahead = n.parse().unwrap_or(0);
        } else if let Some(n) = part.strip_prefix("behind ") {
            behind = n.parse().unwrap_or(0);
        }
    }
    (ahead, behind, false)
}

/// Branches, remote branches, tags and stashes of the repository.
pub fn list_refs(program: &str, repo: &Path) -> Result<RefList, GitError> {
    let out = run_git(
        program,
        Some(repo),
        &[
            "for-each-ref",
            "--sort=refname",
            "--format=%(refname)%1f%(objectname)%1f%(HEAD)%1f%(upstream:short)%1f%(upstream:track)%1f%(objecttype)%1f%(*objectname)",
            "refs/heads",
            "refs/remotes",
            "refs/tags",
        ],
    )?;
    let mut list = RefList::default();
    for line in text(&out.stdout).lines() {
        let f: Vec<&str> = line.split('\u{1f}').collect();
        if f.len() < 7 {
            continue;
        }
        let (full, oid) = (f[0], f[1].to_string());
        if let Some(name) = full.strip_prefix("refs/heads/") {
            let (ahead, behind, gone) = parse_track(f[4]);
            list.branches.push(BranchRef {
                name: name.to_string(),
                oid,
                current: f[2] == "*",
                upstream: Some(f[3].to_string()).filter(|u| !u.is_empty()),
                ahead,
                behind,
                gone,
            });
        } else if let Some(name) = full.strip_prefix("refs/remotes/") {
            // `origin/HEAD` is a pointer to another branch, not a branch.
            if name.ends_with("/HEAD") {
                continue;
            }
            let remote = name.split('/').next().unwrap_or(name).to_string();
            list.remotes.push(RemoteBranchRef {
                remote,
                name: name.to_string(),
                oid,
            });
        } else if let Some(name) = full.strip_prefix("refs/tags/") {
            let annotated = f[5] == "tag";
            let target = if annotated && !f[6].is_empty() {
                f[6].to_string()
            } else {
                oid
            };
            list.tags.push(TagRef {
                name: name.to_string(),
                oid: target,
                annotated,
            });
        }
    }
    list.head = match run_git(
        program,
        Some(repo),
        &["symbolic-ref", "-q", "--short", "HEAD"],
    ) {
        Ok(o) => Some(text(&o.stdout).trim().to_string()),
        Err(GitError::Failed { code: Some(1), .. }) => None,
        Err(e) => return Err(e),
    };
    let stash = run_git(
        program,
        Some(repo),
        &["stash", "list", "--format=%H%x1f%gs"],
    )?;
    for (index, line) in text(&stash.stdout).lines().enumerate() {
        let (oid, message) = line.split_once('\u{1f}').unwrap_or((line, ""));
        list.stashes.push(StashRef {
            index: index as u32,
            oid: oid.to_string(),
            message: message.to_string(),
        });
    }
    Ok(list)
}

// ---------------------------------------------------------------------------------------------
// Names

pub(crate) fn check_branch_name(program: &str, repo: &Path, name: &str) -> Result<(), GitError> {
    // `--branch` also accepts `@{-1}` and the like: only plain names are wanted here.
    if name.is_empty() || name.starts_with('-') || name.contains("@{") || name == "@" {
        return Err(refused("err.ref.invalidName", name));
    }
    match run_git(program, Some(repo), &["check-ref-format", "--branch", name]) {
        Ok(_) => Ok(()),
        Err(GitError::Failed { .. }) => Err(refused("err.ref.invalidName", name)),
        Err(e) => Err(e),
    }
}

pub(crate) fn check_tag_name(program: &str, repo: &Path, name: &str) -> Result<(), GitError> {
    if name.is_empty() || name.starts_with('-') {
        return Err(refused("err.ref.invalidName", name));
    }
    match run_git(
        program,
        Some(repo),
        &["check-ref-format", &format!("refs/tags/{name}")],
    ) {
        Ok(_) => Ok(()),
        Err(GitError::Failed { .. }) => Err(refused("err.ref.invalidName", name)),
        Err(e) => Err(e),
    }
}

pub(crate) fn ref_exists(program: &str, repo: &Path, full: &str) -> Result<bool, GitError> {
    match run_git(program, Some(repo), &["rev-parse", "--verify", "-q", full]) {
        Ok(_) => Ok(true),
        Err(GitError::Failed { code: Some(1), .. }) => Ok(false),
        Err(e) => Err(e),
    }
}

// ---------------------------------------------------------------------------------------------
// Branches

/// Creates a branch at `start` (a commit id; HEAD when `None`). With `switch` it is checked out too.
pub fn create_branch(
    program: &str,
    repo: &Path,
    name: &str,
    start: Option<&str>,
    switch: bool,
) -> Result<(), GitError> {
    check_branch_name(program, repo, name)?;
    if let Some(oid) = start {
        check_oid(oid)?;
    }
    if ref_exists(program, repo, &format!("refs/heads/{name}"))? {
        return Err(refused("err.branch.exists", name));
    }
    let mut args: Vec<&str> = if switch {
        vec!["switch", "-c", name]
    } else {
        vec!["branch", name]
    };
    if let Some(oid) = start {
        args.push(oid);
    }
    run_git(program, Some(repo), &args).map(|_| ())
}

/// Checks out a local branch.
pub fn switch_branch(program: &str, repo: &Path, name: &str) -> Result<(), GitError> {
    check_branch_name(program, repo, name)?;
    if !ref_exists(program, repo, &format!("refs/heads/{name}"))? {
        return Err(refused("err.branch.missing", name));
    }
    run_git(program, Some(repo), &["switch", name]).map(|_| ())
}

/// Checks out a remote branch (`origin/feature`): a local branch with the same name is created, tracking it.
pub fn switch_remote_branch(program: &str, repo: &Path, name: &str) -> Result<(), GitError> {
    check_branch_name(program, repo, name)?;
    if !ref_exists(program, repo, &format!("refs/remotes/{name}"))? {
        return Err(refused("err.branch.missing", name));
    }
    let local = name.split_once('/').map_or(name, |(_, rest)| rest);
    if ref_exists(program, repo, &format!("refs/heads/{local}"))? {
        return Err(refused("err.branch.exists", local));
    }
    run_git(program, Some(repo), &["switch", "--track", name]).map(|_| ())
}

/// Leaves HEAD on a commit, on no branch.
pub fn switch_detached(program: &str, repo: &Path, oid: &str) -> Result<(), GitError> {
    check_oid(oid)?;
    run_git(program, Some(repo), &["switch", "--detach", oid]).map(|_| ())
}

pub fn rename_branch(program: &str, repo: &Path, old: &str, new: &str) -> Result<(), GitError> {
    check_branch_name(program, repo, old)?;
    check_branch_name(program, repo, new)?;
    if ref_exists(program, repo, &format!("refs/heads/{new}"))? {
        return Err(refused("err.branch.exists", new));
    }
    run_git(program, Some(repo), &["branch", "-m", old, new]).map(|_| ())
}

/// Deletes a local branch. Without `force`, a branch with commits that are on no other branch is refused
/// (`err.branch.notMerged`): the UI then asks for confirmation and calls again with `force`.
pub fn delete_branch(program: &str, repo: &Path, name: &str, force: bool) -> Result<(), GitError> {
    check_branch_name(program, repo, name)?;
    let list = list_refs(program, repo)?;
    if list.head.as_deref() == Some(name) {
        return Err(refused("err.branch.isCurrent", name));
    }
    match run_git(
        program,
        Some(repo),
        &["branch", if force { "-D" } else { "-d" }, name],
    ) {
        Err(GitError::Failed { stderr, .. }) if stderr.contains("not fully merged") => {
            Err(refused("err.branch.notMerged", name))
        }
        other => other.map(|_| ()),
    }
}

// ---------------------------------------------------------------------------------------------
// Tags

/// Creates a tag on `target` (a commit id; HEAD when `None`). With a message it is an annotated tag.
pub fn create_tag(
    program: &str,
    repo: &Path,
    name: &str,
    target: Option<&str>,
    message: Option<&str>,
) -> Result<(), GitError> {
    check_tag_name(program, repo, name)?;
    if let Some(oid) = target {
        check_oid(oid)?;
    }
    if ref_exists(program, repo, &format!("refs/tags/{name}"))? {
        return Err(refused("err.tag.exists", name));
    }
    let message = message.map(str::trim).filter(|m| !m.is_empty());
    let mut args: Vec<&str> = vec!["tag"];
    if message.is_some() {
        args.extend(["-a", "-F", "-"]);
    }
    args.push(name);
    if let Some(oid) = target {
        args.push(oid);
    }
    match message {
        Some(m) => run_git_input(program, Some(repo), &args, m.as_bytes()).map(|_| ()),
        None => run_git(program, Some(repo), &args).map(|_| ()),
    }
}

pub fn delete_tag(program: &str, repo: &Path, name: &str) -> Result<(), GitError> {
    check_tag_name(program, repo, name)?;
    if !ref_exists(program, repo, &format!("refs/tags/{name}"))? {
        return Err(refused("err.tag.missing", name));
    }
    run_git(program, Some(repo), &["tag", "-d", name]).map(|_| ())
}

// ---------------------------------------------------------------------------------------------
// Stash

fn stash_ref(index: u32) -> String {
    format!("stash@{{{index}}}")
}

/// Puts the changes of the working tree and the index aside. New files are included only with `untracked`.
pub fn stash_push(
    program: &str,
    repo: &Path,
    message: Option<&str>,
    untracked: bool,
) -> Result<(), GitError> {
    let mut args: Vec<&str> = vec!["stash", "push"];
    if untracked {
        args.push("--include-untracked");
    }
    let message = message.map(str::trim).filter(|m| !m.is_empty());
    if let Some(m) = message {
        args.extend(["-m", m]);
    }
    let out = run_git(program, Some(repo), &args)?;
    if text(&out.stdout).contains("No local changes to save") {
        return Err(refused("err.stash.nothing", ""));
    }
    Ok(())
}

fn stash_exists(program: &str, repo: &Path, index: u32) -> Result<(), GitError> {
    if ref_exists(program, repo, &stash_ref(index))? {
        Ok(())
    } else {
        Err(refused("err.stash.missing", index.to_string()))
    }
}

/// Applies a stash and keeps it.
pub fn stash_apply(program: &str, repo: &Path, index: u32) -> Result<(), GitError> {
    stash_exists(program, repo, index)?;
    run_git(program, Some(repo), &["stash", "apply", &stash_ref(index)]).map(|_| ())
}

/// Applies a stash and removes it (when applying fails, the stash stays).
pub fn stash_pop(program: &str, repo: &Path, index: u32) -> Result<(), GitError> {
    stash_exists(program, repo, index)?;
    run_git(program, Some(repo), &["stash", "pop", &stash_ref(index)]).map(|_| ())
}

/// Removes a stash. **Not undoable** (the commit stays in the object database for a while, no more).
pub fn stash_drop(program: &str, repo: &Path, index: u32) -> Result<(), GitError> {
    stash_exists(program, repo, index)?;
    run_git(program, Some(repo), &["stash", "drop", &stash_ref(index)]).map(|_| ())
}

// ---------------------------------------------------------------------------------------------
// Actions on one commit

fn parent_count(program: &str, repo: &Path, oid: &str) -> Result<usize, GitError> {
    let out = run_git(
        program,
        Some(repo),
        &["rev-list", "--parents", "-n", "1", oid],
    )?;
    Ok(text(&out.stdout)
        .split_whitespace()
        .count()
        .saturating_sub(1))
}

/// Cherry-pick and revert share the way they stop: on a conflict the operation waits for the conflicts to be
/// resolved (`merge::continue_operation`) or abandoned (`merge::abort_operation`). With several commits git does
/// them in the order given, and goes on with the next ones when the conflicts of one are resolved and continued.
fn pick_like(
    program: &str,
    repo: &Path,
    verb: &'static str,
    head: &str,
    oids: &[&str],
) -> Result<Outcome, GitError> {
    if oids.is_empty() {
        return Err(refused("err.pick.nothing", ""));
    }
    for oid in oids {
        check_oid(oid)?;
    }
    refuse_if_busy(program, repo)?;
    if !has_head(program, repo)? {
        return Err(refused("err.history.noCommits", ""));
    }
    let mut args: Vec<&str> = vec![verb];
    if verb == "revert" {
        args.push("--no-edit");
    }
    let mut merges = 0;
    for oid in oids {
        if parent_count(program, repo, oid)? > 1 {
            merges += 1;
        }
    }
    if merges > 0 {
        // `-m 1` is for one merge; with several commits it would be a guess for the others.
        if oids.len() > 1 {
            return Err(refused("err.pick.mergeInMany", ""));
        }
        args.extend(["-m", "1"]);
    }
    args.extend(oids);
    match run_no_editor(program, repo, &args, &[], None) {
        Ok(_) => Ok(Outcome::Done),
        Err(err) => {
            if ref_exists(program, repo, head)? {
                let empty =
                    matches!(&err, GitError::Failed { stderr, .. } if stderr.contains("now empty"));
                if empty {
                    // Nothing to apply: no reason to keep the operation waiting (and what came before is undone).
                    let _ = run_git(program, Some(repo), &[verb, "--abort"]);
                    return Err(refused(
                        "err.pick.empty",
                        oids[0].chars().take(7).collect::<String>(),
                    ));
                }
                // Conflicts: the operation waits for them to be resolved (or abandoned).
                return Ok(Outcome::Conflicts);
            }
            Err(err)
        }
    }
}

/// Applies the changes of a commit on top of HEAD as a new commit.
pub fn cherry_pick(program: &str, repo: &Path, oid: &str) -> Result<Outcome, GitError> {
    pick_like(program, repo, "cherry-pick", "CHERRY_PICK_HEAD", &[oid])
}

/// Applies the changes of several commits, in the order given (the oldest first), each as a new commit on top of HEAD.
/// A conflict stops at that commit; resolving it and continuing goes on with the rest. Merge commits are refused.
pub fn cherry_pick_many(program: &str, repo: &Path, oids: &[String]) -> Result<Outcome, GitError> {
    let list: Vec<&str> = oids.iter().map(String::as_str).collect();
    pick_like(program, repo, "cherry-pick", "CHERRY_PICK_HEAD", &list)
}

/// Adds a commit that undoes a commit.
pub fn revert(program: &str, repo: &Path, oid: &str) -> Result<Outcome, GitError> {
    pick_like(program, repo, "revert", "REVERT_HEAD", &[oid])
}

/// Moves the current branch to a commit.
pub fn reset(program: &str, repo: &Path, oid: &str, mode: ResetMode) -> Result<(), GitError> {
    check_oid(oid)?;
    let flag = match mode {
        ResetMode::Soft => "--soft",
        ResetMode::Mixed => "--mixed",
        ResetMode::Hard => "--hard",
    };
    run_git(program, Some(repo), &["reset", flag, oid]).map(|_| ())
}

#[cfg(test)]
mod tests;
