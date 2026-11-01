use nurgit_diff::RowKind;
use nurgit_testrepo::TestRepo;

use super::*;
use crate::coded::Coded;
use crate::file_diff::FileDiff;

fn rev(r: &TestRepo, what: &str) -> String {
    r.git(&["rev-parse", what]).trim().to_string()
}

/// Three commits on `main`: `base`, then `middle` (changes a, adds b, renames r), then `last` (removes b, adds c).
fn repo() -> TestRepo {
    let r = TestRepo::empty();
    r.git(&["config", "user.name", "Tester"]);
    r.git(&["config", "user.email", "tester@example.invalid"]);
    r.write("a.txt", "one\ntwo\n");
    r.write("r-old.txt", "1\n2\n3\n4\n5\n6\n");
    r.commit_all("base");
    r.write("a.txt", "one\nTWO\n");
    r.write("b.txt", "bee\n");
    std::fs::rename(r.path().join("r-old.txt"), r.path().join("r-new.txt")).unwrap();
    r.commit_all("middle");
    std::fs::remove_file(r.path().join("b.txt")).unwrap();
    r.write("c.txt", "sea\n");
    r.commit_all("last");
    r
}

fn letters(c: &Comparison) -> Vec<(char, String)> {
    let mut v: Vec<_> = c.files.iter().map(|f| (f.status, f.path.clone())).collect();
    v.sort();
    v
}

#[test]
fn it_lists_what_differs_between_two_commits() {
    let r = repo();
    let (base, last) = (rev(&r, "HEAD~2"), rev(&r, "HEAD"));
    let c = compare_commits("git", r.path(), &base, &last).unwrap();
    assert_eq!(
        (c.from.as_str(), c.to.as_str()),
        (base.as_str(), last.as_str())
    );
    // b.txt came and went: it is not in the result at all.
    assert_eq!(
        letters(&c),
        [
            ('A', "c.txt".to_string()),
            ('M', "a.txt".to_string()),
            ('R', "r-new.txt".to_string())
        ]
    );
    let renamed = c.files.iter().find(|f| f.status == 'R').unwrap();
    assert_eq!(renamed.orig_path.as_deref(), Some("r-old.txt"));
}

#[test]
fn the_older_commit_is_the_start_whatever_the_order() {
    let r = repo();
    let (base, last) = (rev(&r, "HEAD~2"), rev(&r, "HEAD"));
    let forward = compare_commits("git", r.path(), &base, &last).unwrap();
    let backward = compare_commits("git", r.path(), &last, &base).unwrap();
    assert_eq!(forward, backward);
}

#[test]
fn abbreviated_ids_become_full_ones() {
    let r = repo();
    let (base, last) = (rev(&r, "HEAD~2"), rev(&r, "HEAD"));
    let c = compare_commits("git", r.path(), &base[..8], &last[..8]).unwrap();
    assert_eq!((c.from, c.to), (base, last));
}

#[test]
fn commits_of_two_branches_keep_the_order_given() {
    let r = repo();
    r.git(&["switch", "-q", "-c", "side", "HEAD~2"]);
    r.write("side.txt", "s\n");
    r.commit_all("side");
    let (side, main) = (rev(&r, "side"), rev(&r, "main"));
    let c = compare_commits("git", r.path(), &side, &main).unwrap();
    assert_eq!(
        (c.from.as_str(), c.to.as_str()),
        (side.as_str(), main.as_str())
    );
    assert!(letters(&c).contains(&('D', "side.txt".to_string())));
    let c = compare_commits("git", r.path(), &main, &side).unwrap();
    assert_eq!(c.from, main);
}

#[test]
fn the_same_commit_has_no_differences() {
    let r = repo();
    let head = rev(&r, "HEAD");
    assert!(compare_commits("git", r.path(), &head, &head)
        .unwrap()
        .files
        .is_empty());
}

#[test]
fn only_commit_ids_reach_git() {
    let r = repo();
    let head = rev(&r, "HEAD");
    for bad in ["--output=x", "main", "HEAD~1", ""] {
        let e = compare_commits("git", r.path(), bad, &head).unwrap_err();
        assert_eq!(e.coded().code, "err.history.badId", "{bad}");
    }
    let missing = "0".repeat(40);
    assert!(compare_commits("git", r.path(), &missing, &head).is_err());
}

fn rows(d: FileDiff) -> Vec<nurgit_diff::Row> {
    match d {
        FileDiff::Text { rows, .. } => rows,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_file_is_compared_between_the_two_commits() {
    let r = repo();
    let (base, last) = (rev(&r, "HEAD~2"), rev(&r, "HEAD"));
    let changed = rows(compare_file_diff("git", r.path(), &base, &last, "a.txt", None).unwrap());
    assert!(changed.iter().any(|x| x.kind != RowKind::Equal));
    assert!(changed.iter().any(|x| x.kind == RowKind::Equal));
    let added = rows(compare_file_diff("git", r.path(), &base, &last, "c.txt", None).unwrap());
    assert!(added.iter().all(|x| x.kind == RowKind::RightOnly));
    let renamed = rows(
        compare_file_diff(
            "git",
            r.path(),
            &base,
            &last,
            "r-new.txt",
            Some("r-old.txt"),
        )
        .unwrap(),
    );
    assert!(renamed.iter().all(|x| x.kind == RowKind::Equal));
    // A file that is gone at the end shows only what was lost.
    let middle = rev(&r, "HEAD~1");
    let gone = rows(compare_file_diff("git", r.path(), &middle, &last, "b.txt", None).unwrap());
    assert!(gone.iter().all(|x| x.kind == RowKind::LeftOnly));
}
