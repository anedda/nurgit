//! The interactive rebase: the commits to replay are listed, the person reorders them and gives each an action,
//! and git replays them with that plan. No editor opens: the plan is the "todo" file git would have shown, written
//! by `GIT_SEQUENCE_EDITOR`, and a new message is put in place by an `exec` line after the commit.
//!
//! Conflicts stop it like any rebase: `operation`, `continue_operation`, `skip_step` and `abort_operation` go on from there.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::history::check_oid;
use crate::merge::{check_target, refuse_if_busy, run_no_editor, stopped_on_conflicts, Outcome};
use crate::runner::{refused, run_git, text, GitError};
use crate::stage::has_head;

/// A commit the rebase would replay.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanCommit {
    pub oid: String,
    pub subject: String,
    /// The whole message, to start from when it is reworded.
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StepAction {
    /// Keep the commit as it is.
    Pick,
    /// Keep the commit with a new message (`Step::message`).
    Reword,
    /// Fold into the commit before, joining the two messages.
    Squash,
    /// Fold into the commit before, keeping only that one's message.
    Fixup,
    /// Leave the commit out.
    Drop,
}

/// One line of the plan, in the order it must be replayed (the oldest first).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    pub action: StepAction,
    pub oid: String,
    pub message: Option<String>,
}

/// The commits between `onto` and HEAD, the oldest first: the ones an interactive rebase onto `onto` replays.
/// Merge commits are not listed (a rebase without `--rebase-merges` flattens them).
pub fn rebase_plan(program: &str, repo: &Path, onto: &str) -> Result<Vec<PlanCommit>, GitError> {
    if !has_head(program, repo)? {
        return Err(refused("err.history.noCommits", ""));
    }
    check_target(program, repo, onto)?;
    let range = format!("{onto}..HEAD");
    let out = run_git(
        program,
        Some(repo),
        &[
            "log",
            "--reverse",
            "--no-merges",
            "-z",
            "--format=%H%x1f%B",
            &range,
            "--",
        ],
    )?;
    Ok(text(&out.stdout)
        .split('\0')
        .filter_map(|record| record.trim_start_matches('\n').split_once('\u{1f}'))
        .map(|(oid, message)| PlanCommit {
            oid: oid.to_string(),
            subject: message.lines().next().unwrap_or("").to_string(),
            message: message.trim().to_string(),
        })
        .collect())
}

/// Where the plan and the new messages wait while the rebase runs (it can stop and go on later).
fn work_dir(program: &str, repo: &Path) -> Result<PathBuf, GitError> {
    let out = run_git(
        program,
        Some(repo),
        &["rev-parse", "--git-path", "nurgit-rebase"],
    )?;
    let p = PathBuf::from(text(&out.stdout).trim());
    Ok(if p.is_absolute() { p } else { repo.join(p) })
}

/// Removes what `rebase_interactive` left, once the rebase is over.
pub(crate) fn forget_plan(program: &str, repo: &Path) {
    if crate::merge::operation(program, repo)
        .ok()
        .flatten()
        .is_some()
    {
        return;
    }
    if let Ok(dir) = work_dir(program, repo) {
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// A path as the shell of git takes it inside single quotes (`/` as separator, no quote inside).
fn shell_path(path: &Path) -> Result<String, GitError> {
    let s = path.to_string_lossy().replace('\\', "/");
    if s.contains('\'') || s.contains('\n') {
        return Err(refused("err.rebase.path", s));
    }
    Ok(s)
}

fn io(e: std::io::Error) -> GitError {
    GitError::Failed {
        code: None,
        stderr: e.to_string(),
    }
}

fn is_fold(action: StepAction) -> bool {
    matches!(action, StepAction::Squash | StepAction::Fixup)
}

/// Checks the steps against the commits that would be replayed: the same ones, each once, nothing else.
fn check_steps(plan: &[PlanCommit], steps: &[Step]) -> Result<(), GitError> {
    let mut seen = std::collections::HashSet::new();
    for step in steps {
        check_oid(&step.oid)?;
        if !seen.insert(step.oid.as_str()) || !plan.iter().any(|c| c.oid == step.oid) {
            return Err(refused("err.rebase.planChanged", ""));
        }
    }
    if seen.len() != plan.len() {
        return Err(refused("err.rebase.planChanged", ""));
    }
    let kept: Vec<&Step> = steps
        .iter()
        .filter(|s| s.action != StepAction::Drop)
        .collect();
    match kept.first() {
        None => return Err(refused("err.rebase.empty", "")),
        Some(first) if is_fold(first.action) => {
            return Err(refused("err.rebase.firstFold", first.oid.clone()))
        }
        _ => {}
    }
    for step in &kept {
        if step.action == StepAction::Reword
            && step.message.as_deref().is_none_or(|m| m.trim().is_empty())
        {
            return Err(refused("err.rebase.emptyMessage", step.oid.clone()));
        }
    }
    Ok(())
}

/// The todo file: one line per commit; a new message is an `exec` after the commit (and after the commits
/// folded into it, which would otherwise take it back).
fn todo(steps: &[Step], dir: &Path) -> Result<String, GitError> {
    let kept: Vec<&Step> = steps
        .iter()
        .filter(|s| s.action != StepAction::Drop)
        .collect();
    let mut out = String::new();
    let mut reworded: Option<PathBuf> = None;
    for (i, step) in kept.iter().enumerate() {
        let verb = match step.action {
            StepAction::Pick | StepAction::Reword => "pick",
            StepAction::Squash => "squash",
            StepAction::Fixup => "fixup",
            StepAction::Drop => continue,
        };
        out.push_str(&format!("{verb} {}\n", step.oid));
        if step.action == StepAction::Reword {
            let file = dir.join(format!("message-{i}.txt"));
            std::fs::write(&file, step.message.as_deref().unwrap_or("").trim()).map_err(io)?;
            reworded = Some(file);
        }
        let group_ends = kept.get(i + 1).is_none_or(|next| !is_fold(next.action));
        if group_ends {
            if let Some(file) = reworded.take() {
                out.push_str(&format!(
                    "exec git commit --amend --allow-empty --quiet -F '{}'\n",
                    shell_path(&file)?
                ));
            }
        }
    }
    Ok(out)
}

/// Replays the commits between `onto` and HEAD as the steps say. `steps` holds exactly the commits of
/// `rebase_plan(onto)`, in the new order, each with its action.
pub fn rebase_interactive(
    program: &str,
    repo: &Path,
    onto: &str,
    steps: &[Step],
) -> Result<Outcome, GitError> {
    refuse_if_busy(program, repo)?;
    if run_git(program, Some(repo), &["symbolic-ref", "-q", "HEAD"]).is_err() {
        return Err(refused("err.rebase.detached", ""));
    }
    let plan = rebase_plan(program, repo, onto)?;
    check_steps(&plan, steps)?;
    let dir = work_dir(program, repo)?;
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(io)?;
    let todo_file = dir.join("todo.txt");
    std::fs::write(&todo_file, todo(steps, &dir)?).map_err(io)?;
    let editor = format!("cp '{}'", shell_path(&todo_file)?);
    let env = [("GIT_SEQUENCE_EDITOR".to_string(), editor)];
    match run_no_editor(program, repo, &["rebase", "-i", onto], &env, None) {
        Ok(_) => {
            forget_plan(program, repo);
            Ok(Outcome::Done)
        }
        Err(GitError::Failed { code, stderr }) => {
            if stopped_on_conflicts(program, repo)? {
                Ok(Outcome::Conflicts)
            } else {
                forget_plan(program, repo);
                Err(GitError::Failed { code, stderr })
            }
        }
        Err(e) => {
            forget_plan(program, repo);
            Err(e)
        }
    }
}

#[cfg(test)]
mod tests;
