//! Watches a working tree and calls back once per burst of changes.
//!
//! An editor saving a file, a checkout or a build produce dozens of events in a few
//! milliseconds: they are grouped, and the callback runs once the tree has been quiet for a while.
//! Inside `.git` only what changes what the user sees counts (index, HEAD, refs, the files of an
//! operation in progress); everything else there, and every `*.lock`, is noise.
//! Git itself is run with `GIT_OPTIONAL_LOCKS=0`, so our own `status` never wakes the watcher.

use std::path::{Component, Path, PathBuf};
use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};

/// Files directly in `.git` whose change alters the state shown (staging, branch, operations in progress).
const GIT_FILES: &[&str] = &[
    "HEAD",
    "index",
    "packed-refs",
    "MERGE_HEAD",
    "CHERRY_PICK_HEAD",
    "REVERT_HEAD",
    "REBASE_HEAD",
    "ORIG_HEAD",
    "FETCH_HEAD",
    "MERGE_MSG",
];

/// The longest a continuous stream of events can delay the callback.
const MAX_WAIT: Duration = Duration::from_secs(5);

#[derive(Debug)]
pub struct WatchError(pub String);

impl std::fmt::Display for WatchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::error::Error for WatchError {}

/// Does a change to `path` (absolute, inside `root`) deserve a refresh?
pub fn is_relevant(root: &Path, path: &Path) -> bool {
    let Ok(rel) = path.strip_prefix(root) else {
        return false;
    };
    let parts: Vec<&std::ffi::OsStr> = rel
        .components()
        .filter_map(|c| match c {
            Component::Normal(p) => Some(p),
            _ => None,
        })
        .collect();
    if parts
        .last()
        .is_some_and(|n| n.to_string_lossy().ends_with(".lock"))
    {
        return false;
    }
    match parts.iter().position(|p| *p == ".git") {
        None => true,
        Some(i) => git_dir_relevant(&parts[i + 1..]),
    }
}

/// The same question for a path inside the folder of git (`inside`: its parts from there).
fn git_dir_relevant(inside: &[&std::ffi::OsStr]) -> bool {
    let is = |p: &std::ffi::OsStr, name: &str| p.to_string_lossy() == name;
    match inside {
        [] => false,
        [name] => GIT_FILES.contains(&name.to_string_lossy().as_ref()),
        // The repositories of the submodules (`modules/<name>/`, and the name can have slashes): a commit made in one is
        // a change of this repository, too.
        [first, middle @ .., name] if is(first, "modules") => {
            GIT_FILES.contains(&name.to_string_lossy().as_ref())
                || middle.iter().any(|p| is(p, "refs"))
        }
        [first, ..] => is(first, "refs"),
    }
}

/// The folder of git when it is not in `root`: in a submodule (and in a linked working tree) `.git` is a file that says where it is.
fn outer_git_dir(root: &Path) -> Option<PathBuf> {
    let text = std::fs::read_to_string(root.join(".git")).ok()?;
    let dir = text.strip_prefix("gitdir:")?.trim();
    root.join(dir).canonicalize().ok()
}

/// Like [`is_relevant`], for a path in the folder of git `dir`.
fn in_git_dir(dir: &Path, path: &Path) -> bool {
    let Ok(rel) = path.strip_prefix(dir) else {
        return false;
    };
    let parts: Vec<&std::ffi::OsStr> = rel.iter().collect();
    !parts
        .last()
        .is_some_and(|n| n.to_string_lossy().ends_with(".lock"))
        && git_dir_relevant(&parts)
}

fn is_change(kind: &EventKind) -> bool {
    // Reads (`Access`) don't change anything: `git status` itself opens files.
    !matches!(kind, EventKind::Access(_))
}

/// While it lives, `on_change` is called after every burst of changes. Dropping it stops everything.
pub struct RepoWatcher {
    watcher: Option<RecommendedWatcher>,
    thread: Option<JoinHandle<()>>,
}

impl RepoWatcher {
    /// `quiet`: how long the tree must stay still before the callback runs.
    pub fn start(
        root: &Path,
        quiet: Duration,
        on_change: impl Fn() + Send + 'static,
    ) -> Result<Self, WatchError> {
        let root = root.canonicalize().map_err(|e| WatchError(e.to_string()))?;
        let (tx, rx) = mpsc::channel::<Event>();
        let mut watcher = notify::recommended_watcher(move |res: notify::Result<Event>| {
            if let Ok(ev) = res {
                let _ = tx.send(ev);
            }
        })
        .map_err(|e| WatchError(e.to_string()))?;
        watcher
            .watch(&root, RecursiveMode::Recursive)
            .map_err(|e| WatchError(e.to_string()))?;

        let git_dir = outer_git_dir(&root);
        if let Some(dir) = &git_dir {
            watcher
                .watch(dir, RecursiveMode::Recursive)
                .map_err(|e| WatchError(e.to_string()))?;
        }

        let relevant = {
            let root = root.clone();
            move |ev: &Event| {
                is_change(&ev.kind)
                    && ev.paths.iter().any(|p| {
                        is_relevant(&root, p)
                            || git_dir.as_ref().is_some_and(|dir| in_git_dir(dir, p))
                    })
            }
        };
        let thread = std::thread::spawn(move || {
            // The sender lives in the watcher: when it is dropped, `recv` fails and the thread ends.
            while let Ok(first) = rx.recv() {
                if !relevant(&first) {
                    continue;
                }
                let started = Instant::now();
                loop {
                    // A build writing without pause must not postpone the refresh forever.
                    if started.elapsed() > MAX_WAIT {
                        break;
                    }
                    match rx.recv_timeout(quiet) {
                        Ok(_) => {} // still moving, whatever it is: wait again
                        Err(mpsc::RecvTimeoutError::Timeout) => break,
                        Err(mpsc::RecvTimeoutError::Disconnected) => return,
                    }
                }
                on_change();
            }
        });
        Ok(Self {
            watcher: Some(watcher),
            thread: Some(thread),
        })
    }
}

impl Drop for RepoWatcher {
    fn drop(&mut self) {
        self.watcher.take(); // closes the channel
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

#[cfg(test)]
mod tests;
