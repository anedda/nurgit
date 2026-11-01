use nurgit_testrepo::TestRepo;

use super::*;
use crate::coded::Coded;
use crate::merge::{merge, MergeMode};

fn code(e: GitError) -> String {
    e.coded().code.to_string()
}

fn repo(base: &str, main: &str, other: &str) -> TestRepo {
    let r = TestRepo::empty();
    r.git(&["config", "user.name", "Tester"]);
    r.git(&["config", "user.email", "tester@example.invalid"]);
    r.write("f.txt", base);
    r.commit_all("base");
    r.git(&["switch", "-q", "-c", "other"]);
    r.write("f.txt", other);
    r.commit_all("other");
    r.git(&["switch", "-q", "main"]);
    r.write("f.txt", main);
    r.commit_all("main");
    r
}

/// Ten lines, with the second and the tenth replaced: far enough apart to be two conflicts.
fn ten(second: &str, last: &str) -> String {
    let mut lines: Vec<String> = "abcdefghij".chars().map(|c| c.to_string()).collect();
    lines[1] = second.into();
    lines[9] = last.into();
    lines.join("\n") + "\n"
}

fn read(r: &TestRepo) -> String {
    std::fs::read_to_string(r.path().join("f.txt")).unwrap()
}

#[test]
fn blocks_are_read_from_the_markers() {
    let r = repo(
        &ten("b", "j"),
        &ten("B-main", "J-main"),
        &ten("B-other", "J-other"),
    );
    merge("git", r.path(), "other", MergeMode::Auto).unwrap();
    let f = read_conflict("git", r.path(), "f.txt").unwrap();
    assert_eq!(f.conflicts, 2);
    assert!(!f.crlf);
    assert_eq!(f.segments.len(), 4, "{:?}", f.segments);
    assert_eq!(
        f.segments[0],
        Segment::Text {
            lines: vec!["a".into()]
        }
    );
    match &f.segments[1] {
        Segment::Conflict {
            ours,
            base,
            theirs,
            ours_label,
            theirs_label,
        } => {
            assert_eq!(ours, &["B-main"]);
            assert_eq!(theirs, &["B-other"]);
            assert_eq!(*base, None);
            assert_eq!(ours_label, "HEAD");
            assert_eq!(theirs_label, "other");
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(
        f.segments[2],
        Segment::Text {
            lines: ["c", "d", "e", "f", "g", "h", "i"]
                .map(String::from)
                .to_vec()
        }
    );
}

#[test]
fn the_common_ancestor_is_read_with_the_diff3_style() {
    let r = repo("a\nb\nc\n", "a\nB-main\nc\n", "a\nB-other\nc\n");
    r.git(&["config", "merge.conflictStyle", "diff3"]);
    merge("git", r.path(), "other", MergeMode::Auto).unwrap();
    let f = read_conflict("git", r.path(), "f.txt").unwrap();
    match &f.segments[1] {
        Segment::Conflict {
            ours, base, theirs, ..
        } => {
            assert_eq!(ours, &["B-main"]);
            assert_eq!(base.as_deref(), Some(&["b".to_string()][..]));
            assert_eq!(theirs, &["B-other"]);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn each_conflict_gets_its_own_choice() {
    // Three conflicts: far enough apart (git joins the ones that are close).
    let three = |a: &str, b: &str, c: &str| {
        let mut lines: Vec<String> = "abcdefghijklmnopq".chars().map(|c| c.to_string()).collect();
        lines[1] = a.into();
        lines[8] = b.into();
        lines[15] = c.into();
        lines.join("\n") + "\n"
    };
    let r = repo(
        &three("b", "i", "p"),
        &three("B-main", "I-main", "P-main"),
        &three("B-other", "I-other", "P-other"),
    );
    merge("git", r.path(), "other", MergeMode::Auto).unwrap();
    assert_eq!(
        read_conflict("git", r.path(), "f.txt").unwrap().conflicts,
        3
    );
    resolve_conflict(
        "git",
        r.path(),
        "f.txt",
        &[
            Choice::Ours,
            Choice::Both,
            Choice::Custom("mine\nmore\n".into()),
        ],
    )
    .unwrap();
    assert_eq!(
        read(&r),
        "a\nB-main\nc\nd\ne\nf\ng\nh\nI-main\nI-other\nj\nk\nl\nm\nn\no\nmine\nmore\nq\n"
    );
    // Staged and no longer in conflict.
    assert!(crate::status::status("git", r.path(), None)
        .unwrap()
        .conflicted()
        .is_empty());
    assert_eq!(r.git(&["diff", "--name-only"]).trim(), "");
}

#[test]
fn theirs_and_a_custom_text_without_final_newline() {
    let r = repo("a\nb\nc\n", "a\nB-main\nc\n", "a\nB-other\nc\n");
    merge("git", r.path(), "other", MergeMode::Auto).unwrap();
    resolve_conflict("git", r.path(), "f.txt", &[Choice::Theirs]).unwrap();
    assert_eq!(read(&r), "a\nB-other\nc\n");
    r.git(&["merge", "--abort"]);
    merge("git", r.path(), "other", MergeMode::Auto).unwrap();
    resolve_conflict("git", r.path(), "f.txt", &[Choice::Custom("x".into())]).unwrap();
    assert_eq!(read(&r), "a\nx\nc\n");
}

#[test]
fn crlf_files_are_written_back_with_crlf() {
    let r = repo(
        "a\r\nb\r\nc\r\n",
        "a\r\nB-main\r\nc\r\n",
        "a\r\nB-other\r\nc\r\n",
    );
    r.git(&["config", "core.autocrlf", "false"]);
    merge("git", r.path(), "other", MergeMode::Auto).unwrap();
    let f = read_conflict("git", r.path(), "f.txt").unwrap();
    assert!(f.crlf);
    resolve_conflict("git", r.path(), "f.txt", &[Choice::Both]).unwrap();
    assert_eq!(read(&r), "a\r\nB-main\r\nB-other\r\nc\r\n");
}

#[test]
fn a_conflict_at_the_end_of_a_file_leaves_a_final_newline() {
    // git's markers end with a line break, so the file cannot end without one after the conflict.
    let r = repo("a\nb", "a\nB-main", "a\nB-other");
    merge("git", r.path(), "other", MergeMode::Auto).unwrap();
    resolve_conflict("git", r.path(), "f.txt", &[Choice::Ours]).unwrap();
    assert_eq!(read(&r), "a\nB-main\n");
}

#[test]
fn a_wrong_number_of_choices_writes_nothing() {
    let r = repo("a\nb\nc\n", "a\nB-main\nc\n", "a\nB-other\nc\n");
    merge("git", r.path(), "other", MergeMode::Auto).unwrap();
    let before = read(&r);
    let e = resolve_conflict("git", r.path(), "f.txt", &[Choice::Ours, Choice::Ours]).unwrap_err();
    assert_eq!(code(e), "err.conflict.changed");
    assert_eq!(read(&r), before);
    assert_eq!(
        code(resolve_conflict("git", r.path(), "f.txt", &[]).unwrap_err()),
        "err.conflict.changed"
    );
}

#[test]
fn a_file_that_is_not_in_conflict_is_refused() {
    let r = repo("a\n", "a\nm\n", "a\no\n");
    assert_eq!(
        code(read_conflict("git", r.path(), "f.txt").unwrap_err()),
        "err.conflict.notConflicted"
    );
    assert_eq!(
        code(resolve_whole("git", r.path(), "f.txt", Resolution::Ours).unwrap_err()),
        "err.conflict.notConflicted"
    );
}

#[test]
fn damaged_markers_and_binary_files_are_refused() {
    let r = repo("a\nb\nc\n", "a\nB-main\nc\n", "a\nB-other\nc\n");
    merge("git", r.path(), "other", MergeMode::Auto).unwrap();
    let text = read(&r).replace(">>>>>>> other\n", "");
    std::fs::write(r.path().join("f.txt"), text).unwrap();
    assert_eq!(
        code(read_conflict("git", r.path(), "f.txt").unwrap_err()),
        "err.conflict.malformed"
    );
    std::fs::write(r.path().join("f.txt"), b"\x00\x01binary").unwrap();
    assert_eq!(
        code(read_conflict("git", r.path(), "f.txt").unwrap_err()),
        "err.conflict.notText"
    );
    // Whole-file choices still work.
    resolve_whole("git", r.path(), "f.txt", Resolution::Theirs).unwrap();
    assert_eq!(read(&r), "a\nB-other\nc\n");
}

#[test]
fn a_line_that_looks_like_a_marker_outside_a_conflict_is_text() {
    let r = repo(
        "title\n=======\na\n",
        "title\n=======\nA-main\n",
        "title\n=======\nA-other\n",
    );
    merge("git", r.path(), "other", MergeMode::Auto).unwrap();
    let f = read_conflict("git", r.path(), "f.txt").unwrap();
    assert_eq!(f.conflicts, 1);
    assert_eq!(
        f.segments[0],
        Segment::Text {
            lines: vec!["title".into(), "=======".into()]
        }
    );
}

#[test]
fn whole_file_choices_for_a_file_deleted_on_one_side() {
    // `other` deletes the file; `main` changes it: deleted by them.
    let r = TestRepo::empty();
    r.git(&["config", "user.name", "Tester"]);
    r.git(&["config", "user.email", "tester@example.invalid"]);
    r.write("f.txt", "a\n");
    r.write("keep.txt", "k\n");
    r.commit_all("base");
    r.git(&["switch", "-q", "-c", "other"]);
    r.git(&["rm", "-q", "f.txt"]);
    r.commit_all("other deletes f");
    r.git(&["switch", "-q", "main"]);
    r.write("f.txt", "a changed\n");
    r.commit_all("main edits f");

    merge("git", r.path(), "other", MergeMode::Auto).unwrap();
    let st = crate::status::status("git", r.path(), None).unwrap();
    assert_eq!(st.conflicted()[0].conflict, Some(Conflict::DeletedByThem));
    // Not text conflict markers: the blocks are not available, the whole-file choices are.
    resolve_whole("git", r.path(), "f.txt", Resolution::Ours).unwrap();
    assert_eq!(read(&r), "a changed\n");
    assert!(crate::status::status("git", r.path(), None)
        .unwrap()
        .conflicted()
        .is_empty());

    // The same, choosing their side (the deletion).
    r.git(&["merge", "--abort"]);
    merge("git", r.path(), "other", MergeMode::Auto).unwrap();
    resolve_whole("git", r.path(), "f.txt", Resolution::Theirs).unwrap();
    assert!(!r.path().join("f.txt").exists());
    assert!(crate::status::status("git", r.path(), None)
        .unwrap()
        .conflicted()
        .is_empty());
}

#[test]
fn a_file_added_on_both_sides() {
    let r = TestRepo::empty();
    r.git(&["config", "user.name", "Tester"]);
    r.git(&["config", "user.email", "tester@example.invalid"]);
    r.write("base.txt", "b\n");
    r.commit_all("base");
    r.git(&["switch", "-q", "-c", "other"]);
    r.write("new.txt", "from other\n");
    r.commit_all("other adds");
    r.git(&["switch", "-q", "main"]);
    r.write("new.txt", "from main\n");
    r.commit_all("main adds");
    merge("git", r.path(), "other", MergeMode::Auto).unwrap();
    let st = crate::status::status("git", r.path(), None).unwrap();
    assert_eq!(st.conflicted()[0].conflict, Some(Conflict::BothAdded));
    assert_eq!(
        read_conflict("git", r.path(), "new.txt").unwrap().conflicts,
        1
    );
    resolve_whole("git", r.path(), "new.txt", Resolution::Theirs).unwrap();
    assert_eq!(
        std::fs::read_to_string(r.path().join("new.txt")).unwrap(),
        "from other\n"
    );
}
