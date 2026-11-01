use nurgit_diff::{Row, RowKind};
use nurgit_testrepo::TestRepo;

use super::*;
use crate::coded::Coded;
use crate::file_diff::{file_diff_for_path, FileDiff};
use crate::runner::run_git;
use crate::stage::stage;

const BASE: &str = "a\nb\nc\nd\ne\nf\ng\nh\n";

fn repo_with(base: &str) -> TestRepo {
    let repo = TestRepo::empty();
    repo.write("f.txt", base);
    repo.commit_all("base");
    repo
}

fn rows_of(repo: &TestRepo, path: &str, area: Area) -> (Vec<Row>, String) {
    match file_diff_for_path("git", repo.path(), path, area).unwrap() {
        FileDiff::Text { rows, token, .. } => (rows, token),
        other => panic!("{other:?}"),
    }
}

/// Indexes of the rows that are not equal.
fn changes(rows: &[Row]) -> Vec<usize> {
    rows.iter()
        .enumerate()
        .filter(|(_, r)| r.kind != RowKind::Equal)
        .map(|(i, _)| i)
        .collect()
}

fn apply(repo: &TestRepo, path: &str, action: LineAction, pick: &[usize]) -> Result<(), GitError> {
    let (rows, token) = rows_of(repo, path, action.area());
    let ch = changes(&rows);
    let chosen: Vec<usize> = pick.iter().map(|&n| ch[n]).collect();
    apply_rows("git", repo.path(), path, action, &chosen, &token)
}

fn index(repo: &TestRepo, path: &str) -> String {
    let out = run_git(
        "git",
        Some(repo.path()),
        &["cat-file", "blob", &format!(":{path}")],
    )
    .unwrap();
    String::from_utf8(out.stdout).unwrap()
}

fn worktree(repo: &TestRepo, path: &str) -> String {
    std::fs::read_to_string(repo.path().join(path)).unwrap()
}

#[test]
fn stage_only_the_selected_changes() {
    let repo = repo_with(BASE);
    repo.write("f.txt", "a\nB\nc\nd\nx\ne\nF\ng\nh\n"); // b->B, +x, f->F: three changes
    apply(&repo, "f.txt", LineAction::Stage, &[0]).unwrap();
    assert_eq!(index(&repo, "f.txt"), "a\nB\nc\nd\ne\nf\ng\nh\n");
    apply(&repo, "f.txt", LineAction::Stage, &[0]).unwrap(); // x is now the first change left
    assert_eq!(index(&repo, "f.txt"), "a\nB\nc\nd\nx\ne\nf\ng\nh\n");
    // The working tree is never touched by staging.
    assert_eq!(worktree(&repo, "f.txt"), "a\nB\nc\nd\nx\ne\nF\ng\nh\n");
}

#[test]
fn staging_every_change_gives_the_working_tree() {
    let repo = repo_with(BASE);
    repo.write("f.txt", "a\nB\nc\nd\nx\ne\nF\ng\n");
    apply(&repo, "f.txt", LineAction::Stage, &[0, 1, 2, 3]).unwrap();
    assert_eq!(index(&repo, "f.txt"), worktree(&repo, "f.txt"));
    assert!(status("git", repo.path(), None)
        .unwrap()
        .unstaged()
        .is_empty());
}

#[test]
fn a_deleted_line_can_be_staged_alone() {
    let repo = repo_with(BASE);
    repo.write("f.txt", "a\nc\nd\ne\nf\ng\nH\n"); // -b, h->H
    apply(&repo, "f.txt", LineAction::Stage, &[0]).unwrap();
    assert_eq!(index(&repo, "f.txt"), "a\nc\nd\ne\nf\ng\nh\n");
}

#[test]
fn unstage_only_the_selected_changes() {
    let repo = repo_with(BASE);
    repo.write("f.txt", "a\nB\nc\nd\nx\ne\nF\ng\nh\n");
    stage("git", repo.path(), &["f.txt".to_string()]).unwrap();
    apply(&repo, "f.txt", LineAction::Unstage, &[1]).unwrap(); // x goes back
    assert_eq!(index(&repo, "f.txt"), "a\nB\nc\nd\ne\nF\ng\nh\n");
    assert_eq!(worktree(&repo, "f.txt"), "a\nB\nc\nd\nx\ne\nF\ng\nh\n");
}

#[test]
fn discard_only_the_selected_changes() {
    let repo = repo_with(BASE);
    repo.write("f.txt", "a\nB\nc\nd\nx\ne\nF\ng\nh\n");
    apply(&repo, "f.txt", LineAction::Discard, &[1]).unwrap(); // x is thrown away
    assert_eq!(worktree(&repo, "f.txt"), "a\nB\nc\nd\ne\nF\ng\nh\n");
    apply(&repo, "f.txt", LineAction::Discard, &[0]).unwrap(); // B goes back to b
    assert_eq!(worktree(&repo, "f.txt"), "a\nb\nc\nd\ne\nF\ng\nh\n");
    // The index was not touched.
    assert_eq!(index(&repo, "f.txt"), BASE);
}

#[test]
fn discard_does_not_touch_what_is_staged() {
    let repo = repo_with(BASE);
    repo.write("f.txt", "a\nB\nc\nd\ne\nf\ng\nh\n");
    stage("git", repo.path(), &["f.txt".to_string()]).unwrap();
    repo.write("f.txt", "a\nB\nc\nd\ne\nF\ng\nh\n");
    apply(&repo, "f.txt", LineAction::Discard, &[0]).unwrap();
    assert_eq!(worktree(&repo, "f.txt"), "a\nB\nc\nd\ne\nf\ng\nh\n");
    assert_eq!(index(&repo, "f.txt"), "a\nB\nc\nd\ne\nf\ng\nh\n");
}

#[test]
fn a_new_file_staged_by_rows_and_taken_back() {
    let repo = repo_with(BASE);
    repo.write("n.txt", "one\ntwo\nthree\n");
    apply(&repo, "n.txt", LineAction::Stage, &[0, 1]).unwrap(); // the first two rows (one run: one change each)
    let staged = index(&repo, "n.txt");
    assert!(staged.starts_with("one\ntwo\n"), "{staged:?}");
    assert_eq!(worktree(&repo, "n.txt"), "one\ntwo\nthree\n");
    // Unstage everything that is staged: the file leaves the index.
    let (rows, _) = rows_of(&repo, "n.txt", Area::Staged);
    let all: Vec<usize> = (0..changes(&rows).len()).collect();
    apply(&repo, "n.txt", LineAction::Unstage, &all).unwrap();
    let st = status("git", repo.path(), None).unwrap();
    assert!(st.entries.iter().any(|e| e.path == "n.txt" && e.untracked));
    assert!(st.staged().is_empty());
}

#[test]
fn staging_all_rows_of_a_deleted_file_stages_the_deletion() {
    let repo = repo_with(BASE);
    std::fs::remove_file(repo.path().join("f.txt")).unwrap();
    let (rows, _) = rows_of(&repo, "f.txt", Area::Unstaged);
    let all: Vec<usize> = (0..changes(&rows).len()).collect();
    apply(&repo, "f.txt", LineAction::Stage, &all).unwrap();
    let st = status("git", repo.path(), None).unwrap();
    assert!(st
        .entries
        .iter()
        .any(|e| e.path == "f.txt" && e.index == Some(crate::status::Change::Deleted)));
}

#[test]
fn discarding_all_rows_of_a_new_file_removes_it() {
    let repo = repo_with(BASE);
    repo.write("n.txt", "x\ny\n");
    let (rows, _) = rows_of(&repo, "n.txt", Area::Unstaged);
    let all: Vec<usize> = (0..changes(&rows).len()).collect();
    apply(&repo, "n.txt", LineAction::Discard, &all).unwrap();
    assert!(!repo.path().join("n.txt").exists());
}

#[test]
fn crlf_files_keep_their_line_endings() {
    let repo = repo_with("a\r\nb\r\nc\r\nd\r\n");
    repo.write_bytes("f.txt", b"a\r\nB\r\nc\r\nD\r\n");
    apply(&repo, "f.txt", LineAction::Stage, &[1]).unwrap();
    assert_eq!(index(&repo, "f.txt"), "a\r\nb\r\nc\r\nD\r\n");
}

#[test]
fn a_missing_final_newline_is_handled_when_lines_follow() {
    let repo = repo_with("a\nb"); // no newline at the end
    repo.write("f.txt", "a\nb\nc\n");
    apply(&repo, "f.txt", LineAction::Stage, &[0]).unwrap();
    // `b` needs its newline now that `c` follows it.
    assert_eq!(index(&repo, "f.txt"), "a\nb\nc\n");
}

#[test]
fn staging_a_line_added_at_the_end_of_a_file_without_final_newline() {
    let repo = repo_with("a\nb");
    repo.write("f.txt", "a\nb\nc");
    apply(&repo, "f.txt", LineAction::Stage, &[0]).unwrap();
    assert_eq!(index(&repo, "f.txt"), "a\nb\nc");
}

#[test]
fn the_executable_bit_is_kept() {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let repo = repo_with(BASE);
        let p = repo.path().join("f.txt");
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        repo.git(&["add", "f.txt"]);
        repo.git(&["commit", "-q", "-m", "exec"]);
        repo.write("f.txt", "A\nb\nc\nd\ne\nf\ng\nh\n");
        apply(&repo, "f.txt", LineAction::Stage, &[0]).unwrap();
        let ls = repo.git(&["ls-files", "-s", "f.txt"]);
        assert!(ls.starts_with("100755"), "{ls}");
    }
}

#[test]
fn a_file_that_changed_meanwhile_is_refused() {
    let repo = repo_with(BASE);
    repo.write("f.txt", "a\nB\nc\nd\ne\nf\ng\nh\n");
    let (rows, token) = rows_of(&repo, "f.txt", Area::Unstaged);
    let pick = vec![changes(&rows)[0]];
    // An editor saves the file between the diff and the click.
    repo.write("f.txt", "new first line\na\nB\nc\nd\ne\nf\ng\nh\n");
    let e = apply_rows(
        "git",
        repo.path(),
        "f.txt",
        LineAction::Stage,
        &pick,
        &token,
    )
    .unwrap_err();
    assert_eq!(e.coded().code, "err.stage.stale");
    assert_eq!(index(&repo, "f.txt"), BASE, "nothing was written");
}

#[test]
fn bad_selections_are_refused() {
    let repo = repo_with(BASE);
    repo.write("f.txt", "a\nB\nc\nd\ne\nf\ng\nh\n");
    let (rows, token) = rows_of(&repo, "f.txt", Area::Unstaged);
    let equal = rows.iter().position(|r| r.kind == RowKind::Equal).unwrap();
    for bad in [vec![], vec![equal], vec![999]] {
        let e =
            apply_rows("git", repo.path(), "f.txt", LineAction::Stage, &bad, &token).unwrap_err();
        assert_eq!(e.coded().code, "err.stage.badSelection", "{bad:?}");
    }
}

#[test]
fn binary_and_symlinks_are_refused() {
    let repo = repo_with(BASE);
    repo.write_bytes("b.bin", &[0, 1, 2, 3]);
    let e = apply_rows("git", repo.path(), "b.bin", LineAction::Stage, &[0], "x").unwrap_err();
    // The token is checked first, but a binary file never gets there with a valid one.
    assert!(matches!(
        e.coded().code,
        "err.stage.notText" | "err.stage.stale"
    ));
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink("f.txt", repo.path().join("link")).unwrap();
        let e = apply_rows("git", repo.path(), "link", LineAction::Stage, &[0], "x").unwrap_err();
        assert_eq!(e.coded().code, "err.stage.notRegular");
    }
}

#[test]
fn utf16_files_stay_utf16() {
    let repo = TestRepo::empty();
    let utf16 = |s: &str| {
        let mut v = vec![0xFF, 0xFE];
        for u in s.encode_utf16() {
            v.extend_from_slice(&u.to_le_bytes());
        }
        v
    };
    repo.write_bytes("u.txt", &utf16("a\nb\nc\n"));
    repo.commit_all("utf16");
    repo.write_bytes("u.txt", &utf16("A\nb\nC\n"));
    apply(&repo, "u.txt", LineAction::Stage, &[0]).unwrap();
    let out = run_git("git", Some(repo.path()), &["cat-file", "blob", ":u.txt"]).unwrap();
    assert_eq!(out.stdout, utf16("A\nb\nc\n"));
}

// Names with `*`, `[` or a trailing space cannot be created on the disk of Windows.
#[cfg(unix)]
#[test]
fn names_with_pattern_characters_and_odd_bytes() {
    let repo = TestRepo::empty();
    repo.write("w[1]*.txt", "a\nb\n");
    repo.commit_all("base");
    repo.write("w[1]*.txt", "A\nb\n");
    apply(&repo, "w[1]*.txt", LineAction::Stage, &[0]).unwrap();
    assert_eq!(index(&repo, "w[1]*.txt"), "A\nb\n");
}

#[test]
fn split_keep_matches_split_lines() {
    for text in [
        "",
        "a",
        "a\n",
        "a\nb",
        "a\r\nb\r\n",
        "a\rb\r",
        "\n\n",
        "a\r\n\r\nb",
        "x\r",
    ] {
        let kept: Vec<&str> = split_keep(text).into_iter().map(|l| l.0).collect();
        assert_eq!(kept, nurgit_diff::split_lines(text), "{text:?}");
        let joined: String = split_keep(text)
            .into_iter()
            .map(|l| format!("{}{}", l.0, l.1))
            .collect();
        assert_eq!(joined, text);
    }
}
