use nurgit_testrepo::TestRepo;

use super::*;
use crate::coded::Coded;
use crate::conflict::{read_conflict, resolve_conflict, resolve_whole, Choice, Resolution};

fn code(e: GitError) -> String {
    e.coded().code.to_string()
}

fn repo() -> TestRepo {
    let r = TestRepo::empty();
    r.git(&["config", "user.name", "Tester"]);
    r.git(&["config", "user.email", "tester@example.invalid"]);
    r.write("file.txt", "one\ntwo\nthree\n");
    r.commit_all("base");
    r
}

/// `main` and `other` both change the second line of `file.txt`. HEAD is on `main`.
fn diverged() -> TestRepo {
    let r = repo();
    r.git(&["switch", "-q", "-c", "other"]);
    r.write("file.txt", "one\nOTHER\nthree\n");
    r.commit_all("other changes two");
    r.git(&["switch", "-q", "main"]);
    r.write("file.txt", "one\nMAIN\nthree\n");
    r.commit_all("main changes two");
    r
}

fn head(r: &TestRepo) -> String {
    r.git(&["rev-parse", "HEAD"]).trim().to_string()
}

fn parents(r: &TestRepo, rev: &str) -> usize {
    r.git(&["rev-list", "--parents", "-n", "1", rev])
        .split_whitespace()
        .count()
        - 1
}

fn conflicted(r: &TestRepo) -> Vec<String> {
    crate::status::status("git", r.path(), None)
        .unwrap()
        .conflicted()
        .iter()
        .map(|e| e.path.clone())
        .collect()
}

#[test]
fn nothing_is_waiting_in_a_clean_repository() {
    let r = repo();
    assert_eq!(operation("git", r.path()).unwrap(), None);
    assert_eq!(
        code(continue_operation("git", r.path(), None).unwrap_err()),
        "err.op.none"
    );
    assert_eq!(
        code(abort_operation("git", r.path()).unwrap_err()),
        "err.op.none"
    );
    assert_eq!(code(skip_step("git", r.path()).unwrap_err()), "err.op.none");
}

#[test]
fn merge_moves_forward_when_it_can() {
    let r = repo();
    r.git(&["switch", "-q", "-c", "ahead"]);
    r.write("new.txt", "new\n");
    let tip = r.commit_all("ahead");
    r.git(&["switch", "-q", "main"]);
    assert_eq!(
        merge("git", r.path(), "ahead", MergeMode::Auto).unwrap(),
        Outcome::Done
    );
    assert_eq!(head(&r), tip, "fast-forward: no merge commit");
    assert_eq!(
        merge("git", r.path(), "ahead", MergeMode::Auto).unwrap(),
        Outcome::UpToDate
    );
}

#[test]
fn merge_without_fast_forward_makes_a_merge_commit() {
    let r = repo();
    r.git(&["switch", "-q", "-c", "ahead"]);
    r.write("new.txt", "new\n");
    r.commit_all("ahead");
    r.git(&["switch", "-q", "main"]);
    assert_eq!(
        merge("git", r.path(), "ahead", MergeMode::NoFastForward).unwrap(),
        Outcome::Done
    );
    assert_eq!(parents(&r, "HEAD"), 2);
}

#[test]
fn merge_squash_stages_the_changes_without_committing() {
    let r = repo();
    r.git(&["switch", "-q", "-c", "ahead"]);
    r.write("new.txt", "new\n");
    r.commit_all("ahead one");
    r.write("new.txt", "newer\n");
    r.commit_all("ahead two");
    r.git(&["switch", "-q", "main"]);
    let before = head(&r);
    assert_eq!(
        merge("git", r.path(), "ahead", MergeMode::Squash).unwrap(),
        Outcome::Done
    );
    assert_eq!(head(&r), before, "no commit yet");
    assert_eq!(operation("git", r.path()).unwrap(), None);
    assert!(r.git(&["status", "--porcelain"]).contains("A  new.txt"));
    assert_eq!(
        std::fs::read_to_string(r.path().join("new.txt")).unwrap(),
        "newer\n"
    );
}

#[test]
fn merge_squash_with_conflicts_is_undone() {
    let r = diverged();
    let before = head(&r);
    let e = merge("git", r.path(), "other", MergeMode::Squash).unwrap_err();
    assert_eq!(code(e), "err.merge.squashConflicts");
    assert_eq!(head(&r), before);
    assert!(conflicted(&r).is_empty());
    assert_eq!(r.git(&["status", "--porcelain"]).trim(), "");
    assert_eq!(
        std::fs::read_to_string(r.path().join("file.txt")).unwrap(),
        "one\nMAIN\nthree\n"
    );
}

#[test]
fn merge_fast_forward_only_refuses_a_diverged_branch() {
    let r = diverged();
    let before = head(&r);
    let e = merge("git", r.path(), "other", MergeMode::FastForwardOnly).unwrap_err();
    assert_eq!(code(e), "err.merge.notFastForward");
    assert_eq!(head(&r), before);
    assert_eq!(operation("git", r.path()).unwrap(), None);
}

#[test]
fn merge_target_is_checked() {
    let r = repo();
    for bad in ["", "-x", "--abort", "a b", "x..y"] {
        assert_eq!(
            code(merge("git", r.path(), bad, MergeMode::Auto).unwrap_err()),
            "err.ref.invalidName",
            "{bad:?}"
        );
    }
    assert_eq!(
        code(merge("git", r.path(), "nope", MergeMode::Auto).unwrap_err()),
        "err.branch.missing"
    );
    let e = TestRepo::empty();
    assert_eq!(
        code(merge("git", e.path(), "main", MergeMode::Auto).unwrap_err()),
        "err.history.noCommits"
    );
}

#[test]
fn merge_with_a_conflict_is_resolved_and_committed() {
    let r = diverged();
    let main_tip = head(&r);
    assert_eq!(
        merge("git", r.path(), "other", MergeMode::Auto).unwrap(),
        Outcome::Conflicts
    );
    let op = operation("git", r.path()).unwrap().unwrap();
    assert_eq!(op.kind, OperationKind::Merge);
    assert_eq!(conflicted(&r), ["file.txt"]);
    assert!(merge_message("git", r.path())
        .unwrap()
        .unwrap()
        .starts_with("Merge branch 'other'"));

    // Not before the conflict is resolved.
    assert_eq!(
        code(continue_operation("git", r.path(), None).unwrap_err()),
        "err.op.conflictsLeft"
    );
    // Another operation cannot start meanwhile.
    assert_eq!(
        code(merge("git", r.path(), "other", MergeMode::Auto).unwrap_err()),
        "err.op.inProgress"
    );
    assert_eq!(
        code(rebase("git", r.path(), "other").unwrap_err()),
        "err.op.inProgress"
    );

    let file = read_conflict("git", r.path(), "file.txt").unwrap();
    assert_eq!(file.conflicts, 1);
    resolve_conflict(
        "git",
        r.path(),
        "file.txt",
        &[Choice::Custom("both: MAIN + OTHER\n".into())],
    )
    .unwrap();
    assert!(conflicted(&r).is_empty());

    assert_eq!(
        continue_operation("git", r.path(), Some("Merge other, by hand")).unwrap(),
        Outcome::Done
    );
    assert_eq!(operation("git", r.path()).unwrap(), None);
    assert_eq!(parents(&r, "HEAD"), 2);
    assert_eq!(
        r.git(&["log", "-1", "--format=%s"]).trim(),
        "Merge other, by hand"
    );
    assert_eq!(r.git(&["rev-parse", "HEAD^1"]).trim(), main_tip);
    assert_eq!(
        std::fs::read_to_string(r.path().join("file.txt")).unwrap(),
        "one\nboth: MAIN + OTHER\nthree\n"
    );
}

#[test]
fn merge_uses_the_proposed_message_when_none_is_given() {
    let r = diverged();
    merge("git", r.path(), "other", MergeMode::Auto).unwrap();
    resolve_whole("git", r.path(), "file.txt", Resolution::Theirs).unwrap();
    continue_operation("git", r.path(), None).unwrap();
    assert!(r
        .git(&["log", "-1", "--format=%s"])
        .starts_with("Merge branch 'other'"));
    assert_eq!(
        std::fs::read_to_string(r.path().join("file.txt")).unwrap(),
        "one\nOTHER\nthree\n"
    );
}

#[test]
fn aborting_a_merge_puts_everything_back() {
    let r = diverged();
    let before = head(&r);
    merge("git", r.path(), "other", MergeMode::Auto).unwrap();
    abort_operation("git", r.path()).unwrap();
    assert_eq!(head(&r), before);
    assert_eq!(operation("git", r.path()).unwrap(), None);
    assert_eq!(r.git(&["status", "--porcelain"]).trim(), "");
    assert_eq!(
        std::fs::read_to_string(r.path().join("file.txt")).unwrap(),
        "one\nMAIN\nthree\n"
    );
}

#[test]
fn rebase_without_conflicts_makes_the_history_linear() {
    let r = repo();
    r.git(&["switch", "-q", "-c", "topic"]);
    r.write("topic.txt", "t\n");
    r.commit_all("topic");
    r.git(&["switch", "-q", "main"]);
    r.write("main.txt", "m\n");
    let main_tip = r.commit_all("main moves");
    r.git(&["switch", "-q", "topic"]);
    assert_eq!(rebase("git", r.path(), "main").unwrap(), Outcome::Done);
    assert_eq!(parents(&r, "HEAD"), 1);
    assert_eq!(r.git(&["rev-parse", "HEAD~1"]).trim(), main_tip);
    assert_eq!(rebase("git", r.path(), "main").unwrap(), Outcome::UpToDate);
}

#[test]
fn rebase_refuses_a_detached_head() {
    let r = repo();
    r.git(&["switch", "-q", "--detach", "HEAD"]);
    assert_eq!(
        code(rebase("git", r.path(), "main").unwrap_err()),
        "err.rebase.detached"
    );
}

/// `topic` has two commits, both changing a line that `main` also changed, so the rebase stops twice.
fn rebase_setup() -> TestRepo {
    let r = repo();
    r.write("file.txt", "one\ntwo\nthree\nfour\nfive\nsix\n");
    r.commit_all("longer file");
    r.git(&["switch", "-q", "-c", "topic"]);
    r.write("file.txt", "one\nTOPIC2\nthree\nfour\nfive\nsix\n");
    r.commit_all("topic edits two");
    r.write("file.txt", "one\nTOPIC2\nthree\nfour\nfive\nTOPIC6\n");
    r.commit_all("topic edits six");
    r.git(&["switch", "-q", "main"]);
    r.write("file.txt", "one\nMAIN2\nthree\nfour\nfive\nMAIN6\n");
    r.commit_all("main edits two and six");
    r.git(&["switch", "-q", "topic"]);
    r
}

#[test]
fn rebase_stops_at_each_conflict_and_goes_on_when_resolved() {
    let r = rebase_setup();
    assert_eq!(rebase("git", r.path(), "main").unwrap(), Outcome::Conflicts);
    let op = operation("git", r.path()).unwrap().unwrap();
    assert_eq!(
        (op.kind, op.step, op.total),
        (OperationKind::Rebase, Some(1), Some(2))
    );
    assert_eq!(conflicted(&r), ["file.txt"]);

    // "Theirs" is the commit being replayed. Only its block is replaced: the rest of the file stays.
    resolve_conflict("git", r.path(), "file.txt", &[Choice::Theirs]).unwrap();
    // The first commit is replayed; the second conflicts too.
    assert_eq!(
        continue_operation("git", r.path(), None).unwrap(),
        Outcome::Conflicts
    );
    let op = operation("git", r.path()).unwrap().unwrap();
    assert_eq!((op.step, op.total), (Some(2), Some(2)));

    resolve_whole("git", r.path(), "file.txt", Resolution::Theirs).unwrap();
    assert_eq!(
        continue_operation("git", r.path(), None).unwrap(),
        Outcome::Done
    );
    assert_eq!(operation("git", r.path()).unwrap(), None);
    // On `main` plus the two commits of `topic`, in a line.
    assert_eq!(r.git(&["rev-list", "--count", "main..topic"]).trim(), "2");
    assert_eq!(parents(&r, "HEAD"), 1);
    assert_eq!(
        std::fs::read_to_string(r.path().join("file.txt")).unwrap(),
        "one\nTOPIC2\nthree\nfour\nfive\nTOPIC6\n"
    );
}

#[test]
fn rebase_can_skip_a_commit_or_be_abandoned() {
    let r = rebase_setup();
    let before = head(&r);
    rebase("git", r.path(), "main").unwrap();
    // Dropping the first commit: the second one then applies on main's text and still conflicts.
    assert_eq!(skip_step("git", r.path()).unwrap(), Outcome::Conflicts);
    abort_operation("git", r.path()).unwrap();
    assert_eq!(head(&r), before);
    assert_eq!(r.git(&["status", "--porcelain"]).trim(), "");
    assert_eq!(r.git(&["symbolic-ref", "--short", "HEAD"]).trim(), "topic");
}

#[test]
fn skip_is_for_rebases_only() {
    let r = diverged();
    merge("git", r.path(), "other", MergeMode::Auto).unwrap();
    assert_eq!(
        code(skip_step("git", r.path()).unwrap_err()),
        "err.op.cannotSkip"
    );
}

#[test]
fn a_cherry_pick_that_conflicted_is_continued() {
    let r = diverged();
    let other = r.git(&["rev-parse", "other"]).trim().to_string();
    assert_eq!(
        crate::refs::cherry_pick("git", r.path(), &other).unwrap(),
        Outcome::Conflicts
    );
    resolve_conflict("git", r.path(), "file.txt", &[Choice::Both]).unwrap();
    assert_eq!(
        continue_operation("git", r.path(), None).unwrap(),
        Outcome::Done
    );
    assert_eq!(operation("git", r.path()).unwrap(), None);
    assert_eq!(
        r.git(&["log", "-1", "--format=%s"]).trim(),
        "other changes two"
    );
    assert_eq!(
        std::fs::read_to_string(r.path().join("file.txt")).unwrap(),
        "one\nMAIN\nOTHER\nthree\n"
    );
}

#[test]
fn a_revert_that_conflicted_is_continued() {
    let r = repo();
    r.write("file.txt", "one\nTWO\nthree\n");
    let c2 = r.commit_all("capitalize two");
    r.write("file.txt", "one\nTWO!\nthree\n");
    r.commit_all("add a bang");
    assert_eq!(
        crate::refs::revert("git", r.path(), &c2).unwrap(),
        Outcome::Conflicts
    );
    resolve_conflict("git", r.path(), "file.txt", &[Choice::Custom("two".into())]).unwrap();
    assert_eq!(
        continue_operation("git", r.path(), None).unwrap(),
        Outcome::Done
    );
    assert!(r
        .git(&["log", "-1", "--format=%s"])
        .starts_with("Revert \"capitalize two\""));
    assert_eq!(
        std::fs::read_to_string(r.path().join("file.txt")).unwrap(),
        "one\ntwo\nthree\n"
    );
}
