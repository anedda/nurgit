use nurgit_testrepo::TestRepo;

use super::*;
use crate::status::{status, Change, Status};

fn st(repo: &TestRepo) -> Status {
    status("git", repo.path(), None).unwrap()
}

fn s(p: &str) -> Vec<String> {
    vec![p.to_string()]
}

#[test]
fn stage_and_unstage_a_modified_file() {
    let repo = TestRepo::linear(2);
    repo.write("file.txt", "changed\n");
    assert_eq!(st(&repo).unstaged().len(), 1);
    stage("git", repo.path(), &s("file.txt")).unwrap();
    let after = st(&repo);
    assert_eq!(after.staged().len(), 1);
    assert_eq!(after.unstaged().len(), 0);
    unstage("git", repo.path(), &s("file.txt")).unwrap();
    let back = st(&repo);
    assert_eq!(back.staged().len(), 0);
    assert_eq!(back.unstaged().len(), 1);
    assert_eq!(
        std::fs::read_to_string(repo.path().join("file.txt")).unwrap(),
        "changed\n"
    );
}

#[test]
fn stage_new_deleted_and_unstage_them() {
    let repo = TestRepo::linear(2);
    repo.write("new.txt", "x\n");
    std::fs::remove_file(repo.path().join("file.txt")).unwrap();
    stage("git", repo.path(), &["new.txt".into(), "file.txt".into()]).unwrap();
    let a = st(&repo);
    assert!(a
        .entries
        .iter()
        .any(|e| e.path == "new.txt" && e.index == Some(Change::Added)));
    assert!(a
        .entries
        .iter()
        .any(|e| e.path == "file.txt" && e.index == Some(Change::Deleted)));
    unstage("git", repo.path(), &["new.txt".into(), "file.txt".into()]).unwrap();
    let b = st(&repo);
    assert!(b.entries.iter().any(|e| e.path == "new.txt" && e.untracked));
    assert!(b
        .entries
        .iter()
        .any(|e| e.path == "file.txt" && e.worktree == Some(Change::Deleted)));
}

#[test]
fn unstage_in_a_repository_without_commits() {
    let repo = TestRepo::empty();
    repo.write("a.txt", "a\n");
    repo.write("b.txt", "b\n");
    stage_all("git", repo.path()).unwrap();
    assert_eq!(st(&repo).staged().len(), 2);
    unstage("git", repo.path(), &s("a.txt")).unwrap();
    let mid = st(&repo);
    assert_eq!(mid.staged().len(), 1);
    assert!(mid.entries.iter().any(|e| e.path == "a.txt" && e.untracked));
    unstage_all("git", repo.path()).unwrap();
    assert_eq!(st(&repo).staged().len(), 0);
}

#[test]
fn stage_all_and_unstage_all() {
    let repo = TestRepo::linear(2);
    repo.write("file.txt", "changed\n");
    repo.write("dir/new.txt", "n\n");
    stage_all("git", repo.path()).unwrap();
    let a = st(&repo);
    assert_eq!(
        (a.staged().len(), a.unstaged().len(), a.untracked().len()),
        (2, 0, 0)
    );
    unstage_all("git", repo.path()).unwrap();
    let b = st(&repo);
    assert_eq!(
        (b.staged().len(), b.unstaged().len(), b.untracked().len()),
        (0, 1, 1)
    );
}

// Names with `*`, `[` or a trailing space cannot be created on the disk of Windows.
#[cfg(unix)]
#[test]
fn pathspec_characters_are_literal() {
    let repo = TestRepo::linear(2);
    repo.write("a.txt", "a\n");
    repo.write("b.txt", "b\n");
    repo.write("*.txt", "star\n");
    repo.write("c[1].md", "c\n");
    // `*.txt` as a pattern would stage a.txt and b.txt as well.
    stage("git", repo.path(), &s("*.txt")).unwrap();
    let st1 = st(&repo);
    let staged: Vec<&str> = st1.staged().into_iter().map(|e| e.path.as_str()).collect();
    assert_eq!(staged, vec!["*.txt"]);
    stage("git", repo.path(), &s("c[1].md")).unwrap();
    assert_eq!(st(&repo).staged().len(), 2);
}

#[test]
fn discard_restores_tracked_and_deletes_untracked() {
    let repo = TestRepo::linear(2);
    let original = std::fs::read_to_string(repo.path().join("file.txt")).unwrap();
    repo.write("file.txt", "scribble\n");
    repo.write("junk.txt", "junk\n");
    discard("git", repo.path(), &["file.txt".into(), "junk.txt".into()]).unwrap();
    assert_eq!(
        std::fs::read_to_string(repo.path().join("file.txt")).unwrap(),
        original
    );
    assert!(!repo.path().join("junk.txt").exists());
    assert!(st(&repo).is_clean());
}

#[test]
fn discard_keeps_what_is_staged() {
    let repo = TestRepo::linear(2);
    repo.write("file.txt", "staged version\n");
    stage("git", repo.path(), &s("file.txt")).unwrap();
    repo.write("file.txt", "staged version\nplus more\n");
    discard("git", repo.path(), &s("file.txt")).unwrap();
    assert_eq!(
        std::fs::read_to_string(repo.path().join("file.txt")).unwrap(),
        "staged version\n"
    );
    assert_eq!(st(&repo).staged().len(), 1);
}

#[test]
fn discard_restores_a_deleted_file_and_skips_unknown_paths() {
    let repo = TestRepo::linear(2);
    std::fs::remove_file(repo.path().join("file.txt")).unwrap();
    discard(
        "git",
        repo.path(),
        &["file.txt".into(), "never-existed.txt".into()],
    )
    .unwrap();
    assert!(repo.path().join("file.txt").exists());
}

#[test]
fn nothing_to_do_is_fine() {
    let repo = TestRepo::linear(1);
    stage("git", repo.path(), &[]).unwrap();
    unstage("git", repo.path(), &[]).unwrap();
    discard("git", repo.path(), &[]).unwrap();
}
