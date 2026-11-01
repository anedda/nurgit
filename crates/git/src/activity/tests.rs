use std::sync::Mutex;

use nurgit_testrepo::TestRepo;

use super::*;
use crate::runner::run_git;

#[test]
fn the_command_is_written_as_it_would_be_typed() {
    assert_eq!(
        display_command("git", &["push", "--", "origin", "main"]),
        "git push -- origin main"
    );
    // A path to git shows its name; arguments with spaces or quotes are quoted so they can be copied.
    assert_eq!(
        display_command("/usr/bin/git", &["commit", "-m", "a b", "it's"]),
        "git commit -m 'a b' 'it'\\''s'"
    );
    assert_eq!(display_command("git", &["x", ""]), "git x ''");
}

#[test]
fn the_secrets_of_an_address_are_not_in_the_command_or_the_error() {
    let shown = display_command(
        "git",
        &["clone", "https://ada:s3cret@host/r.git", "https://tok@h/x"],
    );
    assert!(
        !shown.contains("s3cret") && !shown.contains("tok@"),
        "{shown}"
    );
    assert!(shown.contains("https://ada:***@host/r.git"), "{shown}");
    let err = error_tail("fatal: unable to access 'https://ada:s3cret@host/r.git/'");
    assert!(!err.contains("s3cret"), "{err}");
    assert!(!progress_line("remote: https://u:pw@h/x").contains("pw@"));
}

#[test]
fn a_long_error_keeps_its_end_and_a_long_line_is_cut() {
    let long = format!("{}END", "x".repeat(5000));
    let tail = error_tail(&long);
    assert!(tail.starts_with('…') && tail.ends_with("END"));
    assert!(tail.chars().count() <= MAX_ERROR_CHARS + 1);
    assert_eq!(
        progress_line(&"y".repeat(900)).chars().count(),
        MAX_PROGRESS_CHARS
    );
}

#[test]
fn what_only_looks_is_told_from_what_changes() {
    let read = |args: &[&str]| is_read_only(args);
    for yes in [
        &["status", "--porcelain"][..],
        &["log", "-n", "5"],
        &["-c", "core.fsmonitor=false", "for-each-ref"],
        &["rev-parse", "HEAD"],
        &["config", "--get", "branch.main.remote"],
        &["branch", "--show-current"],
        &["tag", "--list"],
        &["stash", "list"],
        &["remote", "-v"],
        &["remote"],
        &["symbolic-ref", "-q", "HEAD"],
        &["symbolic-ref", "--short", "HEAD"],
        &["hash-object", "--stdin"],
        &["--version"],
    ] {
        assert!(read(yes), "{yes:?} only looks");
    }
    for no in [
        &["commit", "-m", "x"][..],
        &["push", "--", "origin", "main"],
        &["fetch", "--all"],
        &["config", "user.name", "x"],
        &["branch", "topic"],
        &["tag", "v1"],
        &["stash", "push"],
        &["remote", "add", "o", "u"],
        &["hash-object", "-w", "--stdin"],
        &["symbolic-ref", "HEAD", "refs/heads/x"],
        &["symbolic-ref", "--delete", "HEAD"],
        &["a-command-nobody-knows"],
        &[],
    ] {
        assert!(!read(no), "{no:?} changes something");
    }
}

// The observer is one for the whole test process, and the other tests run commands at the same time: this one only
// looks at the events of its own repository.
static EVENTS: Mutex<Vec<CommandEvent>> = Mutex::new(Vec::new());

#[test]
fn a_command_tells_when_it_starts_and_how_it_ends() {
    set_observer(|event| EVENTS.lock().unwrap().push(event.clone()));
    let repo = TestRepo::linear(1);
    let root = repo.path().to_string_lossy().into_owned();
    run_git("git", Some(repo.path()), &["log", "-1", "--format=%s"]).unwrap();
    assert!(run_git("git", Some(repo.path()), &["switch", "no-such-branch"]).is_err());

    let events = EVENTS.lock().unwrap().clone();
    let mine: Vec<(u64, &String, bool)> = events
        .iter()
        .filter_map(|e| match e {
            CommandEvent::Started {
                id,
                repo,
                command,
                read_only,
            } if repo.as_deref() == Some(&root) => Some((*id, command, *read_only)),
            _ => None,
        })
        .collect();
    assert_eq!(mine.len(), 2);
    assert!(mine[0].1.contains("git log -1 --format=%s") && mine[0].2);
    assert!(mine[1].1.contains("switch no-such-branch") && !mine[1].2);
    // Each ended: the first well, the second with its error.
    let finished = |id: u64| {
        events.iter().find_map(|e| match e {
            CommandEvent::Finished {
                id: i,
                ok,
                code,
                error,
                ..
            } if *i == id => Some((*ok, *code, error.clone())),
            _ => None,
        })
    };
    assert_eq!(finished(mine[0].0), Some((true, Some(0), None)));
    let (ok, code, error) = finished(mine[1].0).unwrap();
    assert!(!ok && code.is_some() && error.unwrap().contains("no-such-branch"));
}

#[test]
fn the_events_have_the_shape_the_window_expects() {
    let started = serde_json::to_value(CommandEvent::Started {
        id: 7,
        repo: Some("/r".into()),
        command: "git push".into(),
        read_only: false,
    })
    .unwrap();
    assert_eq!(
        started,
        serde_json::json!({"kind": "started", "id": 7, "repo": "/r", "command": "git push", "readOnly": false})
    );
    let progress = serde_json::to_value(CommandEvent::Progress {
        id: 7,
        line: "x".into(),
    })
    .unwrap();
    assert_eq!(
        progress,
        serde_json::json!({"kind": "progress", "id": 7, "line": "x"})
    );
    let finished = serde_json::to_value(CommandEvent::Finished {
        id: 7,
        ok: false,
        cancelled: false,
        code: Some(128),
        millis: 40,
        error: Some("fatal".into()),
    })
    .unwrap();
    assert_eq!(
        finished,
        serde_json::json!({"kind": "finished", "id": 7, "ok": false, "cancelled": false, "code": 128, "millis": 40, "error": "fatal"})
    );
}
