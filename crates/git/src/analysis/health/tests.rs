use nurgit_testrepo::TestRepo;

use super::*;
use crate::coded::Coded;

fn code(e: GitError) -> String {
    e.coded().code.to_string()
}

fn by(r: &TestRepo, name: &str, message: &str) {
    r.git(&["add", "-A"]);
    let author = format!("--author={name} <{}@example.invalid>", name.to_lowercase());
    r.git(&[
        "commit",
        "-q",
        "--allow-empty-message",
        &author,
        "-m",
        message,
    ]);
}

/// Deeply nested and flat code that change as often, a file and its test, two files in different folders that go
/// together, and three bad commits.
fn project() -> TestRepo {
    let r = TestRepo::empty();
    let nested = |n: usize| {
        let mut s = String::new();
        for i in 0..n {
            s.push_str(&format!("fn f{i}() {{\n    if a {{\n        if b {{\n            if c {{\n                x();\n            }}\n        }}\n    }}\n}}\n"));
        }
        s
    };
    for i in 1..=10 {
        r.write("src/core.rs", &nested(i));
        if i <= 6 {
            r.write("tests/core_test.rs", &format!("t{i}\n"));
        }
        by(
            &r,
            if i == 10 { "Grace" } else { "Ada" },
            &format!("feat: core {i}"),
        );
    }
    for i in 1..=10 {
        r.write("src/flat.rs", &format!("{}\n", "x();\n".repeat(i)));
        by(
            &r,
            if i == 10 { "Grace" } else { "Ada" },
            &format!("feat: flat {i}"),
        );
    }
    for i in 1..=10 {
        r.write("docs/readme.md", &format!("version {i}\n"));
        by(&r, "Ada", &format!("docs: readme {i}"));
    }
    for i in 1..=6 {
        r.write("web/app.ts", &format!("a{i}\n"));
        r.write("api/handler.ts", &format!("h{i}\n"));
        by(&r, "Ada", &format!("feat: web {i}"));
        r.write("lib/a.rs", &format!("a{i}\n"));
        r.write("lib/b.rs", &format!("b{i}\n"));
        by(&r, "Ada", &format!("feat: lib {i}"));
    }
    r.write("misc.txt", "m\n");
    by(&r, "Linus", "wip");
    r.write("unnamed.txt", "u\n");
    by(&r, "Linus", "");
    for i in 0..MANY_FILES {
        r.write(&format!("bulk/f{i}.txt"), "b\n");
    }
    by(&r, "Grace", "import the bulk");
    r
}

#[test]
fn the_hotspots_are_the_files_changed_often_and_hard_to_read() {
    let r = project();
    let h = health_report("git", r.path(), &HealthQuery::default(), true).unwrap();
    let names: Vec<&str> = h.hotspots.iter().map(|x| x.path.as_str()).collect();
    assert_eq!(
        names[0], "src/core.rs",
        "the nested code scores more than the flat one: {names:?}"
    );
    assert!(names.contains(&"src/flat.rs"));
    assert!(
        !names.contains(&"docs/readme.md"),
        "text and notes are not code"
    );
    let core = &h.hotspots[0];
    assert_eq!(
        (core.commits, core.score, core.level),
        (10, 100, Level::High)
    );
    let flat = h.hotspots.iter().find(|x| x.path == "src/flat.rs").unwrap();
    assert!(flat.complexity < core.complexity && flat.level != Level::High);
}

#[test]
fn files_that_change_together_and_what_kind_of_pair_they_are() {
    let r = project();
    let h = health_report("git", r.path(), &HealthQuery::default(), true).unwrap();
    let find = |a: &str, b: &str| {
        h.coupling
            .iter()
            .find(|c| (c.a == a && c.b == b) || (c.a == b && c.b == a))
    };
    let test = find("src/core.rs", "tests/core_test.rs").expect("a file and its test");
    assert_eq!(test.kind, CouplingKind::Test);
    assert_eq!(test.shared, 6);
    let apart = find("web/app.ts", "api/handler.ts").expect("two folders");
    assert_eq!(
        (apart.kind, apart.percent, apart.shared),
        (CouplingKind::OtherFolder, 100, 6)
    );
    // The pair of the same folder: core and flat change in every commit.
    let same = find("lib/a.rs", "lib/b.rs").unwrap();
    assert_eq!((same.kind, same.percent), (CouplingKind::SameFolder, 100));
    assert!(
        h.coupling.windows(2).all(|w| w[0].percent >= w[1].percent),
        "the closest first"
    );
}

#[test]
fn who_writes_a_folder() {
    let r = project();
    let h = health_report("git", r.path(), &HealthQuery::default(), true).unwrap();
    let src = h.folders.iter().find(|f| f.name == "src/").unwrap();
    assert_eq!(
        (src.commits, src.author.as_str(), src.share, src.level),
        (20, "Ada", 90, Level::High)
    );
    assert!(
        h.folders.iter().all(|f| f.commits >= 10),
        "a folder with a few commits says nothing"
    );
    assert!(
        !h.folders.iter().any(|f| f.name == "web/"),
        "web has 6 commits"
    );
    let docs = h.folders.iter().find(|f| f.name == "docs/").unwrap();
    assert_eq!((docs.share, docs.level), (100, Level::High));
}

#[test]
fn the_commits_worth_a_second_look() {
    let r = project();
    let h = health_report("git", r.path(), &HealthQuery::default(), true).unwrap();
    let reasons: Vec<(&str, SuspectReason)> = h
        .suspects
        .iter()
        .map(|s| (s.subject.as_str(), s.reason))
        .collect();
    assert_eq!(
        reasons,
        [
            ("import the bulk", SuspectReason::ManyFiles),
            ("", SuspectReason::Empty),
            ("wip", SuspectReason::Generic)
        ],
        "the newest first"
    );
    assert_eq!(h.suspects[0].files, MANY_FILES as u32);
    assert_eq!(h.suspects[0].oid.len(), 40);
}

#[test]
fn a_folder_and_a_period_narrow_it_down_and_the_rest_is_refused_or_empty() {
    let r = project();
    let h = health_report(
        "git",
        r.path(),
        &HealthQuery {
            path: Some("web/".into()),
            ..HealthQuery::default()
        },
        true,
    )
    .unwrap();
    assert_eq!(h.commits, 6);
    assert!(h.hotspots.iter().all(|x| x.path.starts_with("web/")));
    let none = health_report(
        "git",
        r.path(),
        &HealthQuery {
            months: 1,
            ..HealthQuery::default()
        },
        true,
    )
    .unwrap();
    assert_eq!(none.commits, 0);
    let e = health_report(
        "git",
        r.path(),
        &HealthQuery {
            branch: Some("nope".into()),
            ..HealthQuery::default()
        },
        true,
    )
    .unwrap_err();
    assert_eq!(code(e), "err.branch.missing");
    let empty = TestRepo::empty();
    let h = health_report("git", empty.path(), &HealthQuery::default(), true).unwrap();
    assert!(h.hotspots.is_empty() && h.suspects.is_empty());
}

#[test]
fn complexity_grows_with_the_indentation_and_ignores_blank_lines() {
    assert_eq!(complexity(""), 0);
    assert_eq!(complexity("a\nb\n"), 2);
    assert_eq!(complexity("a\n\n    b\n        c\n"), 1 + 2 + 3);
    assert_eq!(complexity("\tx\n"), 2, "a tab is one level");
}

#[test]
fn generic_messages_and_pairs_of_a_file_and_its_test() {
    for yes in ["wip", "WIP", "fix", "Update.", "  changes ", "...", ""] {
        assert!(is_generic_message(yes), "{yes:?}");
    }
    for no in ["fix: the login", "add the parser", "wip: parser"] {
        assert!(!is_generic_message(no), "{no:?}");
    }
    assert!(is_test_pair("src/a.ts", "src/a.test.ts"));
    assert!(is_test_pair("pkg/a.py", "pkg/test_a.py"));
    assert!(is_test_pair("src/lib.rs", "tests/lib.rs"));
    assert!(!is_test_pair("src/a.ts", "src/b.ts"));
    assert!(!is_test_pair("a_test.rs", "b_test.rs"));
}
