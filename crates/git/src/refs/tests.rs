use nurgit_testrepo::TestRepo;

use super::*;
use crate::coded::Coded;
use crate::merge::Outcome;

fn repo() -> TestRepo {
    let r = TestRepo::with_branch();
    r.git(&["config", "user.name", "Tester"]);
    r.git(&["config", "user.email", "tester@example.invalid"]);
    r
}

fn code(e: GitError) -> String {
    e.coded().code.to_string()
}

fn names(list: &RefList) -> Vec<&str> {
    list.branches.iter().map(|b| b.name.as_str()).collect()
}

#[test]
fn lists_branches_and_the_current_one() {
    let r = repo();
    let list = list_refs("git", r.path()).unwrap();
    assert_eq!(names(&list), ["feature", "main"]);
    assert_eq!(list.head.as_deref(), Some("main"));
    assert!(
        list.branches
            .iter()
            .find(|b| b.name == "main")
            .unwrap()
            .current
    );
    assert!(
        !list
            .branches
            .iter()
            .find(|b| b.name == "feature")
            .unwrap()
            .current
    );
    assert_eq!(list.branches[1].oid, r.git(&["rev-parse", "main"]).trim());
    assert!(list.remotes.is_empty() && list.tags.is_empty() && list.stashes.is_empty());
}

#[test]
fn empty_repository_has_a_head_and_no_branch() {
    let r = TestRepo::empty();
    let list = list_refs("git", r.path()).unwrap();
    assert_eq!(list.head.as_deref(), Some("main"));
    assert!(list.branches.is_empty());
}

#[test]
fn detached_head_has_no_branch_name() {
    let r = repo();
    r.git(&["switch", "--detach", "HEAD~1"]);
    let list = list_refs("git", r.path()).unwrap();
    assert_eq!(list.head, None);
    assert!(list.branches.iter().all(|b| !b.current));
}

#[test]
fn remote_branches_without_origin_head_and_tracking_counts() {
    let r = repo();
    let oid = r.git(&["rev-parse", "main"]).trim().to_string();
    let old = r.git(&["rev-parse", "main~1"]).trim().to_string();
    r.git(&["remote", "add", "origin", "/nonexistent"]);
    r.git(&["update-ref", "refs/remotes/origin/main", &old]);
    r.git(&["update-ref", "refs/remotes/origin/feature", &oid]);
    r.git(&[
        "symbolic-ref",
        "refs/remotes/origin/HEAD",
        "refs/remotes/origin/main",
    ]);
    r.git(&["config", "branch.main.remote", "origin"]);
    r.git(&["config", "branch.main.merge", "refs/heads/main"]);
    let list = list_refs("git", r.path()).unwrap();
    let remotes: Vec<_> = list.remotes.iter().map(|b| b.name.as_str()).collect();
    assert_eq!(remotes, ["origin/feature", "origin/main"]);
    assert!(list.remotes.iter().all(|b| b.remote == "origin"));
    let main = list.branches.iter().find(|b| b.name == "main").unwrap();
    assert_eq!(main.upstream.as_deref(), Some("origin/main"));
    assert_eq!((main.ahead, main.behind, main.gone), (1, 0, false));

    r.git(&["update-ref", "-d", "refs/remotes/origin/main"]);
    let list = list_refs("git", r.path()).unwrap();
    let main = list.branches.iter().find(|b| b.name == "main").unwrap();
    assert!(main.gone);
}

#[test]
fn track_text_is_read() {
    assert_eq!(parse_track(""), (0, 0, false));
    assert_eq!(parse_track("[ahead 2]"), (2, 0, false));
    assert_eq!(parse_track("[behind 3]"), (0, 3, false));
    assert_eq!(parse_track("[ahead 1, behind 4]"), (1, 4, false));
    assert_eq!(parse_track("[gone]"), (0, 0, true));
}

#[test]
fn create_branch_at_a_commit_and_switch() {
    let r = repo();
    let old = r.git(&["rev-parse", "main~2"]).trim().to_string();
    create_branch("git", r.path(), "topic", Some(&old), false).unwrap();
    assert_eq!(r.git(&["rev-parse", "topic"]).trim(), old);
    assert_eq!(
        list_refs("git", r.path()).unwrap().head.as_deref(),
        Some("main")
    );

    create_branch("git", r.path(), "work", None, true).unwrap();
    assert_eq!(
        list_refs("git", r.path()).unwrap().head.as_deref(),
        Some("work")
    );
}

#[test]
fn create_branch_refuses_bad_and_existing_names() {
    let r = repo();
    for bad in [
        "", "-x", "a b", "a..b", "x~1", "@{-1}", "@", "end.lock", "a/", "--detach",
    ] {
        let e = create_branch("git", r.path(), bad, None, false).unwrap_err();
        assert_eq!(code(e), "err.ref.invalidName", "{bad:?}");
    }
    let e = create_branch("git", r.path(), "feature", None, false).unwrap_err();
    assert_eq!(code(e), "err.branch.exists");
    let e = create_branch("git", r.path(), "x", Some("--oops"), false).unwrap_err();
    assert_eq!(code(e), "err.history.badId");
}

#[test]
fn switch_between_branches_and_detach() {
    let r = repo();
    switch_branch("git", r.path(), "feature").unwrap();
    assert_eq!(
        list_refs("git", r.path()).unwrap().head.as_deref(),
        Some("feature")
    );
    let e = switch_branch("git", r.path(), "nope").unwrap_err();
    assert_eq!(code(e), "err.branch.missing");
    let oid = r.git(&["rev-parse", "main"]).trim().to_string();
    switch_detached("git", r.path(), &oid).unwrap();
    assert_eq!(list_refs("git", r.path()).unwrap().head, None);
}

#[test]
fn switch_refused_by_git_when_changes_would_be_lost() {
    let r = repo();
    // file.txt differs between main and feature? No: feature.txt exists only on feature; make the clash explicit.
    r.write("feature.txt", "untracked on main\n");
    let e = switch_branch("git", r.path(), "feature").unwrap_err();
    assert!(matches!(e, GitError::Failed { .. }), "{e:?}");
    assert_eq!(
        list_refs("git", r.path()).unwrap().head.as_deref(),
        Some("main")
    );
}

#[test]
fn switch_to_a_remote_branch_creates_a_tracking_branch() {
    let r = repo();
    let oid = r.git(&["rev-parse", "feature"]).trim().to_string();
    r.git(&["remote", "add", "origin", "/nonexistent"]);
    r.git(&["update-ref", "refs/remotes/origin/hotfix", &oid]);
    switch_remote_branch("git", r.path(), "origin/hotfix").unwrap();
    let list = list_refs("git", r.path()).unwrap();
    assert_eq!(list.head.as_deref(), Some("hotfix"));
    let b = list.branches.iter().find(|b| b.name == "hotfix").unwrap();
    assert_eq!(b.upstream.as_deref(), Some("origin/hotfix"));
    // A second time the local branch exists already.
    switch_branch("git", r.path(), "main").unwrap();
    let e = switch_remote_branch("git", r.path(), "origin/hotfix").unwrap_err();
    assert_eq!(code(e), "err.branch.exists");
    let e = switch_remote_branch("git", r.path(), "origin/none").unwrap_err();
    assert_eq!(code(e), "err.branch.missing");
}

#[test]
fn rename_branch_keeps_the_commit() {
    let r = repo();
    let oid = r.git(&["rev-parse", "feature"]).trim().to_string();
    rename_branch("git", r.path(), "feature", "feature/new").unwrap();
    assert_eq!(r.git(&["rev-parse", "feature/new"]).trim(), oid);
    let e = rename_branch("git", r.path(), "feature/new", "main").unwrap_err();
    assert_eq!(code(e), "err.branch.exists");
    let e = rename_branch("git", r.path(), "feature/new", "bad name").unwrap_err();
    assert_eq!(code(e), "err.ref.invalidName");
    // The current branch can be renamed too.
    rename_branch("git", r.path(), "main", "trunk").unwrap();
    assert_eq!(
        list_refs("git", r.path()).unwrap().head.as_deref(),
        Some("trunk")
    );
}

#[test]
fn delete_branch_asks_before_losing_commits() {
    let r = repo();
    // `feature` has two commits that main does not.
    let e = delete_branch("git", r.path(), "feature", false).unwrap_err();
    assert_eq!(code(e), "err.branch.notMerged");
    assert!(names(&list_refs("git", r.path()).unwrap()).contains(&"feature"));
    delete_branch("git", r.path(), "feature", true).unwrap();
    assert_eq!(names(&list_refs("git", r.path()).unwrap()), ["main"]);

    create_branch("git", r.path(), "merged", None, false).unwrap();
    delete_branch("git", r.path(), "merged", false).unwrap();

    let e = delete_branch("git", r.path(), "main", true).unwrap_err();
    assert_eq!(code(e), "err.branch.isCurrent");
}

#[test]
fn lightweight_and_annotated_tags() {
    let r = repo();
    let head = r.git(&["rev-parse", "HEAD"]).trim().to_string();
    let old = r.git(&["rev-parse", "main~1"]).trim().to_string();
    create_tag("git", r.path(), "v1", None, None).unwrap();
    create_tag(
        "git",
        r.path(),
        "v0",
        Some(&old),
        Some("First release\n\nNotes."),
    )
    .unwrap();
    let list = list_refs("git", r.path()).unwrap();
    let t: Vec<_> = list
        .tags
        .iter()
        .map(|t| (t.name.as_str(), t.annotated, t.oid.as_str()))
        .collect();
    assert_eq!(
        t,
        [("v0", true, old.as_str()), ("v1", false, head.as_str())]
    );
    assert!(r.git(&["tag", "-n9", "v0"]).contains("First release"));

    let e = create_tag("git", r.path(), "v1", None, None).unwrap_err();
    assert_eq!(code(e), "err.tag.exists");
    let e = create_tag("git", r.path(), "bad name", None, None).unwrap_err();
    assert_eq!(code(e), "err.ref.invalidName");

    delete_tag("git", r.path(), "v1").unwrap();
    let e = delete_tag("git", r.path(), "v1").unwrap_err();
    assert_eq!(code(e), "err.tag.missing");
    assert_eq!(list_refs("git", r.path()).unwrap().tags.len(), 1);
}

#[test]
fn stash_push_apply_pop_drop() {
    let r = repo();
    let e = stash_push("git", r.path(), None, false).unwrap_err();
    assert_eq!(code(e), "err.stash.nothing");

    r.write("file.txt", "changed\n");
    r.write("new.txt", "new\n");
    stash_push("git", r.path(), Some("my work"), false).unwrap();
    // Tracked change is gone, the untracked file stayed.
    assert_eq!(r.git(&["status", "--porcelain"]).trim(), "?? new.txt");
    let list = list_refs("git", r.path()).unwrap();
    assert_eq!(list.stashes.len(), 1);
    assert!(
        list.stashes[0].message.contains("my work"),
        "{:?}",
        list.stashes
    );

    stash_apply("git", r.path(), 0).unwrap();
    assert!(r.git(&["status", "--porcelain"]).contains("M file.txt"));
    assert_eq!(
        list_refs("git", r.path()).unwrap().stashes.len(),
        1,
        "apply keeps it"
    );

    r.git(&["checkout", "--", "file.txt"]);
    stash_pop("git", r.path(), 0).unwrap();
    assert!(r.git(&["status", "--porcelain"]).contains("M file.txt"));
    assert!(
        list_refs("git", r.path()).unwrap().stashes.is_empty(),
        "pop removes it"
    );

    // With untracked files, and then dropped.
    r.git(&["checkout", "--", "file.txt"]);
    stash_push("git", r.path(), None, true).unwrap();
    assert_eq!(r.git(&["status", "--porcelain"]).trim(), "");
    stash_drop("git", r.path(), 0).unwrap();
    assert!(list_refs("git", r.path()).unwrap().stashes.is_empty());
    let e = stash_drop("git", r.path(), 0).unwrap_err();
    assert_eq!(code(e), "err.stash.missing");
}

#[test]
fn stashes_are_numbered_newest_first() {
    let r = repo();
    for (i, text) in ["one", "two"].iter().enumerate() {
        r.write("file.txt", &format!("{text}\n"));
        stash_push("git", r.path(), Some(text), false).unwrap();
        assert_eq!(list_refs("git", r.path()).unwrap().stashes.len(), i + 1);
    }
    let list = list_refs("git", r.path()).unwrap();
    assert!(list.stashes[0].message.contains("two"));
    assert!(list.stashes[1].message.contains("one"));
    assert_eq!((list.stashes[0].index, list.stashes[1].index), (0, 1));
}

#[test]
fn cherry_pick_a_commit() {
    let r = repo();
    let feature = r.git(&["rev-parse", "feature~1"]).trim().to_string(); // adds feature.txt
    cherry_pick("git", r.path(), &feature).unwrap();
    assert_eq!(r.git(&["log", "-1", "--format=%s"]).trim(), "feature-1");
    assert!(r.path().join("feature.txt").exists());
}

#[test]
fn cherry_pick_with_a_conflict_waits_and_can_be_abandoned() {
    let r = repo();
    // Both sides change the same line of file.txt.
    r.git(&["switch", "-q", "-c", "other", "main~1"]);
    r.write("file.txt", "line 1\nOTHER\n");
    let other = r.commit_all("other");
    r.git(&["switch", "-q", "main"]);
    let before = r.git(&["rev-parse", "HEAD"]);
    assert_eq!(
        cherry_pick("git", r.path(), &other).unwrap(),
        Outcome::Conflicts
    );
    let op = crate::merge::operation("git", r.path()).unwrap().unwrap();
    assert_eq!(op.kind, crate::merge::OperationKind::CherryPick);
    assert!(r.git(&["status", "--porcelain"]).contains("UU file.txt"));
    // Starting something else meanwhile is refused.
    let e = revert("git", r.path(), &other).unwrap_err();
    assert_eq!(code(e), "err.op.inProgress");

    crate::merge::abort_operation("git", r.path()).unwrap();
    assert_eq!(r.git(&["rev-parse", "HEAD"]), before);
    assert_eq!(r.git(&["status", "--porcelain"]).trim(), "");
    assert!(crate::merge::operation("git", r.path()).unwrap().is_none());
}

#[test]
fn cherry_pick_that_would_be_empty_is_cancelled() {
    let r = repo();
    let head = r.git(&["rev-parse", "HEAD"]).trim().to_string();
    let e = cherry_pick("git", r.path(), &head).unwrap_err();
    assert_eq!(code(e), "err.pick.empty");
    assert_eq!(r.git(&["status", "--porcelain"]).trim(), "");
    assert!(crate::merge::operation("git", r.path()).unwrap().is_none());
}

#[test]
fn cherry_pick_refused_by_git_with_a_dirty_tree_leaves_no_trace() {
    let r = repo();
    let feature = r.git(&["rev-parse", "feature~1"]).trim().to_string();
    r.write("feature.txt", "in the way\n");
    r.git(&["add", "feature.txt"]);
    let e = cherry_pick("git", r.path(), &feature).unwrap_err();
    assert!(matches!(e, GitError::Failed { .. }), "{e:?}");
    assert_eq!(r.git(&["status", "--porcelain"]).trim(), "A  feature.txt");
}

#[test]
fn revert_a_commit_and_a_merge() {
    let r = repo();
    let before = r
        .git(&["rev-list", "--count", "HEAD"])
        .trim()
        .parse::<u32>()
        .unwrap();
    let merge = r.git(&["rev-parse", "HEAD"]).trim().to_string();
    revert("git", r.path(), &merge).unwrap();
    assert!(r
        .git(&["log", "-1", "--format=%s"])
        .starts_with("Revert \"commit 3\""));
    assert_eq!(
        r.git(&["rev-list", "--count", "HEAD"])
            .trim()
            .parse::<u32>()
            .unwrap(),
        before + 1
    );

    // A merge commit is reverted against its first parent.
    r.git(&["merge", "--no-ff", "-q", "-m", "merge feature", "feature"]);
    let merge = r.git(&["rev-parse", "HEAD"]).trim().to_string();
    revert("git", r.path(), &merge).unwrap();
    assert!(!r.path().join("feature.txt").exists());
}

#[test]
fn revert_with_a_conflict_waits_and_can_be_abandoned() {
    let r = repo();
    // commit 2 changed file.txt; commit 3 changed it again: reverting 2 conflicts.
    let c2 = r.git(&["rev-parse", "HEAD~1"]).trim().to_string();
    let before = r.git(&["rev-parse", "HEAD"]);
    assert_eq!(revert("git", r.path(), &c2).unwrap(), Outcome::Conflicts);
    assert_eq!(
        crate::merge::operation("git", r.path())
            .unwrap()
            .unwrap()
            .kind,
        crate::merge::OperationKind::Revert
    );
    crate::merge::abort_operation("git", r.path()).unwrap();
    assert_eq!(r.git(&["rev-parse", "HEAD"]), before);
    assert_eq!(r.git(&["status", "--porcelain"]).trim(), "");
}

#[test]
fn reset_modes() {
    let r = repo();
    let first = r.git(&["rev-parse", "main~2"]).trim().to_string();
    let second = r.git(&["rev-parse", "main~1"]).trim().to_string();

    reset("git", r.path(), &second, ResetMode::Soft).unwrap();
    assert_eq!(r.git(&["rev-parse", "HEAD"]).trim(), second);
    assert!(
        r.git(&["status", "--porcelain"]).starts_with("M  file.txt"),
        "kept in the index"
    );

    reset("git", r.path(), &first, ResetMode::Mixed).unwrap();
    assert_eq!(r.git(&["rev-parse", "HEAD"]).trim(), first);
    assert!(
        r.git(&["status", "--porcelain"]).starts_with(" M file.txt"),
        "kept in the files"
    );

    reset("git", r.path(), &first, ResetMode::Hard).unwrap();
    assert_eq!(r.git(&["status", "--porcelain"]).trim(), "");
    assert_eq!(
        std::fs::read_to_string(r.path().join("file.txt")).unwrap(),
        "line 1\n"
    );

    let e = reset("git", r.path(), "--hard", ResetMode::Hard).unwrap_err();
    assert_eq!(code(e), "err.history.badId");
}

/// Three commits on a side branch, each adding its own file (`one.txt`, `two.txt`, `three.txt`), and `main` back in front.
fn side_commits(r: &TestRepo) -> Vec<String> {
    r.git(&["switch", "-q", "-c", "side", "main"]);
    let mut oids = Vec::new();
    for name in ["one", "two", "three"] {
        r.write(&format!("{name}.txt"), &format!("{name}\n"));
        r.commit_all(&format!("add {name}"));
        oids.push(r.git(&["rev-parse", "HEAD"]).trim().to_string());
    }
    r.git(&["switch", "-q", "main"]);
    oids
}

#[test]
fn several_commits_are_picked_in_the_order_given() {
    let r = repo();
    let oids = side_commits(&r);
    assert_eq!(
        cherry_pick_many("git", r.path(), &oids).unwrap(),
        Outcome::Done
    );
    let log = r.git(&["log", "-3", "--format=%s"]);
    assert_eq!(
        log.lines().collect::<Vec<_>>(),
        ["add three", "add two", "add one"]
    );
    for f in ["one.txt", "two.txt", "three.txt"] {
        assert!(r.path().join(f).exists(), "{f}");
    }
}

#[test]
fn a_conflict_in_the_middle_stops_there_and_continuing_goes_on_with_the_rest() {
    let r = repo();
    let oids = side_commits(&r);
    // `two.txt` exists on main with other contents: the second pick conflicts.
    r.write("two.txt", "mine\n");
    r.commit_all("my two");
    assert_eq!(
        cherry_pick_many("git", r.path(), &oids).unwrap(),
        Outcome::Conflicts
    );
    assert!(r.path().join("one.txt").exists(), "the first one is done");
    assert!(!r.path().join("three.txt").exists(), "the last one waits");
    r.write("two.txt", "resolved\n");
    r.git(&["add", "two.txt"]);
    assert_eq!(
        crate::merge::continue_operation("git", r.path(), None).unwrap(),
        Outcome::Done
    );
    assert!(r.path().join("three.txt").exists());
    assert!(crate::merge::operation("git", r.path()).unwrap().is_none());
}

#[test]
fn a_conflict_can_be_abandoned_and_everything_comes_back() {
    let r = repo();
    let oids = side_commits(&r);
    r.write("two.txt", "mine\n");
    r.commit_all("my two");
    let before = r.git(&["rev-parse", "HEAD"]);
    cherry_pick_many("git", r.path(), &oids).unwrap();
    crate::merge::abort_operation("git", r.path()).unwrap();
    assert_eq!(r.git(&["rev-parse", "HEAD"]), before);
    assert!(!r.path().join("one.txt").exists());
}

#[test]
fn nothing_to_pick_or_a_merge_among_many_is_refused() {
    let r = repo();
    let oids = side_commits(&r);
    let e = cherry_pick_many("git", r.path(), &[]).unwrap_err();
    assert_eq!(code(e), "err.pick.nothing");
    let e = cherry_pick_many("git", r.path(), &["--all".to_string()]).unwrap_err();
    assert_eq!(code(e), "err.history.badId");
    r.git(&["merge", "--no-ff", "-q", "-m", "merge side", "side"]);
    let merge = r.git(&["rev-parse", "HEAD"]).trim().to_string();
    r.git(&["reset", "-q", "--hard", "HEAD~1"]);
    let e = cherry_pick_many("git", r.path(), &[oids[0].clone(), merge]).unwrap_err();
    assert_eq!(code(e), "err.pick.mergeInMany");
}
