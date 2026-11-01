use nurgit_testrepo::TestRepo;

use super::*;
use crate::coded::Coded;

fn rev(r: &TestRepo, what: &str) -> String {
    r.git(&["rev-parse", what]).trim().to_string()
}

/// `a.txt` is made, edited, renamed to `b.txt`, edited and deleted; `other.txt` is touched in between.
fn repo() -> TestRepo {
    let r = TestRepo::empty();
    r.git(&["config", "user.name", "Tester"]);
    r.git(&["config", "user.email", "tester@example.invalid"]);
    r.write("a.txt", "1\n2\n3\n4\n5\n6\n7\n8\n");
    r.commit_all("make a");
    r.write("other.txt", "x\n");
    r.commit_all("other");
    r.write("a.txt", "1\n2\n3\n4\n5\n6\n7\n8\n9\n");
    r.commit_all("edit a");
    r.git(&["mv", "a.txt", "b.txt"]);
    r.commit_all("rename to b");
    r.write("b.txt", "1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n");
    r.commit_all("edit b");
    r
}

fn subjects(h: &FileHistory) -> Vec<&str> {
    h.commits.iter().map(|c| c.subject.as_str()).collect()
}

#[test]
fn only_the_commits_of_the_file_come_back_through_the_rename() {
    let r = repo();
    let h = file_history("git", r.path(), "b.txt").unwrap();
    assert_eq!(
        subjects(&h),
        ["edit b", "rename to b", "edit a", "make a"],
        "other.txt is not in it"
    );
    assert!(!h.truncated);
    let statuses: Vec<char> = h.commits.iter().map(|c| c.status).collect();
    assert_eq!(statuses, ['M', 'R', 'M', 'A']);
}

#[test]
fn every_commit_has_the_name_the_file_had_then() {
    let r = repo();
    let h = file_history("git", r.path(), "b.txt").unwrap();
    let paths: Vec<&str> = h.commits.iter().map(|c| c.path.as_str()).collect();
    assert_eq!(paths, ["b.txt", "b.txt", "a.txt", "a.txt"]);
    let renamed = &h.commits[1];
    assert_eq!(renamed.orig_path.as_deref(), Some("a.txt"));
    assert_eq!(renamed.author.name, "Test Author");
    assert_eq!(renamed.oid, rev(&r, "HEAD~1"));
}

#[test]
fn a_deleted_file_has_its_history_and_a_path_without_one_has_none() {
    let r = repo();
    std::fs::remove_file(r.path().join("b.txt")).unwrap();
    r.commit_all("delete b");
    let h = file_history("git", r.path(), "b.txt").unwrap();
    assert_eq!(h.commits[0].subject, "delete b");
    assert_eq!(h.commits[0].status, 'D');
    assert!(file_history("git", r.path(), "nothing.txt")
        .unwrap()
        .commits
        .is_empty());
}

#[test]
fn a_long_history_is_cut_and_says_so() {
    let r = repo();
    let h = history_limited("git", r.path(), "b.txt", 2).unwrap();
    assert_eq!(subjects(&h), ["edit b", "rename to b"]);
    assert!(h.truncated);
}

#[test]
fn a_name_that_looks_like_an_option_or_a_pattern_is_a_file_name() {
    let r = repo();
    // Straight into the index: a name with `*` cannot be created on the disk of Windows.
    r.add_to_index("--oneline", "a file called like an option\n");
    r.add_to_index("*.txt", "a file called like a pattern\n");
    r.git(&["commit", "-q", "-m", "odd names"]);
    let h = file_history("git", r.path(), "--oneline").unwrap();
    assert_eq!(subjects(&h), ["odd names"]);
    let h = file_history("git", r.path(), "*.txt").unwrap();
    assert_eq!(subjects(&h), ["odd names"], "no glob");
}

#[test]
fn a_file_goes_back_to_a_version_without_touching_the_index() {
    let r = repo();
    let first = rev(&r, "HEAD~4");
    r.write("b.txt", "my uncommitted work\n");
    restore_file("git", r.path(), &first, "a.txt").unwrap();
    assert_eq!(
        std::fs::read_to_string(r.path().join("a.txt")).unwrap(),
        "1\n2\n3\n4\n5\n6\n7\n8\n"
    );
    // The other file, and the index, are as they were.
    assert_eq!(
        std::fs::read_to_string(r.path().join("b.txt")).unwrap(),
        "my uncommitted work\n"
    );
    assert!(r
        .git(&["diff", "--cached", "--name-only"])
        .trim()
        .is_empty());
}

#[test]
fn a_file_that_was_not_there_cannot_be_restored() {
    let r = repo();
    let first = rev(&r, "HEAD~4");
    let e = restore_file("git", r.path(), &first, "b.txt").unwrap_err();
    assert_eq!(e.coded().code, "err.restore.notThere");
    // And the file that is there is not deleted for it.
    assert!(r.path().join("b.txt").exists());
    for bad in ["--output=x", "main", ""] {
        let e = restore_file("git", r.path(), bad, "a.txt").unwrap_err();
        assert_eq!(e.coded().code, "err.history.badId", "{bad}");
    }
}
