use nurgit_testrepo::TestRepo;

use super::*;
use crate::status::status;

fn entry(repo: &TestRepo, path: &str) -> StatusEntry {
    status("git", repo.path(), None)
        .unwrap()
        .entries
        .into_iter()
        .find(|e| e.path == path)
        .unwrap_or_else(|| panic!("{path} is not in the status"))
}

fn diff(repo: &TestRepo, path: &str, area: Area) -> FileDiff {
    file_diff("git", repo.path(), &entry(repo, path), area).expect("file_diff")
}

fn text(d: FileDiff) -> (Vec<Row>, DiffStats, Vec<Hunk>, SideInfo, SideInfo) {
    match d {
        FileDiff::Text {
            rows,
            stats,
            hunks,
            left,
            right,
            ..
        } => (rows, stats, hunks, left, right),
        other => panic!("expected a text diff, got {other:?}"),
    }
}

fn kinds(rows: &[Row]) -> Vec<RowKind> {
    rows.iter().map(|r| r.kind).collect()
}

#[test]
fn unstaged_modification_with_marks_on_the_changed_words() {
    let repo = TestRepo::linear(2);
    repo.write("file.txt", "line 1\nline 2 changed\nline 3\n");
    let (rows, stats, hunks, left, right) = text(diff(&repo, "file.txt", Area::Unstaged));
    assert_eq!(
        kinds(&rows),
        [RowKind::Equal, RowKind::Changed, RowKind::RightOnly]
    );
    assert_eq!(
        (
            stats.equal,
            stats.changed,
            stats.right_only,
            stats.left_only
        ),
        (1, 1, 1, 0)
    );
    assert_eq!(hunks.len(), 1);
    assert!(left.exists && right.exists);
    let changed = &rows[1];
    assert!(
        changed.left.as_ref().unwrap().marks.is_empty(),
        "nothing was removed from the line"
    );
    assert!(
        !changed.right.as_ref().unwrap().marks.is_empty(),
        "the added word is marked"
    );
    assert_eq!(rows[1].left.as_ref().unwrap().number, 2);
}

#[test]
fn staged_addition_has_nothing_on_the_left() {
    let repo = TestRepo::linear(1);
    repo.write("new.txt", "a\nb\n");
    repo.git(&["add", "new.txt"]);
    let (rows, _, _, left, right) = text(diff(&repo, "new.txt", Area::Staged));
    assert!(!left.exists && right.exists);
    assert_eq!(kinds(&rows), [RowKind::RightOnly, RowKind::RightOnly]);
}

#[test]
fn staged_file_in_a_repository_without_commits() {
    let repo = TestRepo::empty();
    repo.write("first.txt", "hello\n");
    repo.git(&["add", "first.txt"]);
    let (rows, _, _, left, _) = text(diff(&repo, "first.txt", Area::Staged));
    assert!(!left.exists, "HEAD does not exist yet");
    assert_eq!(kinds(&rows), [RowKind::RightOnly]);
}

#[test]
fn untracked_file_is_all_new() {
    let repo = TestRepo::linear(1);
    repo.write("dir with space/ünï cödé.txt", "x\ny\nz\n");
    let (rows, stats, _, left, right) =
        text(diff(&repo, "dir with space/ünï cödé.txt", Area::Unstaged));
    assert!(!left.exists && right.exists);
    assert_eq!(stats.right_only, 3);
    assert_eq!(rows.len(), 3);
}

#[test]
fn deleted_in_the_working_tree_and_staged_deletion() {
    let repo = TestRepo::linear(2);
    std::fs::remove_file(repo.path().join("file.txt")).unwrap();
    let (rows, _, _, left, right) = text(diff(&repo, "file.txt", Area::Unstaged));
    assert!(left.exists && !right.exists);
    assert_eq!(kinds(&rows), [RowKind::LeftOnly, RowKind::LeftOnly]);

    repo.git(&["rm", "-q", "--cached", "file.txt"]);
    let (rows, _, _, left, right) = text(diff(&repo, "file.txt", Area::Staged));
    assert!(left.exists && !right.exists);
    assert_eq!(rows.len(), 2);
}

#[test]
fn staged_rename_compares_with_the_old_name() {
    let repo = TestRepo::empty();
    repo.write("old.txt", "one\ntwo\nthree\nfour\nfive\n");
    repo.commit_all("old");
    repo.git(&["mv", "old.txt", "new.txt"]);
    repo.write("new.txt", "one\ntwo\nTHREE\nfour\nfive\n");
    repo.git(&["add", "new.txt"]);
    let e = entry(&repo, "new.txt");
    assert_eq!(e.orig_path.as_deref(), Some("old.txt"));
    let (rows, stats, _, left, right) =
        text(file_diff("git", repo.path(), &e, Area::Staged).unwrap());
    assert!(
        left.exists && right.exists,
        "the left side is old.txt, not a missing new.txt"
    );
    assert_eq!((stats.equal, stats.changed), (4, 1));
    assert_eq!(rows.len(), 5);
}

#[test]
fn a_file_staged_and_then_changed_again_has_two_different_diffs() {
    let repo = TestRepo::linear(1);
    repo.write("file.txt", "line 1\nstaged\n");
    repo.git(&["add", "file.txt"]);
    repo.write("file.txt", "line 1\nstaged\nworking tree\n");

    let (_, staged, ..) = text(diff(&repo, "file.txt", Area::Staged));
    assert_eq!(
        (staged.equal, staged.right_only),
        (1, 1),
        "HEAD -> index: one line added"
    );
    let (rows, unstaged, ..) = text(diff(&repo, "file.txt", Area::Unstaged));
    assert_eq!(
        (unstaged.equal, unstaged.right_only),
        (2, 1),
        "index -> working tree: another line added"
    );
    assert_eq!(
        rows.last().unwrap().right.as_ref().unwrap().text,
        "working tree"
    );
}

#[test]
fn binary_file() {
    let repo = TestRepo::linear(1);
    repo.write_bytes("image.bin", &[0x89, b'P', b'N', b'G', 0, 0, 1, 2, 3]);
    assert_eq!(diff(&repo, "image.bin", Area::Unstaged), FileDiff::Binary);
    repo.git(&["add", "image.bin"]);
    assert_eq!(diff(&repo, "image.bin", Area::Staged), FileDiff::Binary);
}

#[test]
fn a_huge_file_is_not_compared() {
    let repo = TestRepo::linear(1);
    repo.write("huge.txt", &"a line of text\n".repeat(200_000)); // 3 MB
    match diff(&repo, "huge.txt", Area::Unstaged) {
        FileDiff::TooLarge { bytes } => assert_eq!(bytes, 3_000_000),
        other => panic!("{other:?}"),
    }
    repo.git(&["add", "huge.txt"]);
    assert!(matches!(
        diff(&repo, "huge.txt", Area::Staged),
        FileDiff::TooLarge { .. }
    ));
}

#[test]
fn line_ending_only_change_has_equal_rows_but_different_endings() {
    let repo = TestRepo::linear(2);
    repo.write_bytes("file.txt", b"line 1\r\nline 2\r\n");
    let e = entry(&repo, "file.txt");
    assert_eq!(
        e.worktree,
        Some(crate::Change::Modified),
        "git sees a change"
    );
    let (_, stats, _, left, right) =
        text(file_diff("git", repo.path(), &e, Area::Unstaged).unwrap());
    assert!(stats.is_identical(), "the rows are the same");
    assert_eq!(left.eol, Some(Eol::Lf));
    assert_eq!(
        right.eol,
        Some(Eol::CrLf),
        "so the UI can say that only the line endings changed"
    );
}

#[test]
fn file_without_final_newline_and_empty_file() {
    let repo = TestRepo::empty();
    repo.write("a.txt", "one\ntwo");
    repo.write("empty.txt", "");
    repo.commit_all("files");
    repo.write("a.txt", "one\ntwo\nthree");
    repo.write("empty.txt", "now not empty\n");
    let (_, stats, ..) = text(diff(&repo, "a.txt", Area::Unstaged));
    assert_eq!((stats.equal, stats.right_only), (2, 1));
    let (_, stats, ..) = text(diff(&repo, "empty.txt", Area::Unstaged));
    assert_eq!(stats.right_only, 1);
}

#[test]
fn conflict_shows_ours_against_the_file_with_markers() {
    let repo = TestRepo::linear(3);
    repo.git(&["switch", "-c", "other", "HEAD~2"]);
    repo.write("file.txt", "line 1\nfrom other\n");
    repo.commit_all("other");
    repo.git(&["switch", "main"]);
    assert!(!repo.git_status(&["merge", "other"]).0);

    let e = entry(&repo, "file.txt");
    assert!(e.conflict.is_some());
    let (rows, _, _, left, right) =
        text(file_diff("git", repo.path(), &e, Area::Unstaged).unwrap());
    assert!(left.exists && right.exists);
    let right_text: Vec<&str> = rows
        .iter()
        .filter_map(|r| r.right.as_ref())
        .map(|c| c.text.as_str())
        .collect();
    assert!(
        right_text.iter().any(|l| l.starts_with("<<<<<<<")),
        "{right_text:?}"
    );
}

#[test]
fn submodule_is_not_compared() {
    let repo = TestRepo::linear(1);
    let e = StatusEntry {
        path: "libs/sub".into(),
        orig_path: None,
        index: None,
        worktree: Some(crate::Change::Modified),
        conflict: None,
        untracked: false,
        submodule: true,
    };
    assert!(matches!(
        file_diff("git", repo.path(), &e, Area::Unstaged).unwrap(),
        FileDiff::Submodule { listed: false, .. }
    ));
}

#[test]
fn json_shape_for_the_ui() {
    let repo = TestRepo::linear(1);
    repo.write("file.txt", "line 1\nmore\n");
    let v = serde_json::to_value(diff(&repo, "file.txt", Area::Unstaged)).unwrap();
    assert_eq!(v["kind"], "text");
    assert_eq!(v["stats"]["rightOnly"], 1);
    assert_eq!(v["left"]["eol"], "lf");
    assert_eq!(v["rows"][1]["kind"], "rightOnly");
    assert_eq!(
        serde_json::to_value(FileDiff::Binary).unwrap()["kind"],
        "binary"
    );
    assert_eq!(
        serde_json::to_value(FileDiff::TooLarge { bytes: 7 }).unwrap()["kind"],
        "tooLarge"
    );
}

#[test]
fn by_path_reads_the_status_again_and_reports_a_file_with_no_change() {
    let repo = TestRepo::linear(1);
    repo.write("file.txt", "line 1\nmore\n");
    let d = file_diff_for_path("git", repo.path(), "file.txt", Area::Unstaged).unwrap();
    assert!(matches!(d, FileDiff::Text { .. }));
    // Committed in the meantime: the list the UI has is stale.
    repo.commit_all("more");
    let e = file_diff_for_path("git", repo.path(), "file.txt", Area::Unstaged).unwrap_err();
    assert_eq!(
        e,
        GitError::NoChange {
            path: "file.txt".into()
        }
    );
    use crate::Coded;
    assert_eq!(e.coded().code, "err.git.noChange");
}

#[test]
fn area_is_read_from_camel_case() {
    assert_eq!(
        serde_json::from_str::<Area>("\"staged\"").unwrap(),
        Area::Staged
    );
    assert_eq!(
        serde_json::from_str::<Area>("\"unstaged\"").unwrap(),
        Area::Unstaged
    );
}

/// Linux accepts any bytes in a name (macOS and Windows refuse them), so only there it can be tried.
#[cfg(target_os = "linux")]
mod non_utf8_names {
    use super::*;
    use crate::pathbytes;
    use std::os::unix::ffi::OsStrExt;

    fn latin1_name(repo: &TestRepo) -> String {
        let raw: &[u8] = b"caf\xe9 \xff.txt";
        std::fs::write(
            repo.path().join(std::ffi::OsStr::from_bytes(raw)),
            "one\ntwo\n",
        )
        .unwrap();
        pathbytes::encode(raw)
    }

    #[test]
    fn untracked_file_is_listed_and_compared() {
        let repo = TestRepo::linear(1);
        let name = latin1_name(&repo);
        let st = crate::status("git", repo.path(), None).unwrap();
        let e = st
            .entries
            .iter()
            .find(|e| e.untracked)
            .expect("untracked entry");
        assert_eq!(e.path, name);
        assert_eq!(pathbytes::decode(&e.path), b"caf\xe9 \xff.txt");
        match diff(&repo, &name, Area::Unstaged) {
            FileDiff::Text { rows, .. } => assert_eq!(rows.len(), 2),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn staged_then_modified_file_reads_every_side() {
        let repo = TestRepo::linear(1);
        let name = latin1_name(&repo);
        repo.git(&["add", "-A"]);
        let raw = pathbytes::to_os(&name);
        std::fs::write(repo.path().join(&raw), "one\nTWO\nthree\n").unwrap();
        match diff(&repo, &name, Area::Staged) {
            FileDiff::Text { rows, .. } => assert_eq!(rows.len(), 2, "new file in the index"),
            other => panic!("{other:?}"),
        }
        match diff(&repo, &name, Area::Unstaged) {
            FileDiff::Text { rows, .. } => assert_eq!(rows.len(), 3, "index against working tree"),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_deleted_file_with_an_odd_name() {
        let repo = TestRepo::linear(1);
        let name = latin1_name(&repo);
        repo.git(&["add", "-A"]);
        repo.commit_all("odd name");
        std::fs::remove_file(repo.path().join(pathbytes::to_os(&name))).unwrap();
        match diff(&repo, &name, Area::Unstaged) {
            FileDiff::Text { rows, .. } => assert_eq!(rows.len(), 2, "all on the left"),
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn ignoring_whitespace_hides_the_lines_that_only_changed_in_spaces() {
    let repo = TestRepo::linear(2);
    repo.write("file.txt", "a  b\nsame\n");
    repo.commit_all("spaces");
    repo.write("file.txt", "a b\nsame\nreal change\n");
    let e = entry(&repo, "file.txt");
    let plain = file_diff("git", repo.path(), &e, Area::Unstaged).unwrap();
    let blind = file_diff_with("git", repo.path(), &e, Area::Unstaged, Whitespace::All).unwrap();
    let (
        FileDiff::Text {
            stats: p,
            token: tp,
            ..
        },
        FileDiff::Text {
            stats: b,
            token: tb,
            ..
        },
    ) = (plain, blind)
    else {
        panic!("text diffs expected");
    };
    assert_eq!(p.changed, 1, "the plain diff sees the spaces");
    assert_eq!(b.changed, 0, "the other does not");
    assert_eq!(b.right_only, 1, "the real change stays");
    // Its rows are not the plain ones, so staging by lines must not take them.
    assert_ne!(tp, tb);
}
