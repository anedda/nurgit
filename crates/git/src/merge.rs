//! Merge, rebase, and the state they leave when they stop on conflicts: continue, skip, abort.
//!
//! git does the work; NurGit starts it, notices that it stopped on conflicts (an operation in progress and files
//! in conflict), and later continues or abandons it. The conflicts themselves are in `conflict`.
//! No editor ever opens: `GIT_EDITOR=true` makes git take the proposed messages as they are.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::history::check_oid;
use crate::refs::check_branch_name;
use crate::runner::{refused, run_git, run_git_with, text, GitError};
use crate::stage::has_head;
use crate::status::status;

/// What a merge, rebase, cherry-pick or revert came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Outcome {
    /// It is finished.
    Done,
    /// There was nothing to do: the branch already has those commits.
    UpToDate,
    /// It stopped: files are in conflict and the operation waits for them (see `operation`).
    Conflicts,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum OperationKind {
    Merge,
    Rebase,
    CherryPick,
    Revert,
}

/// An operation that has not finished.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Operation {
    pub kind: OperationKind,
    /// Rebase: the commit being applied (1-based) and how many there are.
    pub step: Option<u32>,
    pub total: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MergeMode {
    /// Move forward when possible, a merge commit otherwise (git's default).
    Auto,
    /// Always a merge commit.
    NoFastForward,
    /// Only move forward; refuse otherwise.
    FastForwardOnly,
    /// The changes of the branch are staged, without a commit and without a merge: the user commits them.
    Squash,
}

/// How to bring in the upstream commits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PullMode {
    FastForwardOnly,
    Merge,
    Rebase,
    /// The changes of the upstream are staged, without a commit (`pull --squash`).
    Squash,
}

/// Where git keeps a file of its own (`MERGE_HEAD`, `rebase-merge`...), as a path that can be used from here.
fn git_path(program: &str, repo: &Path, name: &str) -> Result<PathBuf, GitError> {
    let out = run_git(program, Some(repo), &["rev-parse", "--git-path", name])?;
    let p = PathBuf::from(text(&out.stdout).trim());
    Ok(if p.is_absolute() { p } else { repo.join(p) })
}

fn read_number(program: &str, repo: &Path, name: &str) -> Option<u32> {
    let path = git_path(program, repo, name).ok()?;
    std::fs::read_to_string(path).ok()?.trim().parse().ok()
}

/// The operation that is waiting, if any.
pub fn operation(program: &str, repo: &Path) -> Result<Option<Operation>, GitError> {
    let exists = |name: &str| git_path(program, repo, name).map(|p| p.exists());
    let simple = |kind| Operation {
        kind,
        step: None,
        total: None,
    };
    if exists("rebase-merge")? {
        return Ok(Some(Operation {
            kind: OperationKind::Rebase,
            step: read_number(program, repo, "rebase-merge/msgnum"),
            total: read_number(program, repo, "rebase-merge/end"),
        }));
    }
    if exists("rebase-apply")? {
        return Ok(Some(Operation {
            kind: OperationKind::Rebase,
            step: read_number(program, repo, "rebase-apply/next"),
            total: read_number(program, repo, "rebase-apply/last"),
        }));
    }
    if exists("MERGE_HEAD")? {
        return Ok(Some(simple(OperationKind::Merge)));
    }
    if exists("CHERRY_PICK_HEAD")? {
        return Ok(Some(simple(OperationKind::CherryPick)));
    }
    if exists("REVERT_HEAD")? {
        return Ok(Some(simple(OperationKind::Revert)));
    }
    Ok(None)
}

/// The message git prepared for the merge commit (without its comment lines).
pub fn merge_message(program: &str, repo: &Path) -> Result<Option<String>, GitError> {
    let path = git_path(program, repo, "MERGE_MSG")?;
    let Ok(raw) = std::fs::read(path) else {
        return Ok(None);
    };
    let message: Vec<String> = text(&raw)
        .lines()
        .filter(|l| !l.starts_with('#'))
        .map(str::to_string)
        .collect();
    Ok(Some(message.join("\n").trim().to_string()).filter(|m| !m.is_empty()))
}

const NO_EDITOR: [(&str, &str); 2] = [("GIT_EDITOR", "true"), ("GIT_SEQUENCE_EDITOR", "true")];

fn editor_env() -> Vec<(String, String)> {
    NO_EDITOR
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

pub(crate) fn run_no_editor(
    program: &str,
    repo: &Path,
    args: &[&str],
    extra_env: &[(String, String)],
    cancel: Option<&crate::runner::CancelToken>,
) -> Result<Vec<u8>, GitError> {
    let mut env = editor_env();
    env.extend(extra_env.iter().cloned());
    run_git_with(program, Some(repo), args, cancel, &env).map(|o| o.stdout)
}

/// After a command that failed or stopped: did it stop on conflicts?
pub(crate) fn stopped_on_conflicts(program: &str, repo: &Path) -> Result<bool, GitError> {
    Ok(
        operation(program, repo)?.is_some()
            && !status(program, repo, None)?.conflicted().is_empty(),
    )
}

pub(crate) fn refuse_if_busy(program: &str, repo: &Path) -> Result<(), GitError> {
    match operation(program, repo)? {
        Some(op) => Err(refused(
            "err.op.inProgress",
            format!("{:?}", op.kind).to_lowercase(),
        )),
        None => Ok(()),
    }
}

/// A branch, remote branch, tag or commit id, as something that can safely follow `merge` or `rebase`.
pub(crate) fn check_target(program: &str, repo: &Path, target: &str) -> Result<(), GitError> {
    let is_ref = target.chars().any(|c| !c.is_ascii_hexdigit()) || target.len() < 4;
    if is_ref {
        check_branch_name(program, repo, target)?;
    } else {
        check_oid(target)?;
    }
    let spec = format!("{target}^{{commit}}");
    match run_git(program, Some(repo), &["rev-parse", "--verify", "-q", &spec]) {
        Ok(_) => Ok(()),
        Err(GitError::Failed { code: Some(1), .. }) => Err(refused("err.branch.missing", target)),
        Err(e) => Err(e),
    }
}

/// Merges a branch (or commit) into the current branch.
pub fn merge(
    program: &str,
    repo: &Path,
    target: &str,
    mode: MergeMode,
) -> Result<Outcome, GitError> {
    refuse_if_busy(program, repo)?;
    if !has_head(program, repo)? {
        return Err(refused("err.history.noCommits", ""));
    }
    check_target(program, repo, target)?;
    let mut args = vec!["merge", "--no-edit"];
    match mode {
        MergeMode::Auto => {}
        MergeMode::NoFastForward => args.push("--no-ff"),
        MergeMode::FastForwardOnly => args.push("--ff-only"),
        MergeMode::Squash => args.push("--squash"),
    }
    args.push(target);
    match run_no_editor(program, repo, &args, &[], None) {
        Ok(out) => Ok(if text(&out).contains("Already up to date") {
            Outcome::UpToDate
        } else {
            Outcome::Done
        }),
        Err(GitError::Failed { code, stderr }) => {
            if stopped_on_conflicts(program, repo)? {
                Ok(Outcome::Conflicts)
            } else if mode == MergeMode::Squash {
                Err(undo_squash(program, repo, target, code, stderr)?)
            } else if stderr.contains("Not possible to fast-forward") {
                Err(refused("err.merge.notFastForward", target))
            } else {
                Err(GitError::Failed { code, stderr })
            }
        }
        Err(e) => Err(e),
    }
}

/// A squash that hit conflicts leaves no operation to abort (git records no merge): the half-done merge is undone
/// here, so the working tree is what it was, and the user is told. Any other failure is returned as it came.
pub(crate) fn undo_squash(
    program: &str,
    repo: &Path,
    what: &str,
    code: Option<i32>,
    stderr: String,
) -> Result<GitError, GitError> {
    if status(program, repo, None)?.conflicted().is_empty() {
        return Ok(GitError::Failed { code, stderr });
    }
    run_git(program, Some(repo), &["reset", "--merge"])?;
    Ok(refused("err.merge.squashConflicts", what))
}

/// Replays the commits of the current branch on top of `onto`.
pub fn rebase(program: &str, repo: &Path, onto: &str) -> Result<Outcome, GitError> {
    refuse_if_busy(program, repo)?;
    if !has_head(program, repo)? {
        return Err(refused("err.history.noCommits", ""));
    }
    let current = run_git(program, Some(repo), &["symbolic-ref", "-q", "HEAD"]);
    if current.is_err() {
        return Err(refused("err.rebase.detached", ""));
    }
    check_target(program, repo, onto)?;
    match run_no_editor(program, repo, &["rebase", onto], &[], None) {
        Ok(out) => Ok(if text(&out).contains("is up to date") {
            Outcome::UpToDate
        } else {
            Outcome::Done
        }),
        Err(GitError::Failed { code, stderr }) => {
            if stopped_on_conflicts(program, repo)? {
                Ok(Outcome::Conflicts)
            } else {
                Err(GitError::Failed { code, stderr })
            }
        }
        Err(e) => Err(e),
    }
}

/// Finishes the operation once its conflicts are resolved and staged: the merge commit (with `message`, or the
/// one git proposed), or the next step of a rebase, cherry-pick or revert (which can stop again).
pub fn continue_operation(
    program: &str,
    repo: &Path,
    message: Option<&str>,
) -> Result<Outcome, GitError> {
    let Some(op) = operation(program, repo)? else {
        return Err(refused("err.op.none", ""));
    };
    if !status(program, repo, None)?.conflicted().is_empty() {
        return Err(refused("err.op.conflictsLeft", ""));
    }
    match op.kind {
        OperationKind::Merge => {
            let message = match message.map(str::trim).filter(|m| !m.is_empty()) {
                Some(m) => m.to_string(),
                None => merge_message(program, repo)?.unwrap_or_else(|| "Merge".to_string()),
            };
            crate::commit::commit(program, repo, &message, false)?;
            Ok(Outcome::Done)
        }
        kind => {
            let verb = match kind {
                OperationKind::Rebase => "rebase",
                OperationKind::CherryPick => "cherry-pick",
                _ => "revert",
            };
            match run_no_editor(program, repo, &[verb, "--continue"], &[], None) {
                Ok(_) => {
                    crate::rebase::forget_plan(program, repo);
                    Ok(Outcome::Done)
                }
                Err(GitError::Failed { code, stderr }) => {
                    if stopped_on_conflicts(program, repo)? {
                        Ok(Outcome::Conflicts)
                    } else {
                        Err(GitError::Failed { code, stderr })
                    }
                }
                Err(e) => Err(e),
            }
        }
    }
}

/// Gives the operation up and puts everything back as it was before it started.
pub fn abort_operation(program: &str, repo: &Path) -> Result<(), GitError> {
    let Some(op) = operation(program, repo)? else {
        return Err(refused("err.op.none", ""));
    };
    let args: [&str; 2] = match op.kind {
        OperationKind::Merge => ["merge", "--abort"],
        OperationKind::Rebase => ["rebase", "--abort"],
        OperationKind::CherryPick => ["cherry-pick", "--abort"],
        OperationKind::Revert => ["revert", "--abort"],
    };
    run_no_editor(program, repo, &args, &[], None)?;
    crate::rebase::forget_plan(program, repo);
    Ok(())
}

/// Rebase only: drops the commit that conflicts and goes on with the next.
pub fn skip_step(program: &str, repo: &Path) -> Result<Outcome, GitError> {
    match operation(program, repo)? {
        Some(Operation {
            kind: OperationKind::Rebase,
            ..
        }) => {}
        Some(_) => return Err(refused("err.op.cannotSkip", "")),
        None => return Err(refused("err.op.none", "")),
    }
    match run_no_editor(program, repo, &["rebase", "--skip"], &[], None) {
        Ok(_) => {
            crate::rebase::forget_plan(program, repo);
            Ok(Outcome::Done)
        }
        Err(GitError::Failed { code, stderr }) => {
            if stopped_on_conflicts(program, repo)? {
                Ok(Outcome::Conflicts)
            } else {
                Err(GitError::Failed { code, stderr })
            }
        }
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests;
