use nurgit_testrepo::TestRepo;

use super::*;

fn rev(r: &TestRepo, what: &str) -> String {
    r.git(&["rev-parse", what]).trim().to_string()
}

#[test]
fn it_lists_where_head_has_been_newest_first() {
    let r = TestRepo::linear(3);
    let before = rev(&r, "HEAD");
    r.git(&["reset", "--hard", "HEAD~2"]);
    let log = reflog("git", r.path()).unwrap();
    assert!(!log.truncated);
    // The reset is the newest; the three commits are behind it.
    assert!(log.entries[0].action.starts_with("reset: moving to"));
    assert_eq!(log.entries[0].index, 0);
    assert_eq!(log.entries[0].oid, rev(&r, "HEAD"));
    assert_eq!(log.entries[1].index, 1);
    assert_eq!(log.entries[1].oid, before);
    assert!(log.entries[1].action.starts_with("commit"));
    assert_eq!(log.entries.len(), 4);
}

#[test]
fn a_commit_lost_by_a_reset_is_still_in_it_with_its_subject() {
    let r = TestRepo::empty();
    r.write("a.txt", "1\n");
    r.commit_all("keep me");
    r.write("a.txt", "2\n");
    r.commit_all("work that will be lost");
    let lost = rev(&r, "HEAD");
    r.git(&["reset", "--hard", "HEAD~1"]);
    let log = reflog("git", r.path()).unwrap();
    let found = log.entries.iter().find(|e| e.oid == lost).unwrap();
    assert_eq!(found.subject, "work that will be lost");
    assert!(found.time > 0);
}

#[test]
fn moves_between_branches_are_there_too() {
    let r = TestRepo::with_branch();
    r.git(&["switch", "-q", "main"]);
    let log = reflog("git", r.path()).unwrap();
    assert!(log
        .entries
        .iter()
        .any(|e| e.action.starts_with("checkout: moving from")));
}

#[test]
fn a_long_reflog_is_cut_and_says_so() {
    let r = TestRepo::linear(5);
    let log = reflog_limited("git", r.path(), 2).unwrap();
    assert_eq!(log.entries.len(), 2);
    assert!(log.truncated);
}

#[test]
fn a_repository_without_commits_has_an_empty_reflog() {
    let r = TestRepo::empty();
    let log = reflog("git", r.path()).unwrap();
    assert!(log.entries.is_empty());
}
