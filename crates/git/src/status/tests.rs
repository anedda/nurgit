use nurgit_testrepo::TestRepo;

use super::*;

const H: &str = "1111111111111111111111111111111111111111";

/// Joins records with NUL, as `git status -z` does (and ends with one).
fn nul(records: &[&str]) -> Vec<u8> {
    let mut v = Vec::new();
    for r in records {
        v.extend_from_slice(r.as_bytes());
        v.push(0);
    }
    v
}

fn real(repo: &TestRepo) -> Status {
    status("git", repo.path(), None).expect("git status")
}

fn paths(entries: &[&StatusEntry]) -> Vec<String> {
    entries.iter().map(|e| e.path.clone()).collect()
}

// --- the parser, on literal output ---------------------------------------------

#[test]
fn branch_headers() {
    let out = nul(&[
        &format!("# branch.oid {H}"),
        "# branch.head main",
        "# branch.upstream origin/main",
        "# branch.ab +3 -1",
    ]);
    let s = parse_status(&out).unwrap();
    assert_eq!(s.branch.oid.as_deref(), Some(H));
    assert_eq!(s.branch.head.as_deref(), Some("main"));
    assert_eq!(s.branch.upstream.as_deref(), Some("origin/main"));
    assert_eq!((s.branch.ahead, s.branch.behind), (Some(3), Some(1)));
    assert!(!s.branch.detached);
    assert!(s.is_clean());
}

#[test]
fn initial_and_detached_headers() {
    let s = parse_status(&nul(&["# branch.oid (initial)", "# branch.head main"])).unwrap();
    assert_eq!(s.branch.oid, None);
    let s = parse_status(&nul(&[
        &format!("# branch.oid {H}"),
        "# branch.head (detached)",
    ]))
    .unwrap();
    assert!(s.branch.detached);
    assert_eq!(s.branch.head, None);
}

#[test]
fn ordinary_entry_with_spaces_in_the_name() {
    let rec = format!("1 .M N... 100644 100644 100644 {H} {H} my dir/a file.txt");
    let s = parse_status(&nul(&[&rec])).unwrap();
    assert_eq!(s.entries.len(), 1);
    let e = &s.entries[0];
    assert_eq!(e.path, "my dir/a file.txt");
    assert_eq!((e.index, e.worktree), (None, Some(Change::Modified)));
}

#[test]
fn rename_takes_the_next_record_as_the_original_path() {
    let rec = format!("2 R. N... 100644 100644 100644 {H} {H} R100 new name.txt");
    let s = parse_status(&nul(&[&rec, "old name.txt", "? other.txt"])).unwrap();
    assert_eq!(
        s.entries.len(),
        2,
        "the original path is not an entry of its own"
    );
    assert_eq!(s.entries[0].path, "new name.txt");
    assert_eq!(s.entries[0].orig_path.as_deref(), Some("old name.txt"));
    assert_eq!(s.entries[0].index, Some(Change::Renamed));
    assert_eq!(s.entries[1].path, "other.txt");
}

#[test]
fn submodule_flag() {
    let rec = format!("1 .M S.M. 160000 160000 160000 {H} {H} libs/sub");
    let s = parse_status(&nul(&[&rec])).unwrap();
    assert!(s.entries[0].submodule);
}

#[test]
fn ignored_files_and_unknown_headers_are_skipped() {
    let s = parse_status(&nul(&["# future.header something", "! target/", "? a.txt"])).unwrap();
    assert_eq!(paths(&s.entries.iter().collect::<Vec<_>>()), ["a.txt"]);
}

#[test]
fn malformed_output_is_an_error_not_a_panic() {
    for bad in [
        "1 MM too short",
        "2 R. N... 100644 100644 100644 a b R100 only-one-record",
        "u UU N... 1 2 3 4 a b c",
        "x what is this",
        "# branch.ab +x -y",
        "1 M N... 100644 100644 100644 a b path", // `XY` must be exactly two letters
    ] {
        let r = parse_status(&nul(&[bad]));
        assert!(
            matches!(r, Err(GitError::UnexpectedOutput { .. })),
            "{bad:?} -> {r:?}"
        );
    }
}

// --- the same cases, on the real output of git ---------------------------------

#[test]
fn repository_without_commits() {
    let repo = TestRepo::empty();
    repo.write("a.txt", "a\n");
    let s = real(&repo);
    assert_eq!(s.branch.oid, None);
    assert_eq!(s.branch.head.as_deref(), Some("main"));
    assert_eq!(paths(&s.untracked()), ["a.txt"]);
}

#[test]
fn clean_repository() {
    let repo = TestRepo::linear(2);
    let s = real(&repo);
    assert!(s.is_clean());
    assert_eq!(s.branch.oid.as_ref().map(|o| o.len()), Some(40));
    assert_eq!(s.branch.upstream, None);
    assert_eq!((s.branch.ahead, s.branch.behind), (None, None));
}

#[test]
fn files_are_grouped_by_state() {
    let repo = TestRepo::linear(1);
    repo.write("both.txt", "1\n");
    repo.commit_all("both");
    // staged only
    repo.write("staged.txt", "s\n");
    repo.git(&["add", "staged.txt"]);
    // modified in the working tree only
    repo.write("file.txt", "line 1\nchanged\n");
    // staged and then modified again: it appears in both groups
    repo.write("both.txt", "2\n");
    repo.git(&["add", "both.txt"]);
    repo.write("both.txt", "3\n");
    // untracked
    repo.write("new.txt", "n\n");

    let s = real(&repo);
    assert_eq!(paths(&s.staged()), ["both.txt", "staged.txt"]);
    assert_eq!(paths(&s.unstaged()), ["both.txt", "file.txt"]);
    assert_eq!(paths(&s.untracked()), ["new.txt"]);
    assert!(s.conflicted().is_empty());
    let staged = s.entries.iter().find(|e| e.path == "staged.txt").unwrap();
    assert_eq!((staged.index, staged.worktree), (Some(Change::Added), None));
}

#[test]
fn rename_and_deletion() {
    let repo = TestRepo::linear(1);
    repo.write("gone.txt", "g\n");
    repo.write("removed.txt", "r\n");
    repo.commit_all("more files");
    repo.git(&["mv", "file.txt", "renamed.txt"]);
    repo.git(&["rm", "-q", "removed.txt"]);
    std::fs::remove_file(repo.path().join("gone.txt")).unwrap();

    let s = real(&repo);
    let get = |p: &str| {
        s.entries
            .iter()
            .find(|e| e.path == p)
            .unwrap_or_else(|| panic!("{p}"))
    };
    let renamed = get("renamed.txt");
    assert_eq!(renamed.orig_path.as_deref(), Some("file.txt"));
    assert_eq!(renamed.index, Some(Change::Renamed));
    assert_eq!(get("removed.txt").index, Some(Change::Deleted));
    assert_eq!(get("gone.txt").worktree, Some(Change::Deleted));
    assert_eq!(
        s.entries.len(),
        3,
        "the original path of a rename is not listed apart"
    );
}

#[test]
fn unusual_names_and_files_inside_new_folders() {
    let repo = TestRepo::linear(1);
    repo.write("dir with space/ünï cödé.txt", "u\n");
    repo.write("日本語/ファイル.txt", "j\n");
    repo.write("new dir/deep/inner.txt", "i\n");
    let s = real(&repo);
    assert_eq!(
        paths(&s.untracked()),
        [
            "dir with space/ünï cödé.txt",
            "new dir/deep/inner.txt",
            "日本語/ファイル.txt"
        ],
        "every file is listed, not just its folder"
    );
}

#[cfg(unix)]
#[test]
fn a_newline_in_the_name() {
    let repo = TestRepo::linear(1);
    repo.write("two\nlines.txt", "x\n");
    let s = real(&repo);
    assert_eq!(paths(&s.untracked()), ["two\nlines.txt"]);
}

#[test]
fn detached_head() {
    let repo = TestRepo::linear(3);
    repo.git(&["switch", "--detach", "HEAD~1"]);
    let s = real(&repo);
    assert!(s.branch.detached);
    assert_eq!(s.branch.head, None);
    assert_eq!(
        s.branch.oid.as_deref(),
        Some(repo.git(&["rev-parse", "HEAD"]).trim())
    );
}

#[test]
fn conflict_after_a_failed_merge() {
    let repo = TestRepo::linear(3);
    repo.git(&["switch", "-c", "other", "HEAD~2"]);
    repo.write("file.txt", "line 1\nfrom other\n");
    repo.commit_all("other");
    repo.git(&["switch", "main"]);
    let (merged, _) = repo.git_status(&["merge", "other"]);
    assert!(!merged, "the merge must stop on a conflict");

    let s = real(&repo);
    assert_eq!(paths(&s.conflicted()), ["file.txt"]);
    assert_eq!(s.conflicted()[0].conflict, Some(Conflict::BothModified));
    assert!(
        s.staged().is_empty() && s.unstaged().is_empty(),
        "a conflict is not also listed as a change"
    );
}

#[test]
fn delete_modify_conflict() {
    let repo = TestRepo::linear(1);
    repo.git(&["switch", "-c", "other"]);
    repo.git(&["rm", "-q", "file.txt"]);
    repo.commit_all("delete");
    repo.git(&["switch", "main"]);
    repo.write("file.txt", "line 1\nmodified on main\n");
    repo.commit_all("modify");
    let (merged, _) = repo.git_status(&["merge", "other"]);
    assert!(!merged);
    let s = real(&repo);
    assert_eq!(s.conflicted()[0].conflict, Some(Conflict::DeletedByThem));
}

#[test]
fn upstream_ahead_and_behind() {
    let repo = TestRepo::linear(2);
    let remote = tempfile::tempdir().unwrap();
    let remote_path = remote.path().to_str().unwrap();
    repo.git(&["init", "--bare", "-q", "-b", "main", remote_path]);
    repo.git(&["remote", "add", "origin", remote_path]);
    repo.git(&["push", "-q", "-u", "origin", "main"]);

    let s = real(&repo);
    assert_eq!(s.branch.upstream.as_deref(), Some("origin/main"));
    assert_eq!((s.branch.ahead, s.branch.behind), (Some(0), Some(0)));

    // The remote gets one commit that the local branch does not have: behind 1.
    repo.write("file.txt", "line 1\nline 2\nline 3\n");
    repo.commit_all("commit 3");
    repo.git(&["push", "-q"]);
    repo.git(&["reset", "-q", "--hard", "HEAD~1"]);
    let s = real(&repo);
    assert_eq!((s.branch.ahead, s.branch.behind), (Some(0), Some(1)));

    // A local commit as well: the branches have diverged.
    repo.write("other.txt", "o\n");
    repo.commit_all("local");
    let s = real(&repo);
    assert_eq!((s.branch.ahead, s.branch.behind), (Some(1), Some(1)));
}

#[test]
fn status_can_be_cancelled() {
    let repo = TestRepo::linear(1);
    let token = CancelToken::new();
    token.cancel();
    assert_eq!(
        status("git", repo.path(), Some(&token)),
        Err(GitError::Cancelled)
    );
}
