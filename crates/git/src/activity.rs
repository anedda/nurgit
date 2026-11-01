//! What git is doing, for the window: every command that is started, its progress and how it ended.
//!
//! The window shows the command that runs (`git push origin main`), so that a slow one is not a mystery and its
//! result can be reproduced by hand. Every command goes through `runner`, which tells the observer; the crate does
//! not know who listens (the app sends the events to the window).
//!
//! Only what is safe to show goes out: the arguments (with the passwords of addresses hidden) and what git says on
//! its error output. The environment of the process (the token of the password helper) never does.

use serde::Serialize;
use std::ffi::OsStr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;

use crate::redact::mask_credentials;

/// The most characters of an error kept in the event of a command that failed.
const MAX_ERROR_CHARS: usize = 1500;
/// The most characters of one line of progress.
const MAX_PROGRESS_CHARS: usize = 200;

/// A step in the life of a command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum CommandEvent {
    /// The command was started. `read_only` commands only look at the repository (the window hides them by default).
    #[serde(rename_all = "camelCase")]
    Started {
        id: u64,
        repo: Option<String>,
        command: String,
        read_only: bool,
    },
    /// A line of what git says while it works (`Receiving objects:  40% (4/10)`).
    #[serde(rename_all = "camelCase")]
    Progress { id: u64, line: String },
    /// The command ended.
    #[serde(rename_all = "camelCase")]
    Finished {
        id: u64,
        ok: bool,
        cancelled: bool,
        code: Option<i32>,
        millis: u64,
        /// What went wrong (the end of the error output), when it failed.
        error: Option<String>,
    },
}

type Observer = Box<dyn Fn(&CommandEvent) + Send + Sync>;
static OBSERVER: OnceLock<Observer> = OnceLock::new();
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// Sets who is told about the commands. It can be done once: false if somebody was already set.
pub fn set_observer(observer: impl Fn(&CommandEvent) + Send + Sync + 'static) -> bool {
    OBSERVER.set(Box::new(observer)).is_ok()
}

pub(crate) fn observed() -> bool {
    OBSERVER.get().is_some()
}

pub(crate) fn next_id() -> u64 {
    NEXT_ID.fetch_add(1, Ordering::Relaxed)
}

pub(crate) fn emit(event: CommandEvent) {
    if let Some(observer) = OBSERVER.get() {
        observer(&event);
    }
}

/// The command as it would be typed: `git push origin main`. The addresses have their secrets hidden, and an
/// argument with a space or a quote is put in quotes, so it can be copied.
pub(crate) fn display_command<S: AsRef<OsStr>>(program: &str, args: &[S]) -> String {
    let name = std::path::Path::new(program)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| program.to_string());
    let mut out = name;
    for arg in args {
        out.push(' ');
        out.push_str(&quote(&mask_credentials(&arg.as_ref().to_string_lossy())));
    }
    out
}

fn quote(arg: &str) -> String {
    let plain = !arg.is_empty()
        && arg
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_./:=@%+,~^{}".contains(c));
    if plain {
        arg.to_string()
    } else {
        format!("'{}'", arg.replace('\'', "'\\''"))
    }
}

/// The last characters of an error, with the secrets of the addresses hidden.
pub(crate) fn error_tail(stderr: &str) -> String {
    let masked = mask_credentials(stderr.trim());
    let count = masked.chars().count();
    if count <= MAX_ERROR_CHARS {
        masked
    } else {
        let tail: String = masked.chars().skip(count - MAX_ERROR_CHARS).collect();
        format!("…{tail}")
    }
}

/// One line of progress, cut to a sensible length and with the secrets hidden.
pub(crate) fn progress_line(line: &str) -> String {
    mask_credentials(line.trim())
        .chars()
        .take(MAX_PROGRESS_CHARS)
        .collect()
}

/// The subcommands that only look at the repository.
const READ_ONLY: [&str; 29] = [
    "status",
    "log",
    "show",
    "rev-parse",
    "rev-list",
    "for-each-ref",
    "show-ref",
    "diff",
    "diff-tree",
    "diff-files",
    "diff-index",
    "ls-files",
    "ls-tree",
    "cat-file",
    "blame",
    "grep",
    "merge-base",
    "name-rev",
    "describe",
    "count-objects",
    "var",
    "check-ref-format",
    "check-ignore",
    "shortlog",
    "version",
    "--version",
    "cherry",
    "range-diff",
    "whatchanged",
];

/// Whether the command (the arguments after `git`) only looks at the repository. What is not known is not read-only:
/// it is shown, never hidden by mistake.
pub(crate) fn is_read_only<S: AsRef<OsStr>>(args: &[S]) -> bool {
    let args: Vec<String> = args
        .iter()
        .map(|a| a.as_ref().to_string_lossy().into_owned())
        .collect();
    // Options of git itself before the subcommand: `-c name=value` and `-C dir`.
    let mut i = 0;
    while i < args.len() && args[i].starts_with('-') && args[i] != "--version" {
        i += if matches!(args[i].as_str(), "-c" | "-C") {
            2
        } else {
            1
        };
    }
    let Some(sub) = args.get(i) else { return false };
    let rest = &args[i + 1..];
    let has = |flags: &[&str]| rest.iter().any(|a| flags.contains(&a.as_str()));
    match sub.as_str() {
        s if READ_ONLY.contains(&s) => true,
        // Setting a value is a change; asking for one is not.
        "config" => has(&[
            "--get",
            "--get-all",
            "--get-regexp",
            "--list",
            "-l",
            "--get-urlmatch",
        ]),
        "branch" => has(&[
            "--list",
            "-l",
            "--show-current",
            "--merged",
            "--no-merged",
            "--contains",
        ]),
        "tag" => has(&["--list", "-l"]),
        "stash" => matches!(rest.first().map(String::as_str), Some("list" | "show")),
        "remote" => rest.is_empty() || has(&["-v", "--verbose", "get-url"]),
        "reflog" => rest.is_empty() || matches!(rest.first().map(String::as_str), Some("show")),
        // `symbolic-ref -q HEAD` reads where HEAD points; with a second name it sets it, and `-d` deletes.
        "symbolic-ref" => {
            let names = rest.iter().filter(|a| !a.starts_with('-')).count();
            names <= 1 && !has(&["-d", "--delete"])
        }
        // `hash-object` only computes the id unless it is told to write.
        "hash-object" => !has(&["-w"]),
        _ => false,
    }
}

#[cfg(test)]
mod tests;
