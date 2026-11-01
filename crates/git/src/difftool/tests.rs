use nurgit_testrepo::TestRepo;

use super::*;

/// A repository with a tool "fake" that writes what it was asked to compare into `seen.txt` (outside the repository).
fn repo_with_fake_tool() -> (TestRepo, tempfile::TempDir) {
    let repo = TestRepo::empty();
    let out = tempfile::tempdir().unwrap();
    let seen = out.path().join("seen.txt");
    repo.git(&[
        "config",
        "difftool.fake.cmd",
        &format!(
            "echo \"$(cat \"$LOCAL\")|$(cat \"$REMOTE\")\" > '{}'",
            seen.display()
        ),
    ]);
    (repo, out)
}

fn seen(out: &tempfile::TempDir) -> String {
    std::fs::read_to_string(out.path().join("seen.txt"))
        .unwrap()
        .trim()
        .to_string()
}

fn run(
    repo: &TestRepo,
    path: &str,
    target: &DiffTarget,
    tool: Option<&str>,
) -> Result<(), GitError> {
    // The tool is short: `start` + wait, so that the test can read what it wrote.
    let mut child = start("git", repo.path(), path, target, tool)?;
    let status = child.wait().unwrap();
    if status.success() {
        Ok(())
    } else {
        Err(GitError::Failed {
            code: status.code(),
            stderr: String::new(),
        })
    }
}

#[test]
fn the_working_tree_against_the_index() {
    let (repo, out) = repo_with_fake_tool();
    repo.write("a.txt", "one\n");
    repo.commit_all("first");
    repo.write("a.txt", "two\n");
    run(&repo, "a.txt", &DiffTarget::Unstaged, Some("fake")).unwrap();
    assert_eq!(seen(&out), "one|two");
}

#[test]
fn the_index_against_the_last_commit() {
    let (repo, out) = repo_with_fake_tool();
    repo.write("a.txt", "one\n");
    repo.commit_all("first");
    repo.write("a.txt", "two\n");
    repo.git(&["add", "a.txt"]);
    repo.write("a.txt", "three\n");
    run(&repo, "a.txt", &DiffTarget::Staged, Some("fake")).unwrap();
    assert_eq!(seen(&out), "one|two");
}

#[test]
fn a_file_of_a_commit_against_its_parent_and_the_first_commit_against_nothing() {
    let (repo, out) = repo_with_fake_tool();
    repo.write("a.txt", "one\n");
    let first = repo.commit_all("first");
    repo.write("a.txt", "two\n");
    let second = repo.commit_all("second");
    run(
        &repo,
        "a.txt",
        &DiffTarget::Commit(second.clone()),
        Some("fake"),
    )
    .unwrap();
    assert_eq!(seen(&out), "one|two");
    run(&repo, "a.txt", &DiffTarget::Commit(first), Some("fake")).unwrap();
    assert_eq!(seen(&out), "|one");
}

#[test]
fn a_name_with_odd_characters_is_a_path_and_not_a_pattern() {
    let (repo, out) = repo_with_fake_tool();
    repo.write("a b[1].txt", "one\n");
    repo.write("other.txt", "x\n");
    repo.commit_all("first");
    repo.write("a b[1].txt", "two\n");
    repo.write("other.txt", "y\n");
    run(&repo, "a b[1].txt", &DiffTarget::Unstaged, Some("fake")).unwrap();
    assert_eq!(seen(&out), "one|two");
}

#[test]
fn the_name_of_the_tool_and_the_id_are_checked_before_git_runs() {
    let repo = TestRepo::empty();
    for bad in ["", "-x", "a b", "a;b", "--tool=x", "a/b"] {
        assert!(
            matches!(
                arguments("git", repo.path(), "a", &DiffTarget::Unstaged, Some(bad)),
                Err(GitError::Refused {
                    code: "err.difftool.badName",
                    ..
                })
            ),
            "{bad:?}"
        );
    }
    assert!(matches!(
        arguments(
            "git",
            repo.path(),
            "a",
            &DiffTarget::Commit("--output=x".into()),
            None
        ),
        Err(GitError::Refused {
            code: "err.history.badId",
            ..
        })
    ));
    let args = arguments("git", repo.path(), "a", &DiffTarget::Unstaged, Some("meld")).unwrap();
    assert!(args.iter().any(|a| a == "--tool=meld"));
    assert_eq!(args[args.len() - 2], "--");
}

#[test]
fn a_tool_that_does_not_exist_is_told_at_once() {
    let repo = TestRepo::empty();
    repo.write("a.txt", "one\n");
    repo.commit_all("first");
    repo.write("a.txt", "two\n");
    let r = open_difftool(
        "git",
        repo.path(),
        "a.txt",
        &DiffTarget::Unstaged,
        Some("no-such-tool-here"),
    );
    assert!(matches!(r, Err(GitError::Failed { .. })), "{r:?}");
}

#[test]
fn a_tool_that_stays_open_is_not_waited_for() {
    let repo = TestRepo::empty();
    repo.git(&["config", "difftool.slow.cmd", "sleep 30"]);
    repo.write("a.txt", "one\n");
    repo.commit_all("first");
    repo.write("a.txt", "two\n");
    let begun = Instant::now();
    open_difftool(
        "git",
        repo.path(),
        "a.txt",
        &DiffTarget::Unstaged,
        Some("slow"),
    )
    .unwrap();
    assert!(begun.elapsed() < Duration::from_secs(5));
}
