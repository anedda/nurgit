//! Launching `git`. Arguments are always a list, never a shell string.
//! The environment is fixed so that the output is the same on every system:
//! no language (`LC_ALL=C`), no questions on the terminal (`GIT_TERMINAL_PROMPT=0`), no pager.

use std::ffi::OsStr;
use std::fmt;
use std::io::Read;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use crate::activity::{self, CommandEvent};
use crate::coded::{Coded, CodedError};
use crate::redact::mask_credentials;
use crate::version::{parse_version, GitVersion};

/// NurGit itself refuses an operation: `code` is translated by the UI, `detail` fills its `{detail}`.
pub(crate) fn refused(code: &'static str, detail: impl Into<String>) -> GitError {
    GitError::Refused {
        code,
        detail: detail.into(),
    }
}

/// The text of what git printed (anything that is not UTF-8 is replaced).
pub(crate) fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// What git said on its error output, without the lines of its progress ("Writing objects: 7% (20/264)", rewritten at every step with
/// a carriage return): they are hundreds, and the reason of the failure is after them.
fn without_progress(stderr: &str) -> String {
    let is_progress = |line: &str| {
        let line = line.strip_prefix("remote: ").unwrap_or(line);
        if line.starts_with("Delta compression using ")
            || line.starts_with("Enumerating objects: ")
            || (line.starts_with("Total ") && line.contains("(delta "))
        {
            return true;
        }
        line.split_once(": ").is_some_and(|(_, rest)| {
            let rest = rest.trim_start();
            let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
            digits > 0 && rest[digits..].starts_with("% (")
        })
    };
    // The lines of the server end with a code that clears the rest of the line of a terminal.
    let lines: Vec<&str> = stderr
        .split(['\n', '\r'])
        .map(|l| l.trim_end_matches("\u{1b}[K").trim_end())
        .filter(|l| !l.is_empty() && *l != "remote:" && !is_progress(l))
        .collect();
    if lines.is_empty() {
        // Nothing else was said: the last step at least tells how far it got.
        return stderr
            .trim()
            .rsplit(['\n', '\r'])
            .next()
            .unwrap_or_default()
            .to_string();
    }
    lines.join("\n").trim().to_string()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitError {
    /// The `git` program was not found (or cannot be started).
    NotFound { program: String },
    /// git ran but failed.
    Failed { code: Option<i32>, stderr: String },
    /// The output of `git --version` is not what we expect.
    UnexpectedVersionOutput { output: String },
    /// The folder is not inside a Git repository.
    NotARepository { path: String },
    /// The operation was cancelled and the git process stopped.
    Cancelled,
    /// git printed something the parser does not understand.
    UnexpectedOutput { what: String, detail: String },
    /// The file has no change any more (it was reverted or committed since the list was drawn).
    NoChange { path: String },
    /// NurGit itself refuses the operation (`code` is the translated message): nothing to commit,
    /// empty message, a diff that changed under the user's selection...
    Refused { code: &'static str, detail: String },
}

impl fmt::Display for GitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GitError::NotFound { program } => write!(f, "git not found: {program}"),
            GitError::Failed { code, stderr } => match code {
                Some(c) => write!(
                    f,
                    "git failed (exit code {c}): {}",
                    mask_credentials(stderr)
                ),
                None => write!(f, "git was terminated: {}", mask_credentials(stderr)),
            },
            GitError::UnexpectedVersionOutput { output } => {
                write!(f, "unexpected output of git --version: {output}")
            }
            GitError::NotARepository { path } => write!(f, "not a Git repository: {path}"),
            GitError::Cancelled => write!(f, "cancelled"),
            GitError::UnexpectedOutput { what, detail } => {
                write!(
                    f,
                    "unexpected output of {what}: {}",
                    mask_credentials(detail)
                )
            }
            GitError::NoChange { path } => write!(f, "no change in {path}"),
            GitError::Refused { code, detail } => {
                write!(f, "refused ({code}): {}", mask_credentials(detail))
            }
        }
    }
}

impl std::error::Error for GitError {}

impl Coded for GitError {
    fn coded(&self) -> CodedError {
        match self {
            GitError::NotFound { program } => {
                CodedError::new("err.git.notFound").with("program", program)
            }
            GitError::Failed { code, stderr } => CodedError::new("err.git.failed")
                .with(
                    "code",
                    code.map_or_else(|| "-".to_string(), |c| c.to_string()),
                )
                .with("stderr", mask_credentials(stderr)),
            GitError::UnexpectedVersionOutput { output } => {
                CodedError::new("err.git.unexpectedVersion").with("output", output)
            }
            GitError::NotARepository { path } => {
                CodedError::new("err.git.notARepository").with("path", path)
            }
            GitError::Cancelled => CodedError::new("err.git.cancelled"),
            GitError::UnexpectedOutput { what, detail } => {
                CodedError::new("err.git.unexpectedOutput")
                    .with("what", what)
                    .with("detail", mask_credentials(detail))
            }
            GitError::NoChange { path } => CodedError::new("err.git.noChange").with("path", path),
            GitError::Refused { code, detail } => {
                CodedError::new(code).with("detail", mask_credentials(detail))
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitOutput {
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

/// A way to stop a running operation from another thread. Cloning gives another handle to the same flag.
#[derive(Debug, Clone, Default)]
pub struct CancelToken(Arc<AtomicBool>);

impl CancelToken {
    pub fn new() -> Self {
        Self::default()
    }

    /// Asks the operation to stop; the git process is killed shortly after.
    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

/// Runs `<program> <args…>` (in `cwd`, if given) and returns what it printed.
/// `program` is `git` or the path chosen in the settings.
pub fn run_git<S: AsRef<OsStr>>(
    program: &str,
    cwd: Option<&Path>,
    args: &[S],
) -> Result<GitOutput, GitError> {
    exec(program, cwd, args, None, None, &[])
}

/// Like `run_git`, with `input` on the standard input (a commit message, a file to hash).
pub fn run_git_input<S: AsRef<OsStr>>(
    program: &str,
    cwd: Option<&Path>,
    args: &[S],
    input: &[u8],
) -> Result<GitOutput, GitError> {
    exec(program, cwd, args, None, Some(input), &[])
}

/// Like `run_git`, but the operation can be stopped with the token: the process is killed
/// and the result is `GitError::Cancelled`.
pub fn run_git_cancellable<S: AsRef<OsStr>>(
    program: &str,
    cwd: Option<&Path>,
    args: &[S],
    cancel: &CancelToken,
) -> Result<GitOutput, GitError> {
    exec(program, cwd, args, Some(cancel), None, &[])
}

/// Like `run_git_cancellable`, with more environment variables for git (the program that asks for passwords,
/// for example) and a token that is optional.
pub fn run_git_with<S: AsRef<OsStr>>(
    program: &str,
    cwd: Option<&Path>,
    args: &[S],
    cancel: Option<&CancelToken>,
    env: &[(String, String)],
) -> Result<GitOutput, GitError> {
    exec(program, cwd, args, cancel, None, env)
}

/// Settings every git command runs with, whatever the repository says. A repository can name a program in its own
/// configuration that git then runs by itself (`core.fsmonitor` is run by `git status`): opening a folder that came
/// from somewhere else must not start it.
pub(crate) const SAFE_CONFIG: [&str; 2] = ["-c", "core.fsmonitor=false"];

/// The most of what git prints that is kept in memory. A history of millions of objects is big, but it has an end:
/// a command that prints more is stopped (and told). What goes to the error output over the limit is dropped.
pub(crate) const MAX_STDOUT: usize = 512 * 1024 * 1024;
const MAX_STDERR: usize = 16 * 1024 * 1024;

fn exec<S: AsRef<OsStr>>(
    program: &str,
    cwd: Option<&Path>,
    args: &[S],
    cancel: Option<&CancelToken>,
    input: Option<&[u8]>,
    env: &[(String, String)],
) -> Result<GitOutput, GitError> {
    exec_limited(program, cwd, args, cancel, input, env, MAX_STDOUT)
}

/// Runs the command and tells the observer (the window) when it starts, how it goes and how it ends.
fn exec_limited<S: AsRef<OsStr>>(
    program: &str,
    cwd: Option<&Path>,
    args: &[S],
    cancel: Option<&CancelToken>,
    input: Option<&[u8]>,
    env: &[(String, String)],
    max_stdout: usize,
) -> Result<GitOutput, GitError> {
    if !activity::observed() {
        return exec_run(program, cwd, args, cancel, input, env, max_stdout, None);
    }
    let id = activity::next_id();
    activity::emit(CommandEvent::Started {
        id,
        repo: cwd.map(|p| p.to_string_lossy().into_owned()),
        command: activity::display_command(program, args),
        read_only: activity::is_read_only(args),
    });
    let started = Instant::now();
    let result = exec_run(program, cwd, args, cancel, input, env, max_stdout, Some(id));
    let (code, error) = match &result {
        Ok(_) => (Some(0), None),
        Err(GitError::Cancelled) => (None, None),
        Err(GitError::Failed { code, stderr }) => (*code, Some(activity::error_tail(stderr))),
        Err(other) => (None, Some(activity::error_tail(&other.to_string()))),
    };
    activity::emit(CommandEvent::Finished {
        id,
        ok: result.is_ok(),
        cancelled: matches!(result, Err(GitError::Cancelled)),
        code,
        millis: started.elapsed().as_millis() as u64,
        error,
    });
    result
}

/// What git says on its error output while it works, one line at a time (a progress meter rewrites its line with
/// `\r`). At most one line every 100 ms goes to the observer: the last one of what was read.
struct Lines {
    pending: String,
    last: Instant,
    /// How long to wait between two lines that are given out.
    every: Duration,
}

impl Lines {
    fn new(every: Duration) -> Lines {
        Lines {
            pending: String::new(),
            last: Instant::now() - every,
            every,
        }
    }

    /// Takes what was read; gives the line to show, if there is a complete one and it is time.
    fn feed(&mut self, chunk: &[u8]) -> Option<String> {
        let mut newest = None;
        for c in String::from_utf8_lossy(chunk).chars() {
            if c == '\r' || c == '\n' {
                if !self.pending.trim().is_empty() {
                    newest = Some(std::mem::take(&mut self.pending));
                }
                self.pending.clear();
            } else {
                self.pending.push(c);
            }
        }
        let line = newest?;
        if self.last.elapsed() < self.every {
            return None;
        }
        self.last = Instant::now();
        Some(activity::progress_line(&line))
    }
}

/// Stops git and the programs it started (it has a process group of its own, see `exec_run`). They are asked to end first, so that git
/// takes away its lock files and what it had half made; after a moment they are killed.
#[cfg(unix)]
fn stop_tree(child: &mut Child) {
    let group = -(child.id() as libc::pid_t);
    // SAFETY: `kill` only takes numbers. The child was not waited for yet, so its id is still its own.
    unsafe { libc::kill(group, libc::SIGTERM) };
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(1) {
        if !matches!(child.try_wait(), Ok(None)) {
            return;
        }
        thread::sleep(Duration::from_millis(10));
    }
    // SAFETY: as above.
    unsafe { libc::kill(group, libc::SIGKILL) };
    let _ = child.wait();
}

#[cfg(not(unix))]
fn stop_tree(child: &mut Child) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = Command::new("taskkill")
            .args(["/T", "/F", "/PID", &child.id().to_string()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
            .status();
    }
    let _ = child.kill();
    let _ = child.wait();
}

#[allow(clippy::too_many_arguments)]
fn exec_run<S: AsRef<OsStr>>(
    program: &str,
    cwd: Option<&Path>,
    args: &[S],
    cancel: Option<&CancelToken>,
    input: Option<&[u8]>,
    env: &[(String, String)],
    max_stdout: usize,
    watch: Option<u64>,
) -> Result<GitOutput, GitError> {
    let mut cmd = Command::new(program);
    cmd.args(SAFE_CONFIG)
        .args(args)
        .env("LC_ALL", "C")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_PAGER", "cat")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (key, value) in env {
        cmd.env(key, value);
    }
    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }
    #[cfg(windows)]
    {
        // No console window flashing up for every command.
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    // An operation that can be stopped has a process group of its own: git starts other programs (`git submodule` one for each
    // download) and they must stop with it.
    #[cfg(unix)]
    if cancel.is_some() {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    let mut child = cmd.spawn().map_err(|_| GitError::NotFound {
        program: program.to_string(),
    })?;

    // The input is written on its own thread, too: git may fill its output before it has read all of it.
    let writer = input.map(|bytes| {
        let mut pipe = child.stdin.take().expect("piped stdin");
        let bytes = bytes.to_vec();
        thread::spawn(move || {
            use std::io::Write;
            let _ = pipe.write_all(&bytes); // dropping the pipe closes it: git sees the end of the input
        })
    });

    // The output is read on two threads while we wait: a full pipe would block git otherwise.
    // Past `cap` the standard output is given up (`overflow` tells the loop below, which stops git); the error
    // output keeps being read, so that git never waits for it, and only what fits is kept.
    let overflow = Arc::new(AtomicBool::new(false));
    let drain = |mut pipe: Box<dyn Read + Send>,
                 cap: usize,
                 stop: Option<Arc<AtomicBool>>,
                 id: Option<u64>| {
        thread::spawn(move || {
            let mut lines = id.map(|id| (id, Lines::new(Duration::from_millis(100))));
            let mut buf = Vec::new();
            let mut chunk = vec![0u8; 64 * 1024];
            loop {
                match pipe.read(&mut chunk) {
                    Ok(0) | Err(_) => break,
                    Ok(n) if buf.len() + n > cap => match &stop {
                        Some(flag) => {
                            flag.store(true, Ordering::SeqCst);
                            break;
                        }
                        None => continue,
                    },
                    Ok(n) => {
                        if let Some((id, l)) = lines.as_mut() {
                            if let Some(line) = l.feed(&chunk[..n]) {
                                activity::emit(CommandEvent::Progress { id: *id, line });
                            }
                        }
                        buf.extend_from_slice(&chunk[..n])
                    }
                }
            }
            buf
        })
    };
    let out_reader = drain(
        Box::new(child.stdout.take().expect("piped stdout")),
        max_stdout,
        Some(overflow.clone()),
        None,
    );
    let err_reader = drain(
        Box::new(child.stderr.take().expect("piped stderr")),
        MAX_STDERR,
        None,
        watch,
    );

    let status = loop {
        if cancel.is_some_and(|c| c.is_cancelled()) {
            stop_tree(&mut child);
            // The reader threads are not joined: a process started by git (a hook, an alias) can still hold
            // the pipes open after git is gone, and waiting for it would defeat the cancellation.
            // The threads end by themselves when the pipes close.
            drop((out_reader, err_reader, writer));
            return Err(GitError::Cancelled);
        }
        if overflow.load(Ordering::SeqCst) {
            let _ = child.kill();
            let _ = child.wait();
            drop((out_reader, err_reader, writer));
            return Err(refused(
                "err.git.outputTooLarge",
                format!("{}", max_stdout / (1024 * 1024)),
            ));
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => thread::sleep(Duration::from_millis(10)),
            Err(_) => {
                return Err(GitError::NotFound {
                    program: program.to_string(),
                })
            }
        }
    };
    if let Some(w) = writer {
        let _ = w.join();
    }
    let stdout = out_reader.join().unwrap_or_default();
    let stderr = err_reader.join().unwrap_or_default();
    if status.success() {
        Ok(GitOutput { stdout, stderr })
    } else {
        Err(GitError::Failed {
            code: status.code(),
            stderr: without_progress(&text(&stderr)),
        })
    }
}

/// The version of the git found on the system (`program` = `git` or a path).
pub fn git_version(program: &str) -> Result<GitVersion, GitError> {
    let out = run_git(program, None, &["--version"])?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    parse_version(&text).ok_or(GitError::UnexpectedVersionOutput { output: text })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_progress_is_given_a_line_at_a_time_and_a_meter_rewrites_its_line() {
        let mut l = Lines::new(Duration::ZERO);
        // A meter rewrites its line with a carriage return: the last complete one is the news.
        assert_eq!(
            l.feed(b"Receiving objects:  10%\rReceiving objects:  50%\r")
                .as_deref(),
            Some("Receiving objects:  50%")
        );
        // A line that is not finished waits for the rest, even across reads.
        assert_eq!(l.feed(b"remote: Resol"), None);
        assert_eq!(
            l.feed(b"ving deltas\n").as_deref(),
            Some("remote: Resolving deltas")
        );
        assert_eq!(l.feed(b"\n\r  \n"), None, "empty lines say nothing");
        // Too soon after the last one: it is skipped, not queued.
        let mut slow = Lines::new(Duration::from_secs(60));
        assert!(slow.feed(b"one\n").is_some());
        assert_eq!(slow.feed(b"two\n"), None);
    }

    #[test]
    fn finds_the_real_git() {
        let v = git_version("git").expect("git must be installed to run the tests");
        assert!(v.major >= 2);
        assert!(v.raw.starts_with("git version "));
    }

    #[test]
    fn missing_program_is_a_clear_error() {
        let e = git_version("definitely-not-a-git-program").unwrap_err();
        assert_eq!(
            e,
            GitError::NotFound {
                program: "definitely-not-a-git-program".into()
            }
        );
        assert_eq!(e.coded().code, "err.git.notFound");
        assert_eq!(e.coded().params["program"], "definitely-not-a-git-program");
    }

    #[test]
    fn failing_command_reports_stderr_without_locale() {
        let dir = tempfile::tempdir().unwrap();
        // Outside a repository: git fails; the message is in English because of LC_ALL=C.
        let e = run_git("git", Some(dir.path()), &["rev-parse", "--show-toplevel"]);
        match e {
            Err(GitError::Failed { code, stderr }) => {
                assert_eq!(code, Some(128));
                assert!(stderr.contains("not a git repository"), "{stderr}");
            }
            other => panic!("unexpected: {other:?}"),
        }
    }

    #[test]
    fn large_output_does_not_block() {
        // More than a pipe buffer (64 KiB) on stdout: it only works if the output is read while git runs.
        let repo = nurgit_testrepo::TestRepo::empty();
        let big = "x".repeat(300_000);
        repo.write("big.txt", &big);
        repo.commit_all("big");
        let out = run_git("git", Some(repo.path()), &["show", "HEAD:big.txt"]).unwrap();
        assert_eq!(out.stdout.len(), 300_000);
    }

    #[test]
    fn an_output_over_the_limit_stops_the_command_and_says_so() {
        let repo = nurgit_testrepo::TestRepo::empty();
        repo.write("big.txt", &"x".repeat(300_000));
        repo.commit_all("big");
        let args = ["show", "HEAD:big.txt"];
        let e =
            exec_limited("git", Some(repo.path()), &args, None, None, &[], 100_000).unwrap_err();
        assert_eq!(e.coded().code, "err.git.outputTooLarge");
        // Under the limit it is whole.
        let ok = exec_limited("git", Some(repo.path()), &args, None, None, &[], 400_000).unwrap();
        assert_eq!(ok.stdout.len(), 300_000);
    }

    #[test]
    fn an_address_with_a_password_does_not_reach_the_messages() {
        let e = GitError::Failed {
            code: Some(128),
            stderr: "fatal: unable to access 'https://ada:pw@host/r.git/'".into(),
        };
        assert!(!e.to_string().contains("pw@"), "{e}");
        assert_eq!(
            e.coded().params["stderr"],
            "fatal: unable to access 'https://ada:***@host/r.git/'"
        );
        let r = GitError::Refused {
            code: "err.remote.badUrl",
            detail: "https://tok@h/x".into(),
        };
        assert_eq!(r.coded().params["detail"], "https://***@h/x");
    }

    #[cfg(unix)]
    #[test]
    fn a_program_named_by_the_repository_is_not_run() {
        // `core.fsmonitor` in the configuration of the repository: git status would run it.
        let repo = nurgit_testrepo::TestRepo::empty();
        let marker = repo.path().join("..").join("fsmonitor-ran");
        let hook = format!("sh -c 'echo ran > {}; printf \"\"'", marker.display());
        repo.git(&["config", "--local", "core.fsmonitor", &hook]);
        run_git("git", Some(repo.path()), &["status", "--porcelain"]).unwrap();
        assert!(!marker.exists(), "the repository started a program");
    }

    #[test]
    fn the_progress_is_not_part_of_an_error() {
        let said = "Enumerating objects: 264, done.\nCounting objects:   0% (1/264)\rCounting objects: 100% (264/264), done.\n\
            Delta compression using up to 4 threads\nWriting objects:  21% (58/264), 70.16 MiB | 625.00 KiB/s\r\
            Writing objects: 100% (264/264), 90.00 MiB | 1.00 MiB/s, done.\nTotal 264 (delta 3), reused 0 (delta 0), pack-reused 0\n\
            remote: Resolving deltas: 100% (3/3), done.\u{1b}[K\nremote: \u{1b}[K\nremote: error: File a.bin is 120.00 MB\u{1b}[K\n\
            To https://example.invalid/r.git\n ! [remote rejected] main -> main (pre-receive hook declined)\n";
        assert_eq!(
            without_progress(said),
            "remote: error: File a.bin is 120.00 MB\nTo https://example.invalid/r.git\n ! [remote rejected] main -> main (pre-receive hook declined)"
        );
        assert_eq!(without_progress("fatal: a: 7 files\n"), "fatal: a: 7 files");
        assert_eq!(
            without_progress("Writing objects: 1% (1/9)\rWriting objects: 2% (2/9)"),
            "Writing objects: 2% (2/9)"
        );
    }

    #[cfg(unix)]
    #[test]
    fn cancelling_stops_the_process() {
        let dir = tempfile::tempdir().unwrap();
        let token = CancelToken::new();
        let stopper = token.clone();
        let t = thread::spawn(move || {
            thread::sleep(Duration::from_millis(200));
            stopper.cancel();
        });
        let started = std::time::Instant::now();
        // A shell alias that sleeps for 30 s: the test only passes quickly if the process is really killed.
        let r = run_git_cancellable(
            "git",
            Some(dir.path()),
            &["-c", "alias.slow=!sleep 30", "slow"],
            &token,
        );
        t.join().unwrap();
        assert_eq!(r, Err(GitError::Cancelled));
        assert!(started.elapsed() < Duration::from_secs(10));
    }

    #[cfg(unix)]
    #[test]
    fn cancelling_stops_what_git_started_too() {
        let dir = tempfile::tempdir().unwrap();
        let marker = dir.path().join("still-running");
        let token = CancelToken::new();
        let stopper = token.clone();
        let t = thread::spawn(move || {
            thread::sleep(Duration::from_millis(200));
            stopper.cancel();
        });
        // The shell, and a program it starts in the background: neither may outlive the operation.
        let alias = format!(
            "alias.slow=!(sleep 1; touch '{}') & sleep 30",
            marker.display()
        );
        let r = run_git_cancellable("git", Some(dir.path()), &["-c", &alias, "slow"], &token);
        t.join().unwrap();
        assert_eq!(r, Err(GitError::Cancelled));
        thread::sleep(Duration::from_millis(1500));
        assert!(!marker.exists(), "a program started by git went on");
    }

    #[test]
    fn a_token_that_is_never_cancelled_changes_nothing() {
        let token = CancelToken::new();
        let r = run_git_cancellable("git", None, &["--version"], &token);
        assert!(r.is_ok());
        assert!(!token.is_cancelled());
    }
}
