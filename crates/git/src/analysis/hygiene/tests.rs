use nurgit_testrepo::TestRepo;

use super::*;

#[test]
fn names_that_break_on_other_systems() {
    use NameProblem::*;
    assert_eq!(name_problems(b"src/main.rs"), vec![]);
    assert_eq!(name_problems(b"docs/aux.txt"), vec![Reserved]);
    assert_eq!(name_problems(b"CON"), vec![Reserved]);
    assert_eq!(name_problems(b"x/com1.log"), vec![Reserved]);
    assert_eq!(name_problems(b"x/lpt9"), vec![Reserved]);
    assert_eq!(
        name_problems(b"com10.txt"),
        vec![],
        "only com1 to com9 are reserved"
    );
    assert_eq!(name_problems(b"auxiliary.txt"), vec![]);
    assert_eq!(name_problems(b"dir./file.txt"), vec![TrailingDotOrSpace]);
    assert_eq!(name_problems(b"file "), vec![TrailingDotOrSpace]);
    assert_eq!(name_problems(b"what?.txt"), vec![BadCharacter]);
    assert_eq!(name_problems(b"a:b"), vec![BadCharacter]);
    assert_eq!(name_problems(b"back\\slash"), vec![BadCharacter]);
    assert_eq!(name_problems(b"tab\there"), vec![BadCharacter]);
    assert_eq!(name_problems(&[b'a', 0xff, b'b']), vec![NotUtf8]);
    assert_eq!(
        name_problems("é/è.txt".as_bytes()),
        vec![],
        "accents are fine"
    );
    let long = format!("{}/f.txt", "d".repeat(MAX_PORTABLE_PATH));
    assert_eq!(name_problems(long.as_bytes()), vec![TooLong]);
    assert_eq!(
        name_problems(b"aux./x?"),
        vec![Reserved, TrailingDotOrSpace, BadCharacter]
    );
}

/// The files go straight into the index: names like `aux.txt` or `Readme.txt` next to `readme.txt` cannot be created
/// on the disk of every system (Windows, macOS), and the report reads the index only.
fn repo() -> TestRepo {
    let r = TestRepo::empty();
    r.git(&["config", "core.autocrlf", "false"]);
    // Without this, git on a system where the case does not count would take `readme.txt` for `Readme.txt`.
    r.git(&["config", "core.ignoreCase", "false"]);
    let commit = |message: &str| r.git(&["commit", "-q", "-m", message]);
    r.add_to_index("src/main.rs", "fn main() {}\n");
    r.add_to_index("debug.log", "noise\n");
    r.add_to_index("notes.md", "notes\n");
    r.add_to_index("Readme.txt", "r\n");
    r.add_to_index("readme.txt", "R\n");
    r.add_to_index("Docs/a.md", "a\n");
    r.add_to_index("docs/b.md", "b\n");
    r.add_to_index("aux.txt", "device\n");
    r.add_to_index("crlf.txt", "a\r\nb\r\n");
    r.add_to_index("mixed.txt", "a\r\nb\n");
    r.add_to_index("lf.txt", "a\nb\n");
    commit("everything");
    // The log files are ignored from now on, but one is tracked.
    // This one is on the disk too: git reads the ignore rules from there.
    r.write(".gitignore", "*.log\n");
    r.add_to_index(".gitignore", "*.log\n");
    commit("ignore the logs");
    r.add_to_index_with_mode("notes.md", "notes\n", "100755");
    r.add_to_index_with_mode("src/main.rs", "fn main() {}\n", "100755");
    commit("modes");
    r
}

#[test]
fn files_that_are_tracked_though_they_are_ignored() {
    let r = repo();
    let h = hygiene_report("git", r.path()).unwrap();
    assert_eq!(h.tracked_ignored, vec!["debug.log".to_string()]);
    assert_eq!(h.tracked_ignored_total, 1);
}

#[test]
fn names_that_differ_only_by_case_files_and_folders() {
    let r = repo();
    let h = hygiene_report("git", r.path()).unwrap();
    let groups: Vec<Vec<&str>> = h
        .case_groups
        .iter()
        .map(|g| g.paths.iter().map(String::as_str).collect())
        .collect();
    assert!(
        groups.contains(&vec!["Readme.txt", "readme.txt"]),
        "{groups:?}"
    );
    assert!(groups.contains(&vec!["Docs/", "docs/"]), "{groups:?}");
    assert_eq!(groups.len(), 2);
}

#[test]
fn names_that_other_systems_refuse() {
    let r = repo();
    let h = hygiene_report("git", r.path()).unwrap();
    assert_eq!(
        h.bad_names,
        vec![BadName {
            path: "aux.txt".into(),
            problems: vec![NameProblem::Reserved]
        }]
    );
    assert_eq!(h.bad_names_total, 1);
}

#[test]
fn line_endings_and_executable_bits() {
    let r = repo();
    let h = hygiene_report("git", r.path()).unwrap();
    assert_eq!(h.mixed_eol, vec!["mixed.txt".to_string()]);
    assert_eq!(h.eol.mixed, 1);
    assert_eq!(h.eol.crlf, 1);
    assert!(h.eol.lf >= 5, "{:?}", h.eol);
    // notes.md is a document with the bit; main.rs is code and may well be run.
    assert_eq!(h.odd_exec, vec!["notes.md".to_string()]);
}

#[test]
fn branches_to_clean_up_on_the_server_and_here() {
    let r = repo();
    let tip = r.git(&["rev-parse", "HEAD"]).trim().to_string();
    let before = r.git(&["rev-parse", "HEAD~1"]).trim().to_string();
    r.git(&[
        "config",
        "remote.origin.url",
        "https://example.invalid/x.git",
    ]);
    r.git(&[
        "config",
        "remote.origin.fetch",
        "+refs/heads/*:refs/remotes/origin/*",
    ]);
    // A remote branch already in main, one that is behind with its own commit from long ago, and the pointer.
    r.git(&["update-ref", "refs/remotes/origin/old", &tip]);
    r.git(&["update-ref", "refs/remotes/origin/main", &tip]);
    r.git(&[
        "symbolic-ref",
        "refs/remotes/origin/HEAD",
        "refs/remotes/origin/main",
    ]);
    r.git(&["switch", "-q", "-c", "side", &before]);
    r.write("side.txt", "s\n");
    let side = r.commit_all("side work");
    r.git(&["switch", "-q", "main"]);
    r.git(&["update-ref", "refs/remotes/origin/side", &side]);
    // A local branch whose upstream is gone, merged, and another one with a commit that is not anywhere else.
    r.git(&["branch", "gone-merged", &tip]);
    r.git(&["config", "branch.gone-merged.remote", "origin"]);
    r.git(&[
        "config",
        "branch.gone-merged.merge",
        "refs/heads/gone-merged",
    ]);
    r.git(&["config", "branch.side.remote", "origin"]);
    r.git(&["config", "branch.side.merge", "refs/heads/side-deleted"]);
    // And one with an upstream that is still there.
    r.git(&["config", "branch.main.remote", "origin"]);
    r.git(&["config", "branch.main.merge", "refs/heads/main"]);

    let h = hygiene_report("git", r.path()).unwrap();
    let names: Vec<&str> = h.remote_branches.iter().map(|b| b.name.as_str()).collect();
    assert_eq!(
        h.remote_branch_count, 3,
        "{names:?}: the pointer origin/HEAD is not a branch"
    );
    let find = |n: &str| h.remote_branches.iter().find(|b| b.name == n).unwrap();
    assert_eq!(find("origin/old").state, BranchState::Merged);
    assert_eq!(find("origin/main").state, BranchState::Merged);
    assert_eq!(
        (
            find("origin/side").state,
            find("origin/side").ahead,
            find("origin/side").remote.as_str()
        ),
        (BranchState::Stale, 1, "origin")
    );
    assert_eq!(h.remote_flagged, 3);
    let gone: Vec<(&str, bool)> = h
        .gone_branches
        .iter()
        .map(|g| (g.name.as_str(), g.merged))
        .collect();
    assert_eq!(
        gone,
        [("gone-merged", true), ("side", false)],
        "merged ones first; the current branch is left out"
    );
    assert_eq!(h.gone_branches[1].upstream, "origin/side-deleted");
}

#[test]
fn a_repository_with_nothing_in_it_is_clean() {
    let r = TestRepo::empty();
    let h = hygiene_report("git", r.path()).unwrap();
    assert_eq!(h.files, 0);
    assert!(h.tracked_ignored.is_empty() && h.case_groups.is_empty() && h.bad_names.is_empty());
    assert!(h.remote_branches.is_empty() && h.gone_branches.is_empty());
}
