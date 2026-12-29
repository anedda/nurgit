use nurgit_testrepo::TestRepo;

use super::*;
use crate::coded::Coded;
use crate::stage::{stage, stage_all};

/// A repository where committing works whatever the machine's configuration.
fn repo(commits: u32) -> TestRepo {
    let r = if commits == 0 {
        TestRepo::empty()
    } else {
        TestRepo::linear(commits)
    };
    r.git(&["config", "user.name", "Tester"]);
    r.git(&["config", "user.email", "tester@example.invalid"]);
    r
}

fn log(r: &TestRepo) -> Vec<String> {
    r.git(&["log", "--format=%s"])
        .lines()
        .map(str::to_string)
        .collect()
}

#[test]
fn commit_the_staged_changes_only() {
    let r = repo(1);
    r.write("a.txt", "a\n");
    r.write("b.txt", "b\n");
    stage("git", r.path(), &["a.txt".into()]).unwrap();
    let res = commit("git", r.path(), "Add a\n\nBecause.", false).unwrap();
    assert_eq!(res.summary, "Add a");
    assert!(res.oid.len() >= 7);
    assert_eq!(log(&r)[0], "Add a");
    assert_eq!(r.git(&["log", "-1", "--format=%b"]).trim(), "Because.");
    assert!(r
        .git(&["show", "--name-only", "--format=", "HEAD"])
        .contains("a.txt"));
    // b.txt is still untracked.
    let st = status("git", r.path(), None).unwrap();
    assert!(st.entries.iter().any(|e| e.path == "b.txt" && e.untracked));
}

#[test]
fn first_commit_of_an_empty_repository() {
    let r = repo(0);
    r.write("a.txt", "a\n");
    stage_all("git", r.path()).unwrap();
    commit("git", r.path(), "First", false).unwrap();
    assert_eq!(log(&r), vec!["First"]);
}

#[test]
fn messages_with_quotes_unicode_and_dashes_arrive_unchanged() {
    let r = repo(1);
    r.write("a.txt", "a\n");
    stage_all("git", r.path()).unwrap();
    let msg = "Fix \"quotes\", 'apostrophes' & ünï cödé 🎉\n\n- item $HOME `ls`\n-- not an option";
    commit("git", r.path(), msg, false).unwrap();
    assert_eq!(r.git(&["log", "-1", "--format=%B"]).trim_end(), msg);
}

#[test]
fn empty_message_and_nothing_staged_are_refused() {
    let r = repo(1);
    r.write("a.txt", "a\n");
    stage_all("git", r.path()).unwrap();
    assert_eq!(
        commit("git", r.path(), "  \n ", false)
            .unwrap_err()
            .coded()
            .code,
        "err.commit.emptyMessage"
    );
    commit("git", r.path(), "ok", false).unwrap();
    assert_eq!(
        commit("git", r.path(), "again", false)
            .unwrap_err()
            .coded()
            .code,
        "err.commit.nothingStaged"
    );
    assert_eq!(log(&r).len(), 2, "no commit was made");
}

#[test]
fn amend_replaces_the_last_commit_and_takes_staged_changes() {
    let r = repo(2);
    r.write("extra.txt", "x\n");
    stage_all("git", r.path()).unwrap();
    let before = log(&r).len();
    assert_eq!(
        last_commit_message("git", r.path()).unwrap().as_deref(),
        Some("commit 2")
    );
    commit("git", r.path(), "commit 2, reworded", true).unwrap();
    assert_eq!(log(&r).len(), before);
    assert_eq!(log(&r)[0], "commit 2, reworded");
    assert!(r
        .git(&["show", "--name-only", "--format=", "HEAD"])
        .contains("extra.txt"));
}

#[test]
fn amend_only_the_message_with_nothing_staged() {
    let r = repo(2);
    commit("git", r.path(), "better words", true).unwrap();
    assert_eq!(log(&r)[0], "better words");
}

#[test]
fn amend_without_commits_is_refused_and_there_is_no_message() {
    let r = repo(0);
    assert_eq!(last_commit_message("git", r.path()).unwrap(), None);
    assert_eq!(
        commit("git", r.path(), "x", true).unwrap_err().coded().code,
        "err.commit.nothingToAmend"
    );
}

#[test]
fn a_missing_identity_has_its_own_error() {
    let r = TestRepo::linear(1);
    r.write("a.txt", "a\n");
    stage_all("git", r.path()).unwrap();
    // Remove every source of identity: the test repository's environment is not used by `run_git`,
    // so the machine's configuration decides; force the absence with an empty identity in the local config.
    r.git(&["config", "user.name", ""]);
    r.git(&["config", "user.email", ""]);
    let e = commit("git", r.path(), "x", false).unwrap_err();
    assert_eq!(e.coded().code, "err.commit.identity", "{e:?}");
}

#[test]
fn a_rejecting_hook_gives_its_output() {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let r = repo(1);
        let hook = r.path().join(".git/hooks/pre-commit");
        std::fs::write(&hook, "#!/bin/sh\necho 'no commits today' >&2\nexit 1\n").unwrap();
        std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
        r.write("a.txt", "a\n");
        stage_all("git", r.path()).unwrap();
        match commit("git", r.path(), "x", false).unwrap_err() {
            GitError::Failed { stderr, .. } => {
                assert!(stderr.contains("no commits today"), "{stderr}")
            }
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn unresolved_conflicts_are_refused() {
    let r = repo(1);
    r.git(&["checkout", "-q", "-b", "other"]);
    r.write("file.txt", "other side\n");
    r.commit_all("other");
    r.git(&["checkout", "-q", "main"]);
    r.write("file.txt", "main side\n");
    r.commit_all("main");
    let (ok, _) = r.git_status(&["merge", "other"]);
    assert!(!ok, "the merge must conflict");
    assert_eq!(
        commit("git", r.path(), "merge", false)
            .unwrap_err()
            .coded()
            .code,
        "err.commit.unmerged"
    );
}

#[test]
fn recent_messages_are_those_of_the_branch_newest_first_and_once_each() {
    let r = repo(0);
    assert!(recent_commit_messages("git", r.path(), 5)
        .unwrap()
        .is_empty());
    let add = |message: &str| {
        r.git(&["commit", "-q", "--allow-empty", "-m", message]);
    };
    for m in ["one", "two", "three\n\nWith a body.\n\nAnd more.", "four"] {
        add(m);
    }
    // Another branch: its messages are not suggested on this one.
    r.git(&["checkout", "-q", "-b", "other"]);
    add("elsewhere");
    r.git(&["checkout", "-q", "main"]);
    for m in ["five", "four", "six"] {
        add(m);
    }
    assert_eq!(
        recent_commit_messages("git", r.path(), 5).unwrap(),
        [
            "six",
            "four",
            "five",
            "three\n\nWith a body.\n\nAnd more.",
            "two"
        ]
    );
}
