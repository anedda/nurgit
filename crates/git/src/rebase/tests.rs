use nurgit_testrepo::TestRepo;

use super::*;
use crate::coded::Coded;
use crate::merge::{abort_operation, continue_operation, operation};

fn code(e: GitError) -> String {
    e.coded().code.to_string()
}

/// `base`, then `one`, `two`, `three` on `main`; each commit adds its own file.
fn repo() -> TestRepo {
    let r = TestRepo::empty();
    r.git(&["config", "user.name", "Tester"]);
    r.git(&["config", "user.email", "tester@example.invalid"]);
    r.write("base.txt", "base\n");
    r.commit_all("base");
    for n in ["one", "two", "three"] {
        r.write(&format!("{n}.txt"), &format!("{n}\n"));
        r.commit_all(n);
    }
    r
}

/// The id of the commit `n` before HEAD (the rebase takes branches and ids, not `HEAD~n`).
fn at(r: &TestRepo, n: u32) -> String {
    r.git(&["rev-parse", &format!("HEAD~{n}")])
        .trim()
        .to_string()
}

fn subjects(r: &TestRepo) -> Vec<String> {
    r.git(&["log", "--reverse", "--format=%s", "HEAD~3..HEAD"])
        .lines()
        .map(str::to_string)
        .collect()
}

fn plan(r: &TestRepo) -> Vec<PlanCommit> {
    rebase_plan("git", r.path(), &at(r, 3)).unwrap()
}

fn steps(plan: &[PlanCommit], actions: &[(usize, StepAction)]) -> Vec<Step> {
    actions
        .iter()
        .map(|(i, a)| Step {
            action: *a,
            oid: plan[*i].oid.clone(),
            message: None,
        })
        .collect()
}

use StepAction::*;

#[test]
fn the_plan_lists_the_commits_oldest_first() {
    let r = repo();
    let p = plan(&r);
    let names: Vec<&str> = p.iter().map(|c| c.subject.as_str()).collect();
    assert_eq!(names, ["one", "two", "three"]);
    assert_eq!(p[0].oid.len(), 40);
}

#[test]
fn commits_can_be_reordered() {
    let r = repo();
    let p = plan(&r);
    let out = rebase_interactive(
        "git",
        r.path(),
        &at(&r, 3),
        &steps(&p, &[(2, Pick), (0, Pick), (1, Pick)]),
    )
    .unwrap();
    assert_eq!(out, Outcome::Done);
    assert_eq!(subjects(&r), ["three", "one", "two"]);
    assert_eq!(operation("git", r.path()).unwrap(), None);
}

#[test]
fn a_commit_can_be_dropped() {
    let r = repo();
    let p = plan(&r);
    rebase_interactive(
        "git",
        r.path(),
        &at(&r, 3),
        &steps(&p, &[(0, Pick), (1, Drop), (2, Pick)]),
    )
    .unwrap();
    let all = r.git(&["log", "--format=%s"]);
    assert_eq!(all.lines().collect::<Vec<_>>(), ["three", "one", "base"]);
    assert!(!r.path().join("two.txt").exists());
}

#[test]
fn a_commit_can_be_reworded() {
    let r = repo();
    let p = plan(&r);
    let mut s = steps(&p, &[(0, Pick), (1, Reword), (2, Pick)]);
    s[1].message = Some("second, better\n\nwith a body".into());
    rebase_interactive("git", r.path(), &at(&r, 3), &s).unwrap();
    assert_eq!(subjects(&r), ["one", "second, better", "three"]);
    let body = r.git(&["log", "-1", "--format=%b", "HEAD~1"]);
    assert_eq!(body.trim(), "with a body");
    assert!(r.path().join("two.txt").exists());
}

#[test]
fn squash_joins_the_messages_and_fixup_keeps_the_first() {
    let r = repo();
    let p = plan(&r);
    rebase_interactive(
        "git",
        r.path(),
        &at(&r, 3),
        &steps(&p, &[(0, Pick), (1, Squash), (2, Fixup)]),
    )
    .unwrap();
    assert_eq!(r.git(&["rev-list", "--count", "HEAD~1..HEAD"]).trim(), "1");
    assert_eq!(r.git(&["log", "--format=%s"]).lines().count(), 2);
    let message = r.git(&["log", "-1", "--format=%B"]);
    assert!(message.contains("one") && message.contains("two"));
    assert!(!message.contains("three"));
    for f in ["one.txt", "two.txt", "three.txt"] {
        assert!(r.path().join(f).exists());
    }
}

#[test]
fn a_new_message_survives_the_commits_folded_into_it() {
    let r = repo();
    let p = plan(&r);
    let mut s = steps(&p, &[(0, Reword), (1, Fixup), (2, Fixup)]);
    s[0].message = Some("all in one".into());
    rebase_interactive("git", r.path(), &at(&r, 3), &s).unwrap();
    assert_eq!(r.git(&["log", "-1", "--format=%s"]).trim(), "all in one");
}

#[test]
fn a_conflict_stops_it_and_it_can_go_on_or_be_abandoned() {
    let r = TestRepo::empty();
    r.git(&["config", "user.name", "Tester"]);
    r.git(&["config", "user.email", "tester@example.invalid"]);
    r.write("f.txt", "1\n");
    r.commit_all("base");
    r.write("f.txt", "1\n2\n");
    r.commit_all("add two");
    r.write("f.txt", "1\nX\n");
    r.commit_all("change two");
    let before = r.git(&["rev-parse", "HEAD"]);
    let p = rebase_plan("git", r.path(), &at(&r, 2)).unwrap();
    // The later change first: it cannot apply without the earlier one.
    let out = rebase_interactive(
        "git",
        r.path(),
        &at(&r, 2),
        &steps(&p, &[(1, Pick), (0, Pick)]),
    )
    .unwrap();
    assert_eq!(out, Outcome::Conflicts);
    assert!(operation("git", r.path()).unwrap().is_some());
    abort_operation("git", r.path()).unwrap();
    assert_eq!(r.git(&["rev-parse", "HEAD"]), before);
    assert!(!r.path().join(".git/nurgit-rebase").exists());
}

#[test]
fn a_reworded_commit_after_a_conflict_gets_its_message_when_it_goes_on() {
    let r = TestRepo::empty();
    r.git(&["config", "user.name", "Tester"]);
    r.git(&["config", "user.email", "tester@example.invalid"]);
    r.write("f.txt", "1\n");
    r.commit_all("base");
    r.write("f.txt", "1\n2\n");
    r.commit_all("add two");
    r.write("f.txt", "1\nX\n");
    r.commit_all("change two");
    let p = rebase_plan("git", r.path(), &at(&r, 2)).unwrap();
    let mut s = steps(&p, &[(1, Reword), (0, Pick)]);
    s[0].message = Some("renamed".into());
    let out = rebase_interactive("git", r.path(), &at(&r, 2), &s).unwrap();
    assert_eq!(out, Outcome::Conflicts);
    // Resolve: keep the text of the commit being applied.
    r.write("f.txt", "1\nX\n");
    r.git(&["add", "f.txt"]);
    let out = continue_operation("git", r.path(), None).unwrap();
    // The second commit now conflicts too (it adds a line next to the changed one) or it is done.
    if out == Outcome::Conflicts {
        r.write("f.txt", "1\nX\n2\n");
        r.git(&["add", "f.txt"]);
        continue_operation("git", r.path(), None).unwrap();
    }
    assert_eq!(operation("git", r.path()).unwrap(), None);
    let all = r.git(&["log", "--format=%s"]);
    assert!(all.lines().any(|l| l == "renamed"), "{all}");
}

#[test]
fn a_plan_that_does_not_match_the_commits_is_refused() {
    let r = repo();
    let p = plan(&r);
    let missing = steps(&p, &[(0, Pick), (1, Pick)]);
    assert_eq!(
        code(rebase_interactive("git", r.path(), &at(&r, 3), &missing).unwrap_err()),
        "err.rebase.planChanged"
    );
    let twice = steps(&p, &[(0, Pick), (0, Pick), (1, Pick), (2, Pick)]);
    assert_eq!(
        code(rebase_interactive("git", r.path(), &at(&r, 3), &twice).unwrap_err()),
        "err.rebase.planChanged"
    );
    let mut foreign = steps(&p, &[(0, Pick), (1, Pick), (2, Pick)]);
    foreign[0].oid = "0".repeat(40);
    assert_eq!(
        code(rebase_interactive("git", r.path(), &at(&r, 3), &foreign).unwrap_err()),
        "err.rebase.planChanged"
    );
    assert_eq!(subjects(&r), ["one", "two", "three"]);
}

#[test]
fn nothing_left_or_a_first_fold_is_refused() {
    let r = repo();
    let p = plan(&r);
    let all_dropped = steps(&p, &[(0, Drop), (1, Drop), (2, Drop)]);
    assert_eq!(
        code(rebase_interactive("git", r.path(), &at(&r, 3), &all_dropped).unwrap_err()),
        "err.rebase.empty"
    );
    let first = steps(&p, &[(0, Squash), (1, Pick), (2, Pick)]);
    assert_eq!(
        code(rebase_interactive("git", r.path(), &at(&r, 3), &first).unwrap_err()),
        "err.rebase.firstFold"
    );
    // A drop before the fold counts: the fold would still have nothing to join.
    let after_drop = steps(&p, &[(0, Drop), (1, Fixup), (2, Pick)]);
    assert_eq!(
        code(rebase_interactive("git", r.path(), &at(&r, 3), &after_drop).unwrap_err()),
        "err.rebase.firstFold"
    );
}

#[test]
fn a_new_message_cannot_be_empty() {
    let r = repo();
    let p = plan(&r);
    let mut s = steps(&p, &[(0, Reword), (1, Pick), (2, Pick)]);
    s[0].message = Some("  \n".into());
    assert_eq!(
        code(rebase_interactive("git", r.path(), &at(&r, 3), &s).unwrap_err()),
        "err.rebase.emptyMessage"
    );
}

#[test]
fn a_detached_head_is_refused() {
    let r = repo();
    let p = plan(&r);
    r.git(&["switch", "-q", "--detach"]);
    assert_eq!(
        code(
            rebase_interactive(
                "git",
                r.path(),
                &at(&r, 3),
                &steps(&p, &[(0, Pick), (1, Pick), (2, Pick)])
            )
            .unwrap_err()
        ),
        "err.rebase.detached"
    );
}
