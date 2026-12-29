//! Submodules: the repositories inside this one, each kept at a commit that this repository records.
//!
//! The list comes from `.gitmodules` and from the index (the commit recorded); what is checked out comes from the
//! submodule itself. Nothing is downloaded unless it is asked for: opening a repository does not contact the servers that
//! its `.gitmodules` names.

use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};

use serde::Serialize;

use crate::file_diff::FileDiff;
use crate::pathbytes::{encode, spec, to_os};
use crate::redact::mask_credentials;
use crate::remote::{check_url, Net};
use crate::runner::{refused, run_git, run_git_with, text, GitError};

/// The mode of a submodule in a tree and in the index.
const GITLINK: &[u8] = b"160000";

/// The most commits listed in the difference of a submodule.
pub const MAX_SUBMODULE_COMMITS: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SubmoduleState {
    /// The folder is empty: its repository was never downloaded.
    Missing,
    /// It is at the commit recorded.
    Current,
    /// It is at another commit than the one recorded.
    Moved,
    /// The two sides of a merge record different commits.
    Conflict,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Submodule {
    pub name: String,
    pub path: String,
    /// The address in `.gitmodules`, without its secrets.
    pub url: String,
    /// The branch that "update to the latest" follows, when `.gitmodules` says one.
    pub branch: Option<String>,
    /// The commit this repository records (in the index).
    pub recorded: Option<String>,
    /// The commit checked out in it.
    pub head: Option<String>,
    pub state: SubmoduleState,
}

/// A commit that a change of a submodule brings in, or takes away.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SubmoduleCommit {
    pub oid: String,
    pub subject: String,
    /// It is in the new side and not in the old one (else the other way round).
    pub added: bool,
}

fn folder(repo: &Path, path: &str) -> PathBuf {
    repo.join(to_os(path))
}

/// The commit checked out in the submodule; `None` if it was not downloaded. Without a `.git` of its own, git would answer for
/// the repository around it.
fn head_of(program: &str, repo: &Path, path: &str) -> Option<String> {
    let dir = folder(repo, path);
    if !dir.join(".git").exists() {
        return None;
    }
    run_git(
        program,
        Some(&dir),
        &["rev-parse", "-q", "--verify", "HEAD"],
    )
    .ok()
    .map(|o| text(&o.stdout).trim().to_string())
}

/// The entries of the index for the submodules at `paths`: path, commit, and whether it is in conflict.
fn recorded(
    program: &str,
    repo: &Path,
    paths: &[&str],
) -> Result<Vec<(String, String, bool)>, GitError> {
    let mut args: Vec<OsString> = ["--literal-pathspecs", "ls-files", "-s", "-z", "--"]
        .iter()
        .map(OsString::from)
        .collect();
    args.extend(paths.iter().map(|p| to_os(p)));
    let out = run_git(program, Some(repo), &args)?;
    let mut found: Vec<(String, String, bool)> = Vec::new();
    // "<mode> <oid> <stage>\t<path>\0"
    for line in out.stdout.split(|b| *b == 0) {
        let Some(tab) = line.iter().position(|b| *b == b'\t') else {
            continue;
        };
        let meta: Vec<&[u8]> = line[..tab].split(|b| *b == b' ').collect();
        let [mode, oid, stage] = meta[..] else {
            continue;
        };
        if mode != GITLINK {
            continue;
        }
        let path = encode(&line[tab + 1..]);
        if !found.iter().any(|(p, _, _)| *p == path) {
            found.push((path, text(oid), stage != b"0"));
        }
    }
    Ok(found)
}

/// The submodules, by path. Those of `.gitmodules` that are not in the index (or are plain folders there) are left out.
pub fn list_submodules(program: &str, repo: &Path) -> Result<Vec<Submodule>, GitError> {
    if !repo.join(".gitmodules").is_file() {
        return Ok(Vec::new());
    }
    let out = match run_git(
        program,
        Some(repo),
        &[
            "config",
            "-z",
            "-f",
            ".gitmodules",
            "--get-regexp",
            r"^submodule\..*\.(path|url|branch)$",
        ],
    ) {
        Ok(o) => o,
        Err(GitError::Failed { code: Some(1), .. }) => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let mut modules: Vec<Submodule> = Vec::new();
    // "submodule.<name>.<key>\n<value>\0"
    for entry in out.stdout.split(|b| *b == 0) {
        let Some(end) = entry.iter().position(|b| *b == b'\n') else {
            continue;
        };
        let (key, value) = (text(&entry[..end]), &entry[end + 1..]);
        let Some((name, kind)) = key
            .strip_prefix("submodule.")
            .and_then(|rest| rest.rsplit_once('.'))
        else {
            continue;
        };
        let at = modules
            .iter()
            .position(|m| m.name == name)
            .unwrap_or_else(|| {
                modules.push(Submodule {
                    name: name.to_string(),
                    path: String::new(),
                    url: String::new(),
                    branch: None,
                    recorded: None,
                    head: None,
                    state: SubmoduleState::Missing,
                });
                modules.len() - 1
            });
        match kind {
            "path" => modules[at].path = encode(value),
            "url" => modules[at].url = mask_credentials(&text(value)),
            _ => modules[at].branch = Some(text(value)),
        }
    }
    modules.retain(|m| !m.path.is_empty());
    if modules.is_empty() {
        return Ok(modules);
    }
    let paths: Vec<&str> = modules.iter().map(|m| m.path.as_str()).collect();
    let index = recorded(program, repo, &paths)?;
    modules.retain_mut(|m| {
        let Some((_, oid, conflict)) = index.iter().find(|(p, _, _)| *p == m.path) else {
            return false;
        };
        m.head = head_of(program, repo, &m.path);
        m.state = match &m.head {
            _ if *conflict => SubmoduleState::Conflict,
            None => SubmoduleState::Missing,
            Some(head) if head == oid => SubmoduleState::Current,
            Some(_) => SubmoduleState::Moved,
        };
        m.recorded = Some(oid.clone());
        true
    });
    modules.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(modules)
}

/// The submodule at `path`: what the window asks for must be one of the list.
fn find(program: &str, repo: &Path, path: &str) -> Result<Submodule, GitError> {
    list_submodules(program, repo)?
        .into_iter()
        .find(|m| m.path == path)
        .ok_or_else(|| refused("err.submodule.unknown", path))
}

/// The failures of git that need an explanation of their own.
fn explain(e: GitError) -> GitError {
    match e {
        GitError::Failed { ref stderr, .. } if stderr.contains("transport 'file' not allowed") => {
            refused("err.submodule.localAddress", "")
        }
        // The commit recorded was never pushed (or it was removed from the server).
        GitError::Failed { ref stderr, .. }
            if stderr.contains("did not contain") || stderr.contains("not our ref") =>
        {
            refused("err.submodule.commitNotOnServer", "")
        }
        other => other,
    }
}

fn run_submodule(
    program: &str,
    dir: &Path,
    args: &[&str],
    path: Option<&str>,
    net: &Net,
) -> Result<(), GitError> {
    let mut all: Vec<OsString> = ["--literal-pathspecs", "submodule"]
        .iter()
        .chain(args)
        .map(OsString::from)
        .collect();
    all.push("--".into());
    all.extend(path.map(to_os));
    run_git_with(program, Some(dir), &all, net.cancel.as_ref(), &net.env)
        .map(|_| ())
        .map_err(explain)
}

/// Downloads the submodule at `path` (all of them with `None`) if needed and checks out the commit recorded, and the same for the
/// submodules inside it. **A submodule at another commit leaves it**: the UI asks first.
pub fn update_submodules(
    program: &str,
    repo: &Path,
    path: Option<&str>,
    net: &Net,
) -> Result<(), GitError> {
    if let Some(p) = path {
        find(program, repo, p)?;
    }
    run_submodule(
        program,
        repo,
        &["update", "--init", "--recursive"],
        path,
        net,
    )
}

/// Takes the submodule to the last commit of its branch on the server. The change is then there to be staged. The submodules inside
/// it go to the commits that the new version records.
pub fn advance_submodule(
    program: &str,
    repo: &Path,
    path: &str,
    net: &Net,
) -> Result<(), GitError> {
    find(program, repo, path)?;
    run_submodule(
        program,
        repo,
        &["update", "--init", "--remote"],
        Some(path),
        net,
    )?;
    let dir = folder(repo, path);
    if dir.join(".gitmodules").is_file() {
        run_submodule(
            program,
            &dir,
            &["update", "--init", "--recursive"],
            None,
            net,
        )?;
    }
    Ok(())
}

/// Copies the address in `.gitmodules` to the configuration of the submodule: after the address changed.
pub fn sync_submodule(program: &str, repo: &Path, path: &str) -> Result<(), GitError> {
    find(program, repo, path)?;
    run_submodule(
        program,
        repo,
        &["sync", "--recursive"],
        Some(path),
        &Net::default(),
    )
}

/// Adds the repository at `url` as a submodule in the new folder `path`; the result is staged.
pub fn add_submodule(
    program: &str,
    repo: &Path,
    url: &str,
    path: &str,
    net: &Net,
) -> Result<(), GitError> {
    let (url, path) = (url.trim(), path.trim());
    check_url(url)?;
    // An "ext::" address runs any command: never from an address typed or pasted in a window.
    if url.starts_with("ext::") {
        return Err(refused("err.remote.badUrl", url));
    }
    let inside = !path.is_empty()
        && !path.starts_with('-')
        && Path::new(path)
            .components()
            .all(|c| matches!(c, Component::Normal(_)));
    if !inside {
        return Err(refused("err.submodule.path", path));
    }
    run_git_with(
        program,
        Some(repo),
        &["submodule", "add", "--", url, path],
        net.cancel.as_ref(),
        &net.env,
    )
    .map(|_| ())
    .map_err(explain)
}

/// Removes the submodule: its folder and its entry in `.gitmodules` (staged). git refuses if there are changes in it or if it is not at
/// the commit recorded. Its history stays in `.git/modules`, so commits that were not pushed are not lost.
pub fn remove_submodule(program: &str, repo: &Path, path: &str) -> Result<(), GitError> {
    let module = find(program, repo, path)?;
    let args: Vec<OsString> = ["--literal-pathspecs", "rm", "-q", "--"]
        .iter()
        .map(OsString::from)
        .chain([to_os(path)])
        .collect();
    run_git(program, Some(repo), &args)?;
    // What `git submodule init` wrote; it is not there if the submodule was never downloaded.
    match run_git(
        program,
        Some(repo),
        &[
            "config",
            "--local",
            "--remove-section",
            &format!("submodule.{}", module.name),
        ],
    ) {
        Ok(_) | Err(GitError::Failed { .. }) => Ok(()),
        Err(e) => Err(e),
    }
}

/// The commit of the submodule at `path` in the tree of `commit`; `None` if there is no submodule there.
fn in_tree(
    program: &str,
    repo: &Path,
    commit: &str,
    path: &str,
) -> Result<Option<String>, GitError> {
    let out = match run_git(
        program,
        Some(repo),
        &[
            OsString::from("ls-tree"),
            "-z".into(),
            commit.into(),
            spec(":(top,literal)", path),
        ],
    ) {
        Ok(o) => o,
        // A repository without commits has no `HEAD`.
        Err(GitError::Failed { .. }) => return Ok(None),
        Err(e) => return Err(e),
    };
    // "<mode> <type> <oid>\t<path>\0"
    let line = text(&out.stdout);
    let mut words = line.split(['\t', ' ']);
    Ok(match (words.next(), words.next(), words.next()) {
        (Some("160000"), _, Some(oid)) => Some(oid.to_string()),
        _ => None,
    })
}

/// The change of a submodule from a commit to another, with the commits between them when the submodule has them.
fn change(
    program: &str,
    repo: &Path,
    path: &str,
    from: Option<String>,
    to: Option<String>,
    dirty: bool,
) -> FileDiff {
    let dir = folder(repo, path);
    let mut commits = Vec::new();
    let mut listed = false;
    if let (Some(a), Some(b), true) = (&from, &to, dir.join(".git").exists()) {
        let count = format!("-{}", MAX_SUBMODULE_COMMITS + 1);
        let range = format!("{a}...{b}");
        let args = [
            "log",
            "-z",
            "--left-right",
            "--format=%m%H %s",
            &count,
            &range,
            "--",
        ];
        if let Ok(out) = run_git(program, Some(&dir), &args) {
            listed = true;
            for line in text(&out.stdout).split('\0') {
                let (Some(side), Some((oid, subject))) = (
                    line.chars().next(),
                    line.get(1..).and_then(|l| l.split_once(' ')),
                ) else {
                    continue;
                };
                commits.push(SubmoduleCommit {
                    oid: oid.to_string(),
                    subject: subject.to_string(),
                    added: side == '>',
                });
            }
        }
    }
    let more = commits.len() > MAX_SUBMODULE_COMMITS;
    commits.truncate(MAX_SUBMODULE_COMMITS);
    FileDiff::Submodule {
        from,
        to,
        commits,
        more,
        listed,
        dirty,
    }
}

/// The change of a submodule as the status shows it: `HEAD` and the index (`staged`), or the index and what is checked out.
pub(crate) fn status_change(
    program: &str,
    repo: &Path,
    path: &str,
    staged: bool,
) -> Result<FileDiff, GitError> {
    let index = recorded(program, repo, &[path])?
        .into_iter()
        .find(|(p, _, _)| p == path)
        .map(|(_, oid, _)| oid);
    if staged {
        let head = in_tree(program, repo, "HEAD", path)?;
        return Ok(change(program, repo, path, head, index, false));
    }
    let head = head_of(program, repo, path);
    let dirty = head.is_some()
        && !run_git(
            program,
            Some(&folder(repo, path)),
            &["status", "--porcelain", "-z"],
        )?
        .stdout
        .is_empty();
    Ok(change(program, repo, path, index, head, dirty))
}

/// The change of a submodule between two commits (`from` is `None` for a first commit); `None` if `path` is not one in either.
pub(crate) fn tree_change(
    program: &str,
    repo: &Path,
    from: Option<&str>,
    to: &str,
    path: &str,
    orig_path: Option<&str>,
) -> Result<Option<FileDiff>, GitError> {
    let old = match from {
        Some(commit) => in_tree(program, repo, commit, orig_path.unwrap_or(path))?,
        None => None,
    };
    let new = in_tree(program, repo, to, path)?;
    if old.is_none() && new.is_none() {
        return Ok(None);
    }
    Ok(Some(change(program, repo, path, old, new, false)))
}

#[cfg(test)]
mod tests;
