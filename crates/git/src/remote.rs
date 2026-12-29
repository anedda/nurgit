//! Remotes and the operations that talk to them: fetch, pull, push, deleting a branch or a tag on the server.
//!
//! The operations that use the network take a `Net`: a token to stop them and the environment that makes git ask
//! for passwords through NurGit (see `nurgit-askpass`) instead of a terminal that does not exist.
//!
//! Pull only fast-forwards: a merge or a rebase can stop on conflicts, and those are resolved in the merge view (M6).

use std::path::Path;

use serde::Serialize;

use crate::merge::{
    refuse_if_busy, run_no_editor, stopped_on_conflicts, undo_squash, Outcome, PullMode,
};
use crate::redact::mask_credentials;
use crate::refs::{check_branch_name, check_tag_name};
use crate::runner::{refused, run_git, run_git_with, text, CancelToken, GitError};
use crate::stage::has_head;

/// How to reach the network: what stops the operation and what the git process needs in its environment.
#[derive(Debug, Clone, Default)]
pub struct Net {
    pub cancel: Option<CancelToken>,
    pub env: Vec<(String, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Remote {
    pub name: String,
    pub url: String,
    /// Set only when pushing goes somewhere else than fetching.
    pub push_url: Option<String>,
}

fn run_net(program: &str, repo: &Path, args: &[&str], net: &Net) -> Result<(), GitError> {
    run_git_with(program, Some(repo), args, net.cancel.as_ref(), &net.env).map(|_| ())
}

/// The remotes with their addresses.
pub fn list_remotes(program: &str, repo: &Path) -> Result<Vec<Remote>, GitError> {
    // `-z`: "key\nvalue\0", so an address with odd characters is read exactly.
    let out = match run_git(
        program,
        Some(repo),
        &[
            "config",
            "-z",
            "--get-regexp",
            r"^remote\..*\.(url|pushurl)$",
        ],
    ) {
        Ok(o) => o,
        Err(GitError::Failed { code: Some(1), .. }) => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let mut remotes: Vec<Remote> = Vec::new();
    for entry in text(&out.stdout).split('\0').filter(|e| !e.is_empty()) {
        let Some((key, value)) = entry.split_once('\n') else {
            continue;
        };
        let Some(rest) = key.strip_prefix("remote.") else {
            continue;
        };
        let Some((name, kind)) = rest.rsplit_once('.') else {
            continue;
        };
        let at = match remotes.iter().position(|r| r.name == name) {
            Some(i) => i,
            None => {
                remotes.push(Remote {
                    name: name.to_string(),
                    url: String::new(),
                    push_url: None,
                });
                remotes.len() - 1
            }
        };
        // The secret of an address is for git; the lists and the screens never show it.
        if kind == "pushurl" {
            remotes[at].push_url = Some(mask_credentials(value));
        } else if remotes[at].url.is_empty() {
            remotes[at].url = mask_credentials(value);
        }
    }
    remotes.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(remotes)
}

fn check_remote_name(program: &str, repo: &Path, name: &str) -> Result<(), GitError> {
    if name.is_empty() || name.starts_with('-') || name.contains('/') {
        return Err(refused("err.ref.invalidName", name));
    }
    match run_git(
        program,
        Some(repo),
        &["check-ref-format", &format!("refs/remotes/{name}/x")],
    ) {
        Ok(_) => Ok(()),
        Err(GitError::Failed { .. }) => Err(refused("err.ref.invalidName", name)),
        Err(e) => Err(e),
    }
}

pub(crate) fn check_url(url: &str) -> Result<(), GitError> {
    if url.trim().is_empty() || url.starts_with('-') || url.contains(['\n', '\r', '\0']) {
        return Err(refused(
            "err.remote.badUrl",
            url.chars().take(80).collect::<String>(),
        ));
    }
    Ok(())
}

fn remote_exists(program: &str, repo: &Path, name: &str) -> Result<bool, GitError> {
    Ok(list_remotes(program, repo)?.iter().any(|r| r.name == name))
}

pub fn add_remote(program: &str, repo: &Path, name: &str, url: &str) -> Result<(), GitError> {
    check_remote_name(program, repo, name)?;
    check_url(url)?;
    if remote_exists(program, repo, name)? {
        return Err(refused("err.remote.exists", name));
    }
    run_git(
        program,
        Some(repo),
        &["remote", "add", "--", name, url.trim()],
    )
    .map(|_| ())
}

/// Removes a remote and its remote-tracking branches (the branches on the server are not touched).
pub fn remove_remote(program: &str, repo: &Path, name: &str) -> Result<(), GitError> {
    check_remote_name(program, repo, name)?;
    if !remote_exists(program, repo, name)? {
        return Err(refused("err.remote.missing", name));
    }
    run_git(program, Some(repo), &["remote", "remove", "--", name]).map(|_| ())
}

pub fn rename_remote(program: &str, repo: &Path, old: &str, new: &str) -> Result<(), GitError> {
    check_remote_name(program, repo, old)?;
    check_remote_name(program, repo, new)?;
    if !remote_exists(program, repo, old)? {
        return Err(refused("err.remote.missing", old));
    }
    if remote_exists(program, repo, new)? {
        return Err(refused("err.remote.exists", new));
    }
    run_git(program, Some(repo), &["remote", "rename", "--", old, new]).map(|_| ())
}

pub fn set_remote_url(program: &str, repo: &Path, name: &str, url: &str) -> Result<(), GitError> {
    check_remote_name(program, repo, name)?;
    check_url(url)?;
    if !remote_exists(program, repo, name)? {
        return Err(refused("err.remote.missing", name));
    }
    run_git(
        program,
        Some(repo),
        &["remote", "set-url", "--", name, url.trim()],
    )
    .map(|_| ())
}

fn current_branch(program: &str, repo: &Path) -> Result<Option<String>, GitError> {
    match run_git(
        program,
        Some(repo),
        &["symbolic-ref", "-q", "--short", "HEAD"],
    ) {
        Ok(o) => Ok(Some(text(&o.stdout).trim().to_string())),
        Err(GitError::Failed { code: Some(1), .. }) => Ok(None),
        Err(e) => Err(e),
    }
}

fn config_value(program: &str, repo: &Path, key: &str) -> Result<Option<String>, GitError> {
    match run_git(program, Some(repo), &["config", "--get", key]) {
        Ok(o) => Ok(Some(text(&o.stdout).trim().to_string()).filter(|v| !v.is_empty())),
        Err(GitError::Failed { code: Some(1), .. }) => Ok(None),
        Err(e) => Err(e),
    }
}

/// Fetches one remote, or all of them, and forgets the remote-tracking branches that are gone from the server.
pub fn fetch(program: &str, repo: &Path, remote: Option<&str>, net: &Net) -> Result<(), GitError> {
    let remotes = list_remotes(program, repo)?;
    if remotes.is_empty() {
        return Err(refused("err.remote.none", ""));
    }
    match remote {
        Some(name) => {
            if !remotes.iter().any(|r| r.name == name) {
                return Err(refused("err.remote.missing", name));
            }
            run_net(
                program,
                repo,
                &["fetch", "--progress", "--prune", "--", name],
                net,
            )
        }
        None => run_net(
            program,
            repo,
            &["fetch", "--progress", "--prune", "--all"],
            net,
        ),
    }
}

/// Brings in the commits of the upstream of the current branch. `FastForwardOnly` refuses when the history diverged;
/// `Merge` and `Rebase` can stop on conflicts (`Outcome::Conflicts`): see `merge::operation`.
pub fn pull(program: &str, repo: &Path, mode: PullMode, net: &Net) -> Result<Outcome, GitError> {
    refuse_if_busy(program, repo)?;
    let Some(branch) = current_branch(program, repo)? else {
        return Err(refused("err.pull.detached", ""));
    };
    if !has_head(program, repo)?
        || config_value(program, repo, &format!("branch.{branch}.remote"))?.is_none()
    {
        return Err(refused("err.pull.noUpstream", branch));
    }
    let args: &[&str] = match mode {
        PullMode::FastForwardOnly => &["pull", "--progress", "--ff-only"],
        PullMode::Merge => &["pull", "--progress", "--no-rebase", "--no-edit"],
        PullMode::Rebase => &["pull", "--progress", "--rebase"],
        PullMode::Squash => &["pull", "--progress", "--no-rebase", "--squash"],
    };
    match run_no_editor(program, repo, args, &net.env, net.cancel.as_ref()) {
        Ok(out) => Ok(
            if text(&out).contains("Already up to date") || text(&out).contains("is up to date") {
                Outcome::UpToDate
            } else {
                Outcome::Done
            },
        ),
        Err(GitError::Failed { code, stderr }) => {
            if stopped_on_conflicts(program, repo)? {
                Ok(Outcome::Conflicts)
            } else if mode == PullMode::Squash {
                Err(undo_squash(program, repo, &branch, code, stderr)?)
            } else if stderr.contains("Not possible to fast-forward")
                || stderr.contains("diverging")
            {
                Err(refused("err.pull.diverged", branch))
            } else {
                Err(GitError::Failed { code, stderr })
            }
        }
        Err(e) => Err(e),
    }
}

/// The remote a branch should go to: its own, or `origin`, or the only one there is.
fn default_remote(program: &str, repo: &Path, branch: &str) -> Result<String, GitError> {
    if let Some(r) = config_value(program, repo, &format!("branch.{branch}.remote"))? {
        return Ok(r);
    }
    let remotes = list_remotes(program, repo)?;
    if remotes.iter().any(|r| r.name == "origin") {
        return Ok("origin".to_string());
    }
    match remotes.as_slice() {
        [only] => Ok(only.name.clone()),
        [] => Err(refused("err.remote.none", "")),
        _ => Err(refused("err.remote.choose", branch)),
    }
}

/// Pushes the current branch. A branch with no upstream gets one (`push -u`). With `force` the push is a
/// `--force-with-lease`: it overwrites the server only if nobody pushed since the last fetch.
pub fn push(
    program: &str,
    repo: &Path,
    remote: Option<&str>,
    force: bool,
    net: &Net,
) -> Result<(), GitError> {
    let Some(branch) = current_branch(program, repo)? else {
        return Err(refused("err.push.detached", ""));
    };
    if !has_head(program, repo)? {
        return Err(refused("err.history.noCommits", ""));
    }
    let remote = match remote {
        Some(r) => {
            if !remote_exists(program, repo, r)? {
                return Err(refused("err.remote.missing", r));
            }
            r.to_string()
        }
        None => default_remote(program, repo, &branch)?,
    };
    let has_upstream = config_value(program, repo, &format!("branch.{branch}.remote"))?.is_some();
    let mut args: Vec<&str> = vec!["push", "--progress"];
    if force {
        args.push("--force-with-lease");
    }
    if !has_upstream {
        args.push("-u");
    }
    args.extend(["--", &remote, &branch]);
    match run_net(program, repo, &args, net) {
        Err(GitError::Failed { stderr, .. })
            if stderr.contains("[rejected]")
                || stderr.contains("non-fast-forward")
                || stderr.contains("fetch first")
                || stderr.contains("stale info") =>
        {
            Err(refused("err.push.rejected", branch))
        }
        other => other,
    }
}

/// Pushes any local branch to the branch `target` of `remote`, which is made if it is not there. With `follow` the branch follows it
/// from now on. Never forced: a server with other commits refuses it.
pub fn push_to(
    program: &str,
    repo: &Path,
    branch: &str,
    remote: &str,
    target: &str,
    follow: bool,
    net: &Net,
) -> Result<(), GitError> {
    check_branch_name(program, repo, branch)?;
    check_branch_name(program, repo, target)?;
    if !remote_exists(program, repo, remote)? {
        return Err(refused("err.remote.missing", remote));
    }
    let local = format!("refs/heads/{branch}");
    if run_git(
        program,
        Some(repo),
        &["rev-parse", "--verify", "-q", &local],
    )
    .is_err()
    {
        return Err(refused("err.branch.missing", branch));
    }
    let refspec = format!("{local}:refs/heads/{target}");
    let mut args = vec!["push", "--progress"];
    if follow {
        args.push("-u");
    }
    args.extend(["--", remote, &refspec]);
    match run_net(program, repo, &args, net) {
        Err(GitError::Failed { stderr, .. }) if stderr.contains("[rejected]") => Err(refused(
            "err.push.targetRejected",
            format!("{remote}/{target}"),
        )),
        other => other,
    }
}

/// Where [`push`] sends the current branch (`origin/main`) when it follows a branch; `None` when that is not known: it follows
/// nothing (or a local branch), or the configuration of the remote has rules of its own.
pub fn push_target(program: &str, repo: &Path) -> Result<Option<String>, GitError> {
    let Some(branch) = current_branch(program, repo)? else {
        return Ok(None);
    };
    let Some(remote) = config_value(program, repo, &format!("branch.{branch}.remote"))? else {
        return Ok(None);
    };
    if remote == "." || config_value(program, repo, &format!("remote.{remote}.push"))?.is_some() {
        return Ok(None);
    }
    // `git push <remote> <branch>` goes to the branch of the same name, unless this setting says to the one it follows.
    let follows = matches!(
        config_value(program, repo, "push.default")?.as_deref(),
        Some("upstream" | "tracking")
    );
    let merge = config_value(program, repo, &format!("branch.{branch}.merge"))?;
    let target = match merge.as_deref().and_then(|m| m.strip_prefix("refs/heads/")) {
        Some(name) if follows => name.to_string(),
        _ => branch,
    };
    Ok(Some(format!("{remote}/{target}")))
}

/// Makes a local branch follow a remote branch (`upstream` is `origin/main`), or stops it from following one (`None`).
/// Only a remote branch that exists here can be followed (a fetch brings the ones that are new).
pub fn set_upstream(
    program: &str,
    repo: &Path,
    branch: &str,
    upstream: Option<&str>,
) -> Result<(), GitError> {
    check_branch_name(program, repo, branch)?;
    let exists =
        |full: &str| run_git(program, Some(repo), &["rev-parse", "--verify", "-q", full]).is_ok();
    if !exists(&format!("refs/heads/{branch}")) {
        return Err(refused("err.branch.missing", branch));
    }
    match upstream {
        Some(up) => {
            // `origin/HEAD` is a pointer to a branch, not a branch; a name that starts with `-` is never one.
            if up.starts_with('-')
                || up.ends_with("/HEAD")
                || !exists(&format!("refs/remotes/{up}"))
            {
                return Err(refused("err.upstream.notRemote", up));
            }
            run_git(
                program,
                Some(repo),
                &["branch", &format!("--set-upstream-to={up}"), "--", branch],
            )
            .map(|_| ())
        }
        None => {
            if config_value(program, repo, &format!("branch.{branch}.remote"))?.is_none() {
                return Err(refused("err.upstream.none", branch));
            }
            run_git(
                program,
                Some(repo),
                &["branch", "--unset-upstream", "--", branch],
            )
            .map(|_| ())
        }
    }
}

/// Deletes a branch on the server (`name` is the branch, without the remote).
pub fn delete_remote_branch(
    program: &str,
    repo: &Path,
    remote: &str,
    name: &str,
    net: &Net,
) -> Result<(), GitError> {
    check_branch_name(program, repo, name)?;
    if !remote_exists(program, repo, remote)? {
        return Err(refused("err.remote.missing", remote));
    }
    run_net(
        program,
        repo,
        &["push", "--delete", "--", remote, name],
        net,
    )
}

/// Pushes a tag to a remote (`refs/tags/<name>`). A tag that is already there on another commit is refused, never
/// overwritten: to move it, delete it on the server first.
pub fn push_tag(
    program: &str,
    repo: &Path,
    remote: &str,
    name: &str,
    net: &Net,
) -> Result<(), GitError> {
    check_tag_name(program, repo, name)?;
    if !remote_exists(program, repo, remote)? {
        return Err(refused("err.remote.missing", remote));
    }
    let full = format!("refs/tags/{name}");
    // The tag has to exist here: `git push remote refs/tags/x` would fail with a message about a refspec otherwise.
    if run_git(program, Some(repo), &["rev-parse", "--verify", "-q", &full]).is_err() {
        return Err(refused("err.tag.missing", name));
    }
    match run_net(
        program,
        repo,
        &["push", "--progress", "--", remote, &full],
        net,
    ) {
        Err(GitError::Failed { stderr, .. })
            if stderr.contains("[rejected]") || stderr.contains("already exists") =>
        {
            Err(refused("err.push.tagExists", name))
        }
        other => other,
    }
}

/// Deletes a tag on the server.
pub fn delete_remote_tag(
    program: &str,
    repo: &Path,
    remote: &str,
    name: &str,
    net: &Net,
) -> Result<(), GitError> {
    check_tag_name(program, repo, name)?;
    if !remote_exists(program, repo, remote)? {
        return Err(refused("err.remote.missing", remote));
    }
    let full = format!("refs/tags/{name}");
    run_net(
        program,
        repo,
        &["push", "--delete", "--", remote, &full],
        net,
    )
}

#[cfg(test)]
mod tests;
