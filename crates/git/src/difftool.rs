//! Opening the diff of one file in an external program, through `git difftool`: the tools git knows
//! (`meld`, `kdiff3`, `vimdiff`…) and the ones the person configured (`difftool.<name>.cmd`).

use std::ffi::OsString;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use crate::history::{check_oid, empty_tree, first_parent};
use crate::pathbytes::to_os;
use crate::runner::GitError;

/// What is compared in the tool.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiffTarget {
    /// The file of the working tree against the index.
    Unstaged,
    /// The index against the last commit.
    Staged,
    /// The file as the commit changed it, against its first parent.
    Commit(String),
}

/// How long a tool that quits at once is waited for: a wrong name or a missing program is told, a window that
/// stays open is not waited for.
const EARLY: Duration = Duration::from_millis(1500);

fn refused(code: &'static str, detail: &str) -> GitError {
    GitError::Refused {
        code,
        detail: detail.chars().take(80).collect(),
    }
}

/// The name of a tool, as `git difftool --tool` takes it: letters, digits and `_ . + -`, not starting with `-`.
fn check_tool(tool: &str) -> Result<(), GitError> {
    let ok = !tool.is_empty()
        && !tool.starts_with('-')
        && tool
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.+-".contains(&b));
    if ok {
        Ok(())
    } else {
        Err(refused("err.difftool.badName", tool))
    }
}

/// The arguments of `git difftool` (without the program).
fn arguments(
    program: &str,
    repo: &Path,
    path: &str,
    target: &DiffTarget,
    tool: Option<&str>,
) -> Result<Vec<OsString>, GitError> {
    let mut args: Vec<OsString> =
        vec!["--literal-pathspecs".into(), "difftool".into(), "-y".into()];
    if let Some(tool) = tool {
        check_tool(tool)?;
        args.push(format!("--tool={tool}").into());
    }
    match target {
        DiffTarget::Unstaged => {}
        DiffTarget::Staged => args.push("--cached".into()),
        DiffTarget::Commit(oid) => {
            check_oid(oid)?;
            // The first commit has no parent: it is compared with the empty tree.
            let before = match first_parent(program, repo, oid)? {
                Some(parent) => parent,
                None => empty_tree(program, repo)?,
            };
            args.push(before.into());
            args.push(oid.into());
        }
    }
    args.push("--".into());
    args.push(to_os(path));
    Ok(args)
}

/// Starts the tool and returns the process.
fn start(
    program: &str,
    repo: &Path,
    path: &str,
    target: &DiffTarget,
    tool: Option<&str>,
) -> Result<std::process::Child, GitError> {
    let args = arguments(program, repo, path, target, tool)?;
    let mut command = Command::new(program);
    // The tool git starts (meld, kdiff3...) must not load the libraries of the AppImage.
    crate::launch::without_appimage_env(&mut command);
    command
        .args(crate::runner::SAFE_CONFIG)
        .args(args)
        .current_dir(repo)
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| GitError::NotFound {
            program: program.to_string(),
        })
}

/// Opens the diff of `path` in the external tool (`None`: the one git is configured with, `diff.tool`). The
/// tool runs on its own: the window does not wait for it to be closed.
pub fn open_difftool(
    program: &str,
    repo: &Path,
    path: &str,
    target: &DiffTarget,
    tool: Option<&str>,
) -> Result<(), GitError> {
    let mut child = start(program, repo, path, target, tool)?;
    let begun = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => return Ok(()),
            Ok(Some(status)) => {
                let mut stderr = String::new();
                if let Some(mut pipe) = child.stderr.take() {
                    use std::io::Read;
                    let _ = pipe.read_to_string(&mut stderr);
                }
                return Err(GitError::Failed {
                    code: status.code(),
                    stderr: stderr.trim().to_string(),
                });
            }
            Ok(None) if begun.elapsed() < EARLY => thread::sleep(Duration::from_millis(25)),
            // Still open: let it run, and collect it when it ends.
            Ok(None) | Err(_) => {
                thread::spawn(move || {
                    let _ = child.wait();
                });
                return Ok(());
            }
        }
    }
}

#[cfg(test)]
mod tests;
