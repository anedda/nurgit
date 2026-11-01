use nurgit_testrepo::TestRepo;

use super::*;
use crate::coded::Coded;

fn oid(repo: &TestRepo, rev: &str) -> String {
    repo.git(&["rev-parse", rev]).trim().to_string()
}

#[test]
fn the_branches_and_tags_that_can_reach_a_commit() {
    let r = TestRepo::with_branch(); // main: 3 commits; feature: leaves it after the second one, with two of its own
    r.git(&["tag", "v1", "main~2"]);
    r.git(&["tag", "-a", "-m", "second", "v2", "main~1"]);
    let first = refs_containing("git", r.path(), &oid(&r, "main~2")).unwrap();
    assert_eq!(first.branches, ["feature", "main"]);
    assert_eq!(first.current.as_deref(), Some("main"));
    assert_eq!(first.tags, ["v1", "v2"]);
    assert_eq!(first.more, 0);
    // The tip of `feature` is in `feature` only; the tip of `main`, in `main` only.
    let on_feature = refs_containing("git", r.path(), &oid(&r, "feature")).unwrap();
    assert_eq!(on_feature.branches, ["feature"]);
    assert_eq!(
        on_feature.current, None,
        "main is the one checked out and it has not got it"
    );
    assert!(on_feature.tags.is_empty());
    let on_main = refs_containing("git", r.path(), &oid(&r, "main")).unwrap();
    assert_eq!(on_main.branches, ["main"]);
}

#[test]
fn the_remote_branches_are_listed_with_their_remote_and_the_pointer_is_not_one() {
    let r = TestRepo::with_branch();
    let tip = oid(&r, "main");
    r.git(&["update-ref", "refs/remotes/origin/main", &tip]);
    r.git(&[
        "update-ref",
        "refs/remotes/origin/feature/x",
        &oid(&r, "feature"),
    ]);
    r.git(&[
        "symbolic-ref",
        "refs/remotes/origin/HEAD",
        "refs/remotes/origin/main",
    ]);
    let found = refs_containing("git", r.path(), &oid(&r, "main~1")).unwrap();
    assert_eq!(found.remotes, ["origin/feature/x", "origin/main"]);
    let only_main = refs_containing("git", r.path(), &tip).unwrap();
    assert_eq!(only_main.remotes, ["origin/main"]);
}

#[test]
fn what_is_past_the_limit_is_counted_and_not_listed() {
    let r = TestRepo::linear(2);
    for n in 0..5 {
        r.git(&["branch", &format!("b{n}")]);
    }
    let found = refs_containing_up_to("git", r.path(), &oid(&r, "HEAD"), 3).unwrap();
    // main and the five branches are six names; three are kept.
    assert_eq!(found.branches.len(), 3);
    assert_eq!(found.more, 3);
}

#[test]
fn only_a_commit_id_is_asked_and_one_that_is_not_there_is_an_error() {
    let r = TestRepo::linear(1);
    assert_eq!(
        refs_containing("git", r.path(), "HEAD")
            .unwrap_err()
            .coded()
            .code,
        "err.history.badId"
    );
    assert!(refs_containing("git", r.path(), &"0".repeat(40)).is_err());
}

#[test]
fn a_commit_that_no_branch_has_gives_empty_lists() {
    let r = TestRepo::linear(1);
    r.git(&["switch", "-q", "--detach"]);
    r.write("lost.txt", "x\n");
    let lost = r.commit_all("lost");
    r.git(&["switch", "-q", "main"]);
    let found = refs_containing("git", r.path(), &lost).unwrap();
    assert!(found.branches.is_empty() && found.remotes.is_empty() && found.tags.is_empty());
    assert_eq!(found.current, None);
}
