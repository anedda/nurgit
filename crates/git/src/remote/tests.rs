use std::path::Path;
use std::process::Command;

use nurgit_testrepo::TestRepo;
use tempfile::TempDir;

use super::*;
use crate::coded::Coded;

fn code(e: GitError) -> String {
    e.coded().code.to_string()
}

fn git_in(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .expect("git");
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// A repository with 2 commits on `main`, pushed to a bare repository called `origin`.
struct Setup {
    local: TestRepo,
    bare: TempDir,
}

impl Setup {
    fn new() -> Setup {
        let bare = tempfile::tempdir().unwrap();
        git_in(bare.path(), &["init", "-q", "--bare", "-b", "main"]);
        let local = TestRepo::linear(2);
        let url = bare.path().to_string_lossy().into_owned();
        add_remote("git", local.path(), "origin", &url).unwrap();
        push("git", local.path(), None, false, &Net::default()).unwrap();
        Setup { local, bare }
    }

    fn url(&self) -> String {
        self.bare.path().to_string_lossy().into_owned()
    }

    fn server(&self, rev: &str) -> String {
        git_in(self.bare.path(), &["rev-parse", rev])
    }

    /// Another person's copy of the repository, on `main`.
    fn other(&self) -> TestRepo {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("other");
        let repo = TestRepo::create_in(&path);
        repo.git(&["remote", "add", "origin", &self.url()]);
        repo.git(&["fetch", "-q", "origin"]);
        repo.git(&["checkout", "-q", "-B", "main", "origin/main"]);
        // The folder lives as long as the test process: it is small and is the OS's temp folder.
        std::mem::forget(dir);
        repo
    }
}

fn head(r: &TestRepo) -> String {
    r.git(&["rev-parse", "HEAD"]).trim().to_string()
}

#[test]
fn remotes_are_listed_added_renamed_and_removed() {
    let r = TestRepo::linear(1);
    assert!(list_remotes("git", r.path()).unwrap().is_empty());
    add_remote("git", r.path(), "origin", "https://example.invalid/a.git").unwrap();
    add_remote("git", r.path(), "up.stream", "/srv/git/b").unwrap();
    r.git(&[
        "remote",
        "set-url",
        "--push",
        "origin",
        "ssh://git@example.invalid/a.git",
    ]);
    let list = list_remotes("git", r.path()).unwrap();
    assert_eq!(
        list,
        [
            Remote {
                name: "origin".into(),
                url: "https://example.invalid/a.git".into(),
                push_url: Some("ssh://git@example.invalid/a.git".into())
            },
            Remote {
                name: "up.stream".into(),
                url: "/srv/git/b".into(),
                push_url: None
            },
        ]
    );
    set_remote_url("git", r.path(), "up.stream", "/srv/git/c").unwrap();
    rename_remote("git", r.path(), "up.stream", "mirror").unwrap();
    let names: Vec<_> = list_remotes("git", r.path())
        .unwrap()
        .into_iter()
        .map(|x| (x.name, x.url))
        .collect();
    assert_eq!(names[0], ("mirror".to_string(), "/srv/git/c".to_string()));
    remove_remote("git", r.path(), "mirror").unwrap();
    assert_eq!(list_remotes("git", r.path()).unwrap().len(), 1);
}

#[test]
fn remote_names_and_addresses_are_checked() {
    let r = TestRepo::linear(1);
    for bad in ["", "-x", "a b", "a/b", "a..b"] {
        let e = add_remote("git", r.path(), bad, "/x").unwrap_err();
        assert_eq!(code(e), "err.ref.invalidName", "{bad:?}");
    }
    for bad in ["", "  ", "--upload-pack=evil", "a\nb"] {
        let e = add_remote("git", r.path(), "ok", bad).unwrap_err();
        assert_eq!(code(e), "err.remote.badUrl", "{bad:?}");
    }
    add_remote("git", r.path(), "ok", "/x").unwrap();
    assert_eq!(
        code(add_remote("git", r.path(), "ok", "/y").unwrap_err()),
        "err.remote.exists"
    );
    assert_eq!(
        code(remove_remote("git", r.path(), "nope").unwrap_err()),
        "err.remote.missing"
    );
    assert_eq!(
        code(rename_remote("git", r.path(), "nope", "z").unwrap_err()),
        "err.remote.missing"
    );
    assert_eq!(
        code(set_remote_url("git", r.path(), "nope", "/z").unwrap_err()),
        "err.remote.missing"
    );
}

#[test]
fn first_push_sends_the_branch_and_sets_the_upstream() {
    let s = Setup::new();
    assert_eq!(s.server("main"), head(&s.local));
    assert_eq!(
        s.local.git(&["config", "branch.main.remote"]).trim(),
        "origin"
    );
    // A second push of new commits goes to the same place.
    s.local.write("more.txt", "more\n");
    s.local.commit_all("more");
    push("git", s.local.path(), None, false, &Net::default()).unwrap();
    assert_eq!(s.server("main"), head(&s.local));
}

#[test]
fn push_refuses_a_detached_head_and_a_missing_remote() {
    let r = TestRepo::linear(2);
    assert_eq!(
        code(push("git", r.path(), None, false, &Net::default()).unwrap_err()),
        "err.remote.none"
    );
    assert_eq!(
        code(push("git", r.path(), Some("nope"), false, &Net::default()).unwrap_err()),
        "err.remote.missing"
    );
    r.git(&["switch", "--detach", "HEAD~1"]);
    assert_eq!(
        code(push("git", r.path(), None, false, &Net::default()).unwrap_err()),
        "err.push.detached"
    );
    let e = TestRepo::empty();
    assert_eq!(
        code(push("git", e.path(), None, false, &Net::default()).unwrap_err()),
        "err.history.noCommits"
    );
}

#[test]
fn push_with_several_remotes_and_no_origin_asks_which() {
    let r = TestRepo::linear(1);
    add_remote("git", r.path(), "a", "/nonexistent/a").unwrap();
    add_remote("git", r.path(), "b", "/nonexistent/b").unwrap();
    assert_eq!(
        code(push("git", r.path(), None, false, &Net::default()).unwrap_err()),
        "err.remote.choose"
    );
}

#[test]
fn rejected_push_and_the_safe_force() {
    let s = Setup::new();
    let other = s.other();
    other.write("theirs.txt", "theirs\n");
    other.commit_all("theirs");
    push("git", other.path(), None, false, &Net::default()).unwrap();

    s.local.write("mine.txt", "mine\n");
    s.local.commit_all("mine");
    let e = push("git", s.local.path(), None, false, &Net::default()).unwrap_err();
    assert_eq!(code(e), "err.push.rejected");
    // The lease protects what the local copy has not seen: still refused before a fetch.
    let e = push("git", s.local.path(), None, true, &Net::default()).unwrap_err();
    assert_eq!(code(e), "err.push.rejected");
    assert_eq!(s.server("main"), head(&other));

    fetch("git", s.local.path(), None, &Net::default()).unwrap();
    push("git", s.local.path(), None, true, &Net::default()).unwrap();
    assert_eq!(s.server("main"), head(&s.local));
}

#[test]
fn fetch_brings_new_branches_and_prunes_deleted_ones() {
    let s = Setup::new();
    let other = s.other();
    other.git(&["switch", "-q", "-c", "feat"]);
    other.write("f.txt", "f\n");
    other.commit_all("feat work");
    other.git(&["push", "-q", "origin", "feat"]);

    fetch("git", s.local.path(), Some("origin"), &Net::default()).unwrap();
    assert_eq!(
        s.local.git(&["rev-parse", "origin/feat"]).trim(),
        head(&other)
    );
    other.git(&["push", "-q", "origin", "--delete", "feat"]);
    fetch("git", s.local.path(), None, &Net::default()).unwrap();
    let (ok, _) = s
        .local
        .git_status(&["rev-parse", "--verify", "-q", "origin/feat"]);
    assert!(!ok, "the branch that is gone from the server is forgotten");
}

#[test]
fn fetch_without_remotes_or_with_a_wrong_name() {
    let r = TestRepo::linear(1);
    assert_eq!(
        code(fetch("git", r.path(), None, &Net::default()).unwrap_err()),
        "err.remote.none"
    );
    add_remote("git", r.path(), "origin", "/nonexistent").unwrap();
    assert_eq!(
        code(fetch("git", r.path(), Some("nope"), &Net::default()).unwrap_err()),
        "err.remote.missing"
    );
    // A real failure of git is shown as it is.
    let e = fetch("git", r.path(), None, &Net::default()).unwrap_err();
    assert!(matches!(e, GitError::Failed { .. }), "{e:?}");
}

#[test]
fn pull_moves_forward_and_refuses_when_the_history_diverged() {
    let s = Setup::new();
    let other = s.other();
    other.write("theirs.txt", "theirs\n");
    other.commit_all("theirs");
    push("git", other.path(), None, false, &Net::default()).unwrap();

    pull(
        "git",
        s.local.path(),
        PullMode::FastForwardOnly,
        &Net::default(),
    )
    .unwrap();
    assert_eq!(head(&s.local), head(&other));
    assert!(s.local.path().join("theirs.txt").exists());

    // Now both have a commit the other lacks.
    other.write("t2.txt", "t2\n");
    other.commit_all("theirs 2");
    push("git", other.path(), None, false, &Net::default()).unwrap();
    s.local.write("mine.txt", "mine\n");
    let mine = s.local.commit_all("mine");
    let e = pull(
        "git",
        s.local.path(),
        PullMode::FastForwardOnly,
        &Net::default(),
    )
    .unwrap_err();
    assert_eq!(code(e), "err.pull.diverged");
    assert_eq!(head(&s.local), mine, "nothing changed");
    assert_eq!(s.local.git(&["status", "--porcelain"]).trim(), "");
}

#[test]
fn pull_needs_an_upstream_and_a_branch() {
    let r = TestRepo::with_branch();
    assert_eq!(
        code(pull("git", r.path(), PullMode::FastForwardOnly, &Net::default()).unwrap_err()),
        "err.pull.noUpstream"
    );
    r.git(&["switch", "--detach", "HEAD"]);
    assert_eq!(
        code(pull("git", r.path(), PullMode::FastForwardOnly, &Net::default()).unwrap_err()),
        "err.pull.detached"
    );
}

#[test]
fn branches_and_tags_are_deleted_on_the_server() {
    let s = Setup::new();
    s.local.git(&["branch", "old"]);
    s.local.git(&["tag", "v1"]);
    s.local.git(&["push", "-q", "origin", "old", "v1"]);
    assert!(s.server("old").len() >= 40);

    delete_remote_branch("git", s.local.path(), "origin", "old", &Net::default()).unwrap();
    delete_remote_tag("git", s.local.path(), "origin", "v1", &Net::default()).unwrap();
    for rev in ["refs/heads/old", "refs/tags/v1"] {
        let out = Command::new("git")
            .args(["rev-parse", "--verify", "-q", rev])
            .current_dir(s.bare.path())
            .output()
            .unwrap();
        assert!(!out.status.success(), "{rev} is gone from the server");
    }
    assert_eq!(
        code(
            delete_remote_branch("git", s.local.path(), "nope", "old", &Net::default())
                .unwrap_err()
        ),
        "err.remote.missing"
    );
    assert_eq!(
        code(
            delete_remote_branch("git", s.local.path(), "origin", "-x", &Net::default())
                .unwrap_err()
        ),
        "err.ref.invalidName"
    );
}

#[cfg(unix)]
#[test]
fn a_slow_operation_can_be_cancelled() {
    let r = TestRepo::linear(1);
    add_remote(
        "git",
        r.path(),
        "slow",
        "ssh://nobody@example.invalid/repo.git",
    )
    .unwrap();
    // The "ssh" is a shell that sleeps: like a server that does not answer.
    let cancel = CancelToken::new();
    let net = Net {
        cancel: Some(cancel.clone()),
        env: vec![("GIT_SSH_COMMAND".into(), "sh -c 'sleep 30' --".into())],
    };
    let stopper = std::thread::spawn({
        let cancel = cancel.clone();
        move || {
            std::thread::sleep(std::time::Duration::from_millis(400));
            cancel.cancel();
        }
    });
    let start = std::time::Instant::now();
    let e = fetch("git", r.path(), None, &net).unwrap_err();
    stopper.join().unwrap();
    assert_eq!(e, GitError::Cancelled);
    assert!(start.elapsed() < std::time::Duration::from_secs(10));
}

#[test]
fn pull_can_merge_or_rebase_a_diverged_branch() {
    for (mode, parents) in [(PullMode::Merge, 2), (PullMode::Rebase, 1)] {
        let s = Setup::new();
        s.local.git(&["config", "user.name", "Tester"]);
        s.local
            .git(&["config", "user.email", "tester@example.invalid"]);
        let other = s.other();
        other.write("theirs.txt", "theirs\n");
        other.commit_all("theirs");
        push("git", other.path(), None, false, &Net::default()).unwrap();
        s.local.write("mine.txt", "mine\n");
        s.local.commit_all("mine");

        let out = pull("git", s.local.path(), mode, &Net::default()).unwrap();
        assert_eq!(out, Outcome::Done, "{mode:?}");
        let count = s
            .local
            .git(&["rev-list", "--parents", "-n", "1", "HEAD"])
            .split_whitespace()
            .count()
            - 1;
        assert_eq!(count, parents, "{mode:?}");
        assert!(
            s.local.path().join("theirs.txt").exists() && s.local.path().join("mine.txt").exists()
        );
        assert_eq!(
            pull("git", s.local.path(), mode, &Net::default()).unwrap(),
            Outcome::UpToDate
        );
    }
}

#[test]
fn pull_with_conflicts_leaves_the_operation_waiting() {
    let s = Setup::new();
    s.local.git(&["config", "user.name", "Tester"]);
    s.local
        .git(&["config", "user.email", "tester@example.invalid"]);
    let other = s.other();
    other.write("file.txt", "line 1\nline 2\nTHEIRS\n");
    other.commit_all("theirs edits file");
    push("git", other.path(), None, false, &Net::default()).unwrap();
    s.local.write("file.txt", "line 1\nline 2\nMINE\n");
    s.local.commit_all("mine edits file");
    assert_eq!(
        pull("git", s.local.path(), PullMode::Merge, &Net::default()).unwrap(),
        Outcome::Conflicts
    );
    assert_eq!(
        crate::merge::operation("git", s.local.path())
            .unwrap()
            .unwrap()
            .kind,
        crate::merge::OperationKind::Merge
    );
    // A second pull meanwhile is refused.
    let e = pull("git", s.local.path(), PullMode::Merge, &Net::default()).unwrap_err();
    assert_eq!(code(e), "err.op.inProgress");
    crate::merge::abort_operation("git", s.local.path()).unwrap();
    assert_eq!(s.local.git(&["status", "--porcelain"]).trim(), "");
}

#[test]
fn pull_squash_stages_the_upstream_changes_without_committing() {
    let s = Setup::new();
    s.local.git(&["config", "user.name", "Tester"]);
    s.local
        .git(&["config", "user.email", "tester@example.invalid"]);
    let other = s.other();
    other.write("theirs.txt", "theirs\n");
    other.commit_all("theirs");
    push("git", other.path(), None, false, &Net::default()).unwrap();
    s.local.write("mine.txt", "mine\n");
    s.local.commit_all("mine");
    let before = s.local.git(&["rev-parse", "HEAD"]);

    let out = pull("git", s.local.path(), PullMode::Squash, &Net::default()).unwrap();
    assert_eq!(out, Outcome::Done);
    assert_eq!(s.local.git(&["rev-parse", "HEAD"]), before);
    assert!(s
        .local
        .git(&["status", "--porcelain"])
        .contains("A  theirs.txt"));
}

#[test]
fn pull_squash_with_conflicts_is_undone() {
    let s = Setup::new();
    s.local.git(&["config", "user.name", "Tester"]);
    s.local
        .git(&["config", "user.email", "tester@example.invalid"]);
    let other = s.other();
    other.write("file.txt", "line 1\nline 2\nTHEIRS\n");
    other.commit_all("theirs edits file");
    push("git", other.path(), None, false, &Net::default()).unwrap();
    s.local.write("file.txt", "line 1\nline 2\nMINE\n");
    s.local.commit_all("mine edits file");
    let e = pull("git", s.local.path(), PullMode::Squash, &Net::default()).unwrap_err();
    assert_eq!(code(e), "err.merge.squashConflicts");
    assert_eq!(s.local.git(&["status", "--porcelain"]).trim(), "");
}

#[test]
fn the_secret_of_an_address_is_not_listed() {
    let r = TestRepo::empty();
    r.git(&[
        "remote",
        "add",
        "origin",
        "https://ada:pw@example.com/r.git",
    ]);
    r.git(&[
        "remote",
        "add",
        "tok",
        "https://ghp_secret@example.com/t.git",
    ]);
    r.git(&["remote", "add", "ssh", "ssh://git@example.com/s.git"]);
    let list = list_remotes("git", r.path()).unwrap();
    let url = |n: &str| list.iter().find(|x| x.name == n).unwrap().url.clone();
    assert_eq!(url("origin"), "https://ada:***@example.com/r.git");
    assert_eq!(url("tok"), "https://***@example.com/t.git");
    assert_eq!(url("ssh"), "ssh://git@example.com/s.git");
    // The configuration of git still has the real one: only what is shown is changed.
    assert!(r.git(&["config", "remote.origin.url"]).contains("pw@"));
}

#[test]
fn a_tag_is_pushed_to_the_remote_that_is_chosen() {
    let s = Setup::new();
    s.local.git(&["tag", "v1"]);
    s.local.git(&["tag", "-a", "-m", "second", "v2", "HEAD~1"]);
    // Nothing of the tags is on the server yet.
    let on_server = Command::new("git")
        .args(["rev-parse", "--verify", "-q", "refs/tags/v1"])
        .current_dir(s.bare.path())
        .output()
        .unwrap();
    assert!(!on_server.status.success());
    push_tag("git", s.local.path(), "origin", "v1", &Net::default()).unwrap();
    push_tag("git", s.local.path(), "origin", "v2", &Net::default()).unwrap();
    assert_eq!(
        s.server("refs/tags/v1"),
        s.local.git(&["rev-parse", "v1"]).trim()
    );
    // An annotated tag arrives as itself: its own object, not the commit.
    assert_eq!(
        s.server("refs/tags/v2"),
        s.local.git(&["rev-parse", "v2"]).trim()
    );
    // The same tag again is not an error: there is nothing to send.
    push_tag("git", s.local.path(), "origin", "v1", &Net::default()).unwrap();
}

#[test]
fn a_tag_that_is_on_the_server_on_another_commit_is_refused_not_moved() {
    let s = Setup::new();
    s.local.git(&["tag", "v1"]);
    push_tag("git", s.local.path(), "origin", "v1", &Net::default()).unwrap();
    let before = s.server("refs/tags/v1");
    s.local.git(&["tag", "-f", "v1", "HEAD~1"]);
    assert_eq!(
        code(push_tag("git", s.local.path(), "origin", "v1", &Net::default()).unwrap_err()),
        "err.push.tagExists"
    );
    assert_eq!(s.server("refs/tags/v1"), before, "the server keeps its tag");
}

#[test]
fn pushing_a_tag_checks_the_name_the_remote_and_that_the_tag_exists() {
    let s = Setup::new();
    s.local.git(&["tag", "v1"]);
    let code_of = |remote: &str, name: &str| {
        code(push_tag("git", s.local.path(), remote, name, &Net::default()).unwrap_err())
    };
    assert_eq!(code_of("origin", "-x"), "err.ref.invalidName");
    assert_eq!(code_of("nope", "v1"), "err.remote.missing");
    assert_eq!(code_of("origin", "ghost"), "err.tag.missing");
}

#[test]
fn a_branch_is_made_to_follow_a_remote_branch_and_to_stop() {
    let s = Setup::new();
    s.local.git(&["branch", "topic"]);
    s.local.git(&["push", "-q", "origin", "topic"]);
    s.local.git(&["fetch", "-q", "origin"]);
    let upstream_of = |name: &str| {
        crate::refs::list_refs("git", s.local.path())
            .unwrap()
            .branches
            .into_iter()
            .find(|b| b.name == name)
            .unwrap()
            .upstream
    };
    assert_eq!(
        upstream_of("topic"),
        None,
        "pushed by hand: it follows nothing"
    );
    set_upstream("git", s.local.path(), "topic", Some("origin/topic")).unwrap();
    assert_eq!(upstream_of("topic").as_deref(), Some("origin/topic"));
    // Another one, with another name, replaces it.
    set_upstream("git", s.local.path(), "topic", Some("origin/main")).unwrap();
    assert_eq!(upstream_of("topic").as_deref(), Some("origin/main"));
    set_upstream("git", s.local.path(), "topic", None).unwrap();
    assert_eq!(upstream_of("topic"), None);
    // `main` follows what the first push set.
    assert_eq!(upstream_of("main").as_deref(), Some("origin/main"));
}

#[test]
fn only_an_existing_remote_branch_can_be_followed_and_only_an_existing_branch_follows() {
    let s = Setup::new();
    s.local.git(&["branch", "topic"]);
    let code_of = |branch: &str, up: Option<&str>| {
        code(set_upstream("git", s.local.path(), branch, up).unwrap_err())
    };
    // A local branch, one that is not there, the pointer of the remote, an option.
    assert_eq!(code_of("topic", Some("main")), "err.upstream.notRemote");
    assert_eq!(
        code_of("topic", Some("origin/ghost")),
        "err.upstream.notRemote"
    );
    s.local.git(&["remote", "set-head", "origin", "main"]);
    assert_eq!(
        code_of("topic", Some("origin/HEAD")),
        "err.upstream.notRemote"
    );
    assert_eq!(code_of("topic", Some("--delete")), "err.upstream.notRemote");
    assert_eq!(code_of("ghost", Some("origin/main")), "err.branch.missing");
    assert_eq!(code_of("-x", Some("origin/main")), "err.ref.invalidName");
    // Stopping what does not follow anything is told, not ignored.
    assert_eq!(code_of("topic", None), "err.upstream.none");
}

#[test]
fn any_branch_is_pushed_to_the_branch_and_remote_that_are_chosen() {
    let s = Setup::new();
    let second = tempfile::tempdir().unwrap();
    git_in(second.path(), &["init", "-q", "--bare", "-b", "main"]);
    let url = second.path().to_string_lossy().into_owned();
    add_remote("git", s.local.path(), "backup", &url).unwrap();
    // A branch that is not the current one, with a commit of its own.
    s.local.git(&["switch", "-q", "-c", "work"]);
    s.local.write("work.txt", "work\n");
    let work = s.local.commit_all("work");
    s.local.git(&["switch", "-q", "main"]);

    let net = Net::default();
    push_to(
        "git",
        s.local.path(),
        "work",
        "backup",
        "team/work",
        false,
        &net,
    )
    .unwrap();
    assert_eq!(git_in(second.path(), &["rev-parse", "team/work"]), work);
    let (follows, _) = s.local.git_status(&["config", "branch.work.remote"]);
    assert!(!follows, "it was not asked to follow it");

    push_to("git", s.local.path(), "work", "origin", "work2", true, &net).unwrap();
    assert_eq!(s.server("work2"), work);
    let up = s
        .local
        .git(&["rev-parse", "--abbrev-ref", "work@{upstream}"]);
    assert_eq!(up.trim(), "origin/work2");
    assert_ne!(s.server("main"), work, "main was not touched");
}

#[test]
fn a_push_to_a_branch_with_other_commits_is_refused() {
    let s = Setup::new();
    let other = s.other();
    other.write("theirs.txt", "theirs\n");
    other.commit_all("theirs");
    push("git", other.path(), None, false, &Net::default()).unwrap();
    s.local.git(&["switch", "-q", "-c", "work"]);
    s.local.write("mine.txt", "mine\n");
    s.local.commit_all("mine");
    let to = |branch: &str, remote: &str, target: &str| {
        let r = push_to(
            "git",
            s.local.path(),
            branch,
            remote,
            target,
            true,
            &Net::default(),
        );
        code(r.unwrap_err())
    };
    assert_eq!(to("work", "origin", "main"), "err.push.targetRejected");
    assert_eq!(s.server("main"), head(&other));
    assert_eq!(to("nope", "origin", "main"), "err.branch.missing");
    assert_eq!(to("work", "nope", "main"), "err.remote.missing");
    for bad in ["", "-x", "a b", "a:b"] {
        assert_eq!(to("work", "origin", bad), "err.ref.invalidName", "{bad:?}");
    }
}

#[test]
fn where_the_push_goes_is_the_same_name_unless_git_is_set_otherwise() {
    let s = Setup::new();
    let target = || push_target("git", s.local.path()).unwrap();
    assert_eq!(target().as_deref(), Some("origin/main"));
    s.local.git(&["switch", "-q", "-c", "work"]);
    assert_eq!(target(), None);
    s.local
        .git(&["branch", "-q", "--set-upstream-to=origin/main"]);
    s.local.write("work.txt", "work\n");
    let work = s.local.commit_all("work");
    for (setting, says, branch) in [
        ("simple", "origin/work", "work"),
        ("upstream", "origin/main", "main"),
    ] {
        s.local.git(&["config", "push.default", setting]);
        assert_eq!(target().as_deref(), Some(says));
        // What is said is what the push does.
        push("git", s.local.path(), None, false, &Net::default()).unwrap();
        assert_eq!(s.server(branch), work, "{setting}");
    }
}

#[cfg(unix)]
#[test]
fn a_push_that_the_server_refuses_says_why_and_not_its_progress() {
    use std::os::unix::fs::PermissionsExt;
    let s = Setup::new();
    let hook = s.bare.path().join("hooks/pre-receive");
    std::fs::create_dir_all(hook.parent().unwrap()).unwrap();
    std::fs::write(&hook, "#!/bin/sh\necho 'the file is too big' >&2\nexit 1\n").unwrap();
    std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
    for i in 0..30 {
        s.local.write(&format!("f{i}.txt"), &format!("{i}\n"));
    }
    s.local.commit_all("many");
    let e = push("git", s.local.path(), None, false, &Net::default()).unwrap_err();
    let said = e.coded().params["stderr"].to_string();
    assert!(said.contains("the file is too big"), "{said}");
    assert!(said.contains("pre-receive hook declined"), "{said}");
    assert!(!said.contains("objects") && !said.contains('%'), "{said}");
}
