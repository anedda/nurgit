use nurgit_testrepo::TestRepo;

use std::fs;

use super::*;
use crate::coded::Coded;

fn code(e: GitError) -> String {
    e.coded().code.to_string()
}

fn by(r: &TestRepo, name: &str, message: &str) {
    r.git(&["add", "-A"]);
    let author = format!("--author={name} <{}@example.invalid>", name.to_lowercase());
    r.git(&["commit", "-q", &author, "-m", message]);
}

/// Ada: three commits (Rust and a lockfile), Grace: one (a Python file in a folder).
fn team() -> TestRepo {
    let r = TestRepo::empty();
    r.write("src/lib.rs", "one\ntwo\nthree\n");
    r.write("Cargo.lock", "a\nb\nc\nd\ne\n");
    by(&r, "Ada", "first");
    r.write("src/lib.rs", "one\ntwo\nthree\nfour\n");
    by(&r, "Ada", "second");
    r.write("tools/run.py", "print(1)\nprint(2)\n");
    by(&r, "Grace", "a script");
    r.write("src/lib.rs", "one\ntwo\nthree\nfour\nfive\n");
    by(&r, "Ada", "third");
    r
}

fn q() -> OverviewQuery {
    OverviewQuery::default()
}

#[test]
fn the_numbers_of_a_small_team() {
    let r = team();
    let o = overview("git", r.path(), &q(), true).unwrap();
    assert_eq!(o.commits, 4);
    assert_eq!(o.contributors, 2);
    assert_eq!(o.authors[0].name, "Ada");
    assert_eq!(o.authors[0].commits, 3);
    assert_eq!(o.authors[1].name, "Grace");
    // Ada: 3 + 5 lines of the first commit, then 1, then 1.
    assert_eq!(o.authors[0].added, 3 + 5 + 1 + 1);
    assert_eq!(o.authors[1].added, 2);
    assert_eq!(o.bus_factor, 1, "Ada alone wrote 75% of the commits");
    assert_eq!(o.heat.len(), 7 * 24);
    assert_eq!(o.heat.iter().sum::<u32>(), 4);
    assert_eq!(
        o.by_month,
        vec![MonthCount {
            month: "2026-01".into(),
            commits: 4
        }]
    );
    assert_eq!(o.all_authors, vec!["Ada".to_string(), "Grace".to_string()]);
    assert!(o.repo_bytes > 0);
    assert_eq!(o.branches, 1);
    assert!(!o.truncated);
}

#[test]
fn the_files_that_are_there_now_are_counted_by_language() {
    let r = team();
    let o = overview("git", r.path(), &q(), true).unwrap();
    let find = |n: &str| o.languages.iter().find(|l| l.name == n).cloned();
    assert_eq!(
        find("Rust"),
        Some(Language {
            name: "Rust".into(),
            lines: 5,
            files: 1
        })
    );
    assert_eq!(find("Python").map(|l| l.lines), Some(2));
    assert!(find("Config").is_none(), "Cargo.lock is not a config file");
    assert_eq!(
        o.total_lines,
        5 + 2 + 5,
        "lockfile lines count unless they are left out"
    );
    let o = overview(
        "git",
        r.path(),
        &OverviewQuery {
            exclude_generated: true,
            ..q()
        },
        true,
    )
    .unwrap();
    assert_eq!(o.total_lines, 5 + 2);
    assert_eq!(
        o.authors[0].added,
        3 + 1 + 1,
        "the lockfile lines are left out of the authors too"
    );
}

#[test]
fn one_author_or_one_folder() {
    let r = team();
    let o = overview(
        "git",
        r.path(),
        &OverviewQuery {
            author: Some("Grace".into()),
            ..q()
        },
        true,
    )
    .unwrap();
    assert_eq!(o.commits, 1);
    assert_eq!(o.contributors, 1);
    assert_eq!(o.all_authors.len(), 2, "the filter still offers everybody");
    let o = overview(
        "git",
        r.path(),
        &OverviewQuery {
            path: Some("/tools/".into()),
            ..q()
        },
        true,
    )
    .unwrap();
    assert_eq!(o.commits, 1);
    assert_eq!(o.query.path.as_deref(), Some("tools"));
    assert_eq!(o.languages.len(), 1);
}

#[test]
fn a_branch_and_a_period() {
    let r = team();
    r.git(&["switch", "-q", "-c", "side", "HEAD~2"]);
    r.write("side.txt", "x\n");
    by(&r, "Linus", "on the side");
    r.git(&["switch", "-q", "main"]);
    let main = overview(
        "git",
        r.path(),
        &OverviewQuery {
            branch: Some("main".into()),
            ..q()
        },
        true,
    )
    .unwrap();
    let side = overview(
        "git",
        r.path(),
        &OverviewQuery {
            branch: Some("side".into()),
            ..q()
        },
        true,
    )
    .unwrap();
    let all = overview("git", r.path(), &q(), true).unwrap();
    assert_eq!((main.commits, side.commits, all.commits), (4, 3, 5));
    assert_eq!(all.branches, 2);
    // The commits are from January 2026: a period of one month ago has none of them.
    let recent = overview("git", r.path(), &OverviewQuery { months: 1, ..q() }, true).unwrap();
    assert_eq!(recent.commits, 0);
    assert!(recent.commits_before.is_some());
    let wide = overview("git", r.path(), &OverviewQuery { months: 600, ..q() }, true).unwrap();
    assert_eq!(wide.commits, 5);
    assert!(
        wide.by_month.len() <= 600 && wide.by_month.iter().map(|m| m.commits).sum::<u32>() == 5
    );
}

#[test]
fn a_branch_that_does_not_exist_is_refused() {
    let r = team();
    let e = overview(
        "git",
        r.path(),
        &OverviewQuery {
            branch: Some("nope".into()),
            ..q()
        },
        true,
    )
    .unwrap_err();
    assert_eq!(code(e), "err.branch.missing");
    let e = overview(
        "git",
        r.path(),
        &OverviewQuery {
            branch: Some("--all".into()),
            ..q()
        },
        true,
    )
    .unwrap_err();
    assert_eq!(code(e), "err.ref.invalidName");
}

#[test]
fn a_repository_with_no_commit_gives_an_empty_overview() {
    let r = TestRepo::empty();
    let o = overview("git", r.path(), &q(), true).unwrap();
    assert_eq!((o.commits, o.contributors, o.total_lines), (0, 0, 0));
    assert!(o.by_month.is_empty() && o.authors.is_empty());
}

#[test]
fn the_answer_is_kept_until_a_branch_moves() {
    let r = team();
    let first = overview("git", r.path(), &q(), false).unwrap();
    let dir = r.path().join(".git").join("nurgit");
    assert_eq!(
        fs::read_dir(&dir).unwrap().count(),
        1,
        "one answer was kept"
    );
    // A file in the cache is what is returned, as long as the question matches.
    let again = overview("git", r.path(), &q(), false).unwrap();
    assert_eq!(first, again);
    r.write("more.txt", "m\n");
    by(&r, "Ada", "fourth");
    let moved = overview("git", r.path(), &q(), false).unwrap();
    assert_eq!(moved.commits, 5, "a new commit is a new question");
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
}
