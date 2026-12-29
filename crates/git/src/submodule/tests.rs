use nurgit_testrepo::TestRepo;

use super::*;
use crate::coded::Coded;
use crate::commit::commit;
use crate::compare::compare_file_diff;
use crate::file_diff::{file_diff_for_path, Area};
use crate::history::commit_file_diff;
use crate::stage::{discard, stage};

/// git refuses the submodules that are on the disk of the same computer: the tests have no other server.
fn net() -> Net {
    Net {
        cancel: None,
        env: vec![("GIT_ALLOW_PROTOCOL".into(), "file".into())],
    }
}

fn identity(dir: &Path) {
    for (k, v) in [
        ("user.name", "Tester"),
        ("user.email", "tester@example.invalid"),
    ] {
        run_git("git", Some(dir), &["config", k, v]).unwrap();
    }
}

/// A library with three commits, and a repository that has it in `libs/one` at the last of them (committed).
fn with_submodule() -> (TestRepo, TestRepo) {
    let lib = TestRepo::linear(3);
    let repo = TestRepo::linear(1);
    identity(repo.path());
    let url = lib.path().display().to_string();
    add_submodule("git", repo.path(), &url, "libs/one", &net()).unwrap();
    commit("git", repo.path(), "Add the library", false).unwrap();
    (repo, lib)
}

fn only(repo: &Path) -> Submodule {
    let mut all = list_submodules("git", repo).unwrap();
    assert_eq!(all.len(), 1, "{all:?}");
    all.remove(0)
}

fn at(dir: &Path, rev: &str) -> String {
    text(
        &run_git("git", Some(dir), &["rev-parse", rev])
            .unwrap()
            .stdout,
    )
    .trim()
    .to_string()
}

fn code(e: GitError) -> String {
    e.coded().code.to_string()
}

#[test]
fn a_repository_without_submodules_has_none() {
    let repo = TestRepo::linear(1);
    assert!(list_submodules("git", repo.path()).unwrap().is_empty());
}

#[test]
fn adding_one_stages_it_and_lists_it() {
    let (repo, lib) = with_submodule();
    let m = only(repo.path());
    assert_eq!(
        (m.path.as_str(), m.state),
        ("libs/one", SubmoduleState::Current)
    );
    assert_eq!(m.head.as_deref(), Some(at(lib.path(), "HEAD").as_str()));
    assert_eq!(m.head, m.recorded);
}

#[test]
fn a_clone_has_it_missing_until_it_is_downloaded() {
    let (repo, _lib) = with_submodule();
    let dir = tempfile::tempdir().unwrap();
    let copy = dir.path().join("copy");
    let url = repo.path().display().to_string();
    crate::create::clone_repository("git", &url, &copy, &Net::default()).unwrap();
    let m = only(&copy);
    assert_eq!((m.state, m.head), (SubmoduleState::Missing, None));
    // Without the permission of the tests: the reason is said in words.
    let e = update_submodules("git", &copy, None, &Net::default()).unwrap_err();
    assert_eq!(code(e), "err.submodule.localAddress");
    update_submodules("git", &copy, None, &net()).unwrap();
    assert_eq!(only(&copy).state, SubmoduleState::Current);
    assert!(copy.join("libs/one/file.txt").exists());
}

#[test]
fn one_at_another_commit_is_moved_and_update_takes_it_back() {
    let (repo, _lib) = with_submodule();
    let sub = repo.path().join("libs/one");
    let last = at(&sub, "HEAD");
    run_git("git", Some(&sub), &["checkout", "-q", "HEAD~2"]).unwrap();
    let m = only(repo.path());
    assert_eq!(m.state, SubmoduleState::Moved);
    assert_ne!(m.head, m.recorded);
    // The difference says from where to where, and what it takes away.
    let FileDiff::Submodule {
        from,
        to,
        commits,
        listed,
        dirty,
        more,
    } = file_diff_for_path("git", repo.path(), "libs/one", Area::Unstaged).unwrap()
    else {
        panic!("not a submodule")
    };
    assert_eq!((from.as_ref(), to.as_ref()), (Some(&last), m.head.as_ref()));
    assert_eq!(
        (commits.len(), listed, dirty, more),
        (2, true, false, false)
    );
    assert!(commits.iter().all(|c| !c.added && !c.subject.is_empty()));
    // git restore does nothing on it: it is refused, not ignored.
    let e = discard("git", repo.path(), &["libs/one".into()]).unwrap_err();
    assert_eq!(code(e), "err.submodule.discard");
    update_submodules("git", repo.path(), Some("libs/one"), &net()).unwrap();
    assert_eq!(only(repo.path()).state, SubmoduleState::Current);
}

#[test]
fn changes_in_it_that_are_not_committed_are_told() {
    let (repo, _lib) = with_submodule();
    std::fs::write(repo.path().join("libs/one/file.txt"), "changed\n").unwrap();
    assert_eq!(only(repo.path()).state, SubmoduleState::Current);
    assert!(matches!(
        file_diff_for_path("git", repo.path(), "libs/one", Area::Unstaged).unwrap(),
        FileDiff::Submodule { dirty: true, .. }
    ));
}

#[test]
fn advancing_takes_the_last_commit_of_the_server_and_history_shows_it() {
    let (repo, lib) = with_submodule();
    let before = at(repo.path(), "HEAD");
    lib.write("new.txt", "new\n");
    let newest = lib.commit_all("Something new");
    advance_submodule("git", repo.path(), "libs/one", &net()).unwrap();
    let m = only(repo.path());
    assert_eq!(
        (m.state, m.head.as_deref()),
        (SubmoduleState::Moved, Some(newest.as_str()))
    );
    stage("git", repo.path(), &["libs/one".into()]).unwrap();
    let staged = file_diff_for_path("git", repo.path(), "libs/one", Area::Staged).unwrap();
    commit("git", repo.path(), "Update the library", false).unwrap();
    let head = at(repo.path(), "HEAD");
    let in_commit = commit_file_diff("git", repo.path(), &head, "libs/one", None).unwrap();
    let compared = compare_file_diff("git", repo.path(), &before, &head, "libs/one", None).unwrap();
    for diff in [staged, in_commit, compared] {
        let FileDiff::Submodule { to, commits, .. } = diff else {
            panic!("not a submodule: {diff:?}")
        };
        assert_eq!(to.as_deref(), Some(newest.as_str()));
        assert_eq!(commits.len(), 1);
        assert!(commits[0].added);
        assert_eq!(commits[0].subject, "Something new");
    }
    // The commit that added it: there was nothing before.
    assert!(matches!(
        commit_file_diff("git", repo.path(), &before, "libs/one", None).unwrap(),
        FileDiff::Submodule {
            from: None,
            to: Some(_),
            ..
        }
    ));
}

#[test]
fn a_commit_that_was_never_pushed_has_its_own_error() {
    let (repo, _lib) = with_submodule();
    let sub = repo.path().join("libs/one");
    identity(&sub);
    run_git(
        "git",
        Some(&sub),
        &["commit", "-q", "--allow-empty", "-m", "local"],
    )
    .unwrap();
    stage("git", repo.path(), &["libs/one".into()]).unwrap();
    commit("git", repo.path(), "Point to it", false).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let copy = dir.path().join("copy");
    let url = repo.path().display().to_string();
    crate::create::clone_repository("git", &url, &copy, &Net::default()).unwrap();
    let e = update_submodules("git", &copy, None, &net()).unwrap_err();
    assert_eq!(code(e), "err.submodule.commitNotOnServer");
}

#[test]
fn removing_one_stages_it_and_refuses_to_lose_changes() {
    let (repo, _lib) = with_submodule();
    let file = repo.path().join("libs/one/file.txt");
    let kept = std::fs::read(&file).unwrap();
    std::fs::write(&file, "changed\n").unwrap();
    assert!(remove_submodule("git", repo.path(), "libs/one").is_err());
    assert!(file.exists());
    std::fs::write(&file, kept).unwrap();
    remove_submodule("git", repo.path(), "libs/one").unwrap();
    assert!(list_submodules("git", repo.path()).unwrap().is_empty());
    assert!(!repo.path().join("libs/one").exists());
    let (ok, _) = repo.git_status(&["config", "--local", "submodule.libs/one.url"]);
    assert!(!ok, "its configuration is still there");
}

#[test]
fn syncing_copies_the_new_address() {
    let (repo, _lib) = with_submodule();
    repo.git(&[
        "config",
        "-f",
        ".gitmodules",
        "submodule.libs/one.url",
        "https://example.invalid/x.git",
    ]);
    sync_submodule("git", repo.path(), "libs/one").unwrap();
    let url = run_git(
        "git",
        Some(&repo.path().join("libs/one")),
        &["remote", "get-url", "origin"],
    );
    assert_eq!(
        text(&url.unwrap().stdout).trim(),
        "https://example.invalid/x.git"
    );
}

#[test]
fn what_is_not_a_submodule_or_not_a_place_for_one_is_refused() {
    let (repo, lib) = with_submodule();
    let e = update_submodules("git", repo.path(), Some("file.txt"), &net()).unwrap_err();
    assert_eq!(code(e), "err.submodule.unknown");
    let url = lib.path().display().to_string();
    for path in ["", "../out", "/tmp/out", "-x", "a/../../b"] {
        let e = add_submodule("git", repo.path(), &url, path, &net()).unwrap_err();
        assert_eq!(code(e), "err.submodule.path", "{path:?}");
    }
    for url in ["", "--upload-pack=x", "ext::sh -c id"] {
        let e = add_submodule("git", repo.path(), url, "libs/two", &net()).unwrap_err();
        assert_eq!(code(e), "err.remote.badUrl", "{url:?}");
    }
}
