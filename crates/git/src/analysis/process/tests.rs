use nurgit_testrepo::TestRepo;

use super::*;
use crate::coded::Coded;

fn code(e: GitError) -> String {
    e.coded().code.to_string()
}

#[test]
fn conventional_messages_are_told_by_their_type() {
    assert_eq!(conventional_type("feat: add the thing"), Some("feat"));
    assert_eq!(conventional_type("fix(ui)!: break nothing"), Some("fix"));
    assert_eq!(conventional_type("chore(deps): update"), Some("chore"));
    for bad in [
        "update",
        "Fix: capital",
        "feat:",
        "feature: x",
        "feat(scope: x",
        "wip",
        "",
    ] {
        assert_eq!(conventional_type(bad), None, "{bad:?}");
    }
}

#[test]
fn a_correction_is_a_fix_or_a_revert_by_type_or_by_first_word() {
    for yes in [
        "fix: a",
        "Fix typo",
        "Revert \"x\"",
        "hotfix login",
        "fix",
        "bugfix: y",
        "revert: z",
    ] {
        assert!(is_fix(yes), "{yes:?}");
    }
    for no in [
        "fixture: add",
        "prefix the names",
        "feat: fix nothing",
        "refactor: x",
        "update",
    ] {
        assert!(!is_fix(no), "{no:?}");
    }
}

fn history() -> TestRepo {
    let r = TestRepo::empty();
    let c = |file: &str, body: &str, msg: &str| {
        r.write(file, body);
        r.commit_all(msg);
    };
    c("a.txt", "1\n2\n3\n4\n5\n", "feat: a");
    c("b.txt", &"b\n".repeat(60), "feat(ui): b");
    r.git(&["branch", "old"]);
    c("a.txt", "1\n2\n3\n4\nfive\n", "fix: a again");
    r.git(&["branch", "work", "HEAD~1"]);
    r.git(&["switch", "-q", "work"]);
    r.write("w.txt", "w\n");
    r.commit_all("work in progress");
    r.git(&["switch", "-q", "main"]);
    c("c.txt", "c\n", "update stuff");
    c("d.txt", "d\n", "update stuff");
    c("e.txt", &"e\n".repeat(1500), "chore: deps");
    r.git(&["tag", "v1", "HEAD~3"]);
    r.git(&["tag", "-a", "-m", "second", "v2"]);
    r
}

#[test]
fn the_messages_the_sizes_and_the_quick_corrections() {
    let r = history();
    let p = process_report("git", r.path(), &ProcessQuery::default(), true).unwrap();
    // main has six, `work` one more: seven with "--all".
    assert_eq!(p.commits, 7);
    let p = process_report(
        "git",
        r.path(),
        &ProcessQuery {
            branch: Some("main".into()),
            ..ProcessQuery::default()
        },
        true,
    )
    .unwrap();
    assert_eq!(p.commits, 6);
    assert_eq!(p.conforming, 4);
    let n = |t: &str| p.by_type.iter().find(|e| e.name == t).unwrap().count;
    assert_eq!((n("feat"), n("fix"), n("chore"), n("docs")), (2, 1, 1, 0));
    assert_eq!(
        p.bad_examples,
        vec![TypeCount {
            name: "update stuff".into(),
            count: 2
        }]
    );
    // Lines changed: 5, 60, 2 (one line replaced), 1, 1, 1500.
    assert_eq!(p.size_buckets, vec![4, 0, 1, 0, 1]);
    assert_eq!((p.median_lines, p.p90_lines), (2, 1500));
    // The correction touches the file of the first commit, a few minutes after it.
    assert_eq!(p.fix_months.len(), 1);
    assert_eq!(
        (p.fix_months[0].commits, p.fix_months[0].quick_fixes),
        (6, 1)
    );
    assert!(p.median_gap_secs.is_some_and(|g| g > 0 && g < 3600));
}

#[test]
fn the_latest_releases_and_the_days_between_them() {
    let r = history();
    let p = process_report("git", r.path(), &ProcessQuery::default(), true).unwrap();
    let names: Vec<&str> = p.tags.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["v2", "v1"], "newest first");
    assert_eq!(p.tags[0].days_since_previous, Some(0));
    assert_eq!(p.tags[0].commits, Some(3), "three commits from v1 to v2");
    assert_eq!(
        p.tags[1].days_since_previous, None,
        "nothing before the first"
    );
    assert_eq!(p.median_tag_days, Some(0));
}

#[test]
fn the_branches_that_were_left_behind() {
    let r = history();
    let p = process_report("git", r.path(), &ProcessQuery::default(), true).unwrap();
    assert_eq!(p.branch_count, 2, "the current branch is not in the list");
    assert_eq!(p.flagged_branches, 2);
    let old = p.branches.iter().find(|b| b.name == "old").unwrap();
    assert_eq!((old.state, old.ahead), (BranchState::Merged, 0));
    let work = p.branches.iter().find(|b| b.name == "work").unwrap();
    // Its commit is from the start of 2026: long ago by now, and 4 commits behind.
    assert_eq!(
        (work.state, work.ahead, work.behind),
        (BranchState::Stale, 1, 4)
    );
    assert_eq!(p.branches[0].name, "work", "stale first, then merged");
}

#[test]
fn nothing_to_say_about_an_empty_repository_and_a_bad_branch_is_refused() {
    let r = TestRepo::empty();
    let p = process_report("git", r.path(), &ProcessQuery::default(), true).unwrap();
    assert_eq!((p.commits, p.branch_count), (0, 0));
    assert!(p.fix_months.is_empty() && p.tags.is_empty() && p.median_gap_secs.is_none());
    let r = history();
    let e = process_report(
        "git",
        r.path(),
        &ProcessQuery {
            branch: Some("nope".into()),
            ..ProcessQuery::default()
        },
        true,
    )
    .unwrap_err();
    assert_eq!(code(e), "err.branch.missing");
}

#[test]
fn the_answer_is_kept() {
    let r = history();
    let first = process_report("git", r.path(), &ProcessQuery::default(), false).unwrap();
    let again = process_report("git", r.path(), &ProcessQuery::default(), false).unwrap();
    assert_eq!(first, again);
    let kept = std::fs::read_dir(r.path().join(".git").join("nurgit"))
        .unwrap()
        .filter(|e| {
            e.as_ref()
                .unwrap()
                .file_name()
                .to_string_lossy()
                .starts_with("process-")
        })
        .count();
    assert_eq!(kept, 1);
}

#[test]
fn percentiles_by_the_nearest_rank() {
    assert_eq!(percentile(&[], 50), 0);
    assert_eq!(percentile(&[7], 90), 7);
    assert_eq!(percentile(&[1, 2, 3, 4], 50), 2);
    assert_eq!(percentile(&[1, 2, 3, 4], 90), 4);
}
