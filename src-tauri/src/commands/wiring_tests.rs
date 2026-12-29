//! The commands as the window calls them: with the states of the app (here in a mock app) and real repositories. What
//! each one does is tried in the crates `git`, `diff` and the others; here it is the wiring: that the arguments reach
//! the right function in the right order, that git comes from the state of the programs, and that the errors leave as
//! codes.

use super::*;
use crate::programs::ProgramsState;
use nurgit_git::{Area, MergeMode, Outcome, ResetMode, Scope};
use nurgit_testrepo::TestRepo;
use tauri::test::{mock_app, MockRuntime};
use tauri::{App, Manager};

fn app() -> App<MockRuntime> {
    let app = mock_app();
    app.manage(ProgramsState::default());
    app.manage(history::History::default());
    app.manage(network::Network::default());
    app
}

fn run<T>(job: impl std::future::Future<Output = T>) -> T {
    tauri::async_runtime::block_on(job)
}

fn root(repo: &TestRepo) -> String {
    repo.path().display().to_string()
}

fn code<T: std::fmt::Debug>(r: Result<T, nurgit_git::CodedError>) -> String {
    r.expect_err("a refusal was expected").code.to_string()
}

#[test]
fn git_comes_from_the_state_of_the_programs() {
    let app = app();
    let programs = app.state::<ProgramsState>();
    assert!(run(repository::git_version(programs)).is_ok());
    // A git that is not there: every command says so, with the code, and none starts another program.
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("programs.json");
    std::fs::write(&file, r#"{"git":"/no/such/git","editor":null}"#).unwrap();
    let broken = mock_app();
    broken.manage(ProgramsState::default());
    broken.state::<ProgramsState>().load(file);
    assert_eq!(
        code(run(repository::git_version(
            broken.state::<ProgramsState>()
        ))),
        "err.git.notFound"
    );
    let repo = TestRepo::linear(1);
    assert_eq!(
        code(run(refs::refs_list(
            root(&repo),
            broken.state::<ProgramsState>()
        ))),
        "err.git.notFound"
    );
}

#[test]
fn the_status_the_staging_and_the_commit_of_a_repository() {
    let app = app();
    let repo = TestRepo::linear(1);
    let info = run(repository::open_repository(root(&repo), app.state())).unwrap();
    assert_eq!(info.name, "repo");
    repo.write("new.txt", "hello\n");
    let status = run(repository::git_status(root(&repo), app.state())).unwrap();
    assert!(status.entries.iter().any(|e| e.path == "new.txt"));
    run(repository::stage_files(
        root(&repo),
        vec!["new.txt".into()],
        app.state(),
    ))
    .unwrap();
    let status = run(repository::git_status(root(&repo), app.state())).unwrap();
    assert_eq!(status.staged().len(), 1);
    run(repository::unstage_files(
        root(&repo),
        vec!["new.txt".into()],
        app.state(),
    ))
    .unwrap();
    run(repository::stage_all(root(&repo), app.state())).unwrap();
    run(repository::unstage_all(root(&repo), app.state())).unwrap();
    run(repository::stage_files(
        root(&repo),
        vec!["new.txt".into()],
        app.state(),
    ))
    .unwrap();
    let commit = run(repository::commit(
        root(&repo),
        "Add new".into(),
        false,
        app.state(),
    ))
    .unwrap();
    assert_eq!(commit.summary, "Add new");
    let last = run(repository::last_commit_message(root(&repo), app.state())).unwrap();
    assert_eq!(last.as_deref(), Some("Add new"));
    let recent = run(repository::recent_commit_messages(root(&repo), app.state())).unwrap();
    assert_eq!(recent.first().map(String::as_str), Some("Add new"));
    // A change that is thrown away.
    repo.write("new.txt", "changed\n");
    let diff = run(repository::file_diff(
        root(&repo),
        "new.txt".into(),
        Area::Unstaged,
        None,
        app.state(),
    ));
    assert!(diff.is_ok());
    run(repository::discard_files(
        root(&repo),
        vec!["new.txt".into()],
        app.state(),
    ))
    .unwrap();
    assert!(run(repository::git_status(root(&repo), app.state()))
        .unwrap()
        .entries
        .is_empty());
}

#[test]
fn a_folder_that_is_not_a_repository_is_refused_with_a_code() {
    let app = app();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().display().to_string();
    assert_eq!(
        code(run(repository::open_repository(path.clone(), app.state()))),
        "err.git.notARepository"
    );
    let started = run(repository::init_repository(path.clone(), app.state())).unwrap();
    // (The whole path may be written in another way by the system; the folder is the same.)
    assert_eq!(
        std::path::Path::new(&started.root).file_name(),
        dir.path().file_name()
    );
}

#[test]
fn the_history_is_read_once_and_served_by_windows() {
    let app = app();
    let repo = TestRepo::linear(3);
    let info = run(history::history_load(
        app.state(),
        root(&repo),
        Scope::All,
        app.state(),
    ))
    .unwrap();
    // What the window gets: the total of commits, in JSON.
    assert_eq!(serde_json::to_value(&info).unwrap()["total"], 3);
    let rows = history::history_rows(app.state(), 0, 10).unwrap();
    assert_eq!(rows.len(), 3);
    assert_eq!(
        history::history_position(app.state(), rows[1].oid.clone()).unwrap(),
        Some(1)
    );
    assert_eq!(
        history::history_position(app.state(), "0".repeat(40)).unwrap(),
        None
    );
    let detail = run(history::commit_detail(
        root(&repo),
        rows[0].oid.clone(),
        app.state(),
    ))
    .unwrap();
    assert_eq!(detail.oid, rows[0].oid);
    let cmp = run(history::compare_commits(
        root(&repo),
        rows[2].oid.clone(),
        rows[0].oid.clone(),
        app.state(),
    ));
    assert!(cmp.is_ok());
    let diff = run(history::commit_file_diff(
        root(&repo),
        rows[0].oid.clone(),
        "file.txt".into(),
        None,
        None,
        app.state(),
    ));
    assert!(diff.is_ok());
    assert!(run(history::blame(
        root(&repo),
        rows[0].oid.clone(),
        "file.txt".into(),
        app.state()
    ))
    .is_ok());
    assert!(run(history::file_history(
        root(&repo),
        "file.txt".into(),
        app.state()
    ))
    .is_ok());
    assert!(run(history::reflog(root(&repo), app.state())).is_ok());
    // The files of a commit and the text of one.
    let files = run(history::commit_files(
        root(&repo),
        rows[2].oid.clone(),
        app.state(),
    ))
    .unwrap();
    assert!(!files.is_empty());
    let text = run(history::commit_file(
        root(&repo),
        rows[2].oid.clone(),
        files[0].path.clone(),
        app.state(),
    ))
    .unwrap();
    assert!(matches!(text, nurgit_git::FileContent::Text { .. }));
    assert_eq!(
        code(run(history::commit_files(
            root(&repo),
            "HEAD".into(),
            app.state()
        ))),
        "err.history.badId"
    );
    // The branches that have a commit: `main` has all three.
    let containing = run(history::commit_containing(
        root(&repo),
        rows[2].oid.clone(),
        app.state(),
    ))
    .unwrap();
    assert_eq!(containing.branches, ["main"]);
    assert_eq!(
        code(run(history::commit_containing(
            root(&repo),
            "HEAD".into(),
            app.state()
        ))),
        "err.history.badId"
    );
}

#[test]
fn rows_before_a_history_is_read_are_refused_with_a_code() {
    let app = app();
    assert_eq!(
        code(history::history_rows(app.state(), 0, 10)),
        "err.history.notLoaded"
    );
}

#[test]
fn branches_tags_and_stashes() {
    let app = app();
    let repo = TestRepo::linear(2);
    let r = root(&repo);
    run(refs::branch_create(
        r.clone(),
        "topic".into(),
        None,
        false,
        app.state(),
    ))
    .unwrap();
    let list = run(refs::refs_list(r.clone(), app.state())).unwrap();
    assert!(list.branches.iter().any(|b| b.name == "topic"));
    run(refs::branch_rename(
        r.clone(),
        "topic".into(),
        "topic2".into(),
        app.state(),
    ))
    .unwrap();
    // The upstream: nothing to follow here (no remote), and nothing to stop.
    assert_eq!(
        code(run(refs::branch_set_upstream(
            r.clone(),
            "topic2".into(),
            Some("origin/main".into()),
            app.state()
        ))),
        "err.upstream.notRemote"
    );
    assert_eq!(
        code(run(refs::branch_set_upstream(
            r.clone(),
            "topic2".into(),
            None,
            app.state()
        ))),
        "err.upstream.none"
    );
    run(refs::branch_switch(r.clone(), "topic2".into(), app.state())).unwrap();
    assert_eq!(
        run(refs::refs_list(r.clone(), app.state()))
            .unwrap()
            .head
            .as_deref(),
        Some("topic2")
    );
    run(refs::branch_switch(r.clone(), "main".into(), app.state())).unwrap();
    run(refs::branch_delete(
        r.clone(),
        "topic2".into(),
        false,
        app.state(),
    ))
    .unwrap();
    run(refs::tag_create(
        r.clone(),
        "v1".into(),
        None,
        Some("first".into()),
        app.state(),
    ))
    .unwrap();
    assert!(run(refs::refs_list(r.clone(), app.state()))
        .unwrap()
        .tags
        .iter()
        .any(|t| t.name == "v1"));
    run(refs::tag_delete(r.clone(), "v1".into(), app.state())).unwrap();
    repo.write("file.txt", "work in progress\n");
    run(refs::stash_push(
        r.clone(),
        Some("wip".into()),
        false,
        app.state(),
    ))
    .unwrap();
    assert_eq!(
        run(refs::refs_list(r.clone(), app.state()))
            .unwrap()
            .stashes
            .len(),
        1
    );
    run(refs::stash_apply(r.clone(), 0, app.state())).unwrap();
    run(refs::stash_drop(r.clone(), 0, app.state())).unwrap();
    assert!(run(refs::refs_list(r, app.state()))
        .unwrap()
        .stashes
        .is_empty());
}

#[test]
fn reset_cherry_pick_and_revert() {
    let app = app();
    let repo = TestRepo::with_branch();
    let r = root(&repo);
    let feature_tip = repo.git(&["rev-parse", "feature"]).trim().to_string();
    let first = repo.git(&["rev-parse", "main~2"]).trim().to_string();
    // The last commit of `feature` changes the same place as `main` does: the pick stops on a conflict and waits.
    let picked = run(refs::cherry_pick(
        r.clone(),
        feature_tip.clone(),
        app.state(),
    ))
    .unwrap();
    assert_eq!(picked, Outcome::Conflicts);
    assert!(run(merge::operation_state(r.clone(), app.state()))
        .unwrap()
        .is_some());
    run(merge::operation_abort(r.clone(), app.state())).unwrap();
    assert_eq!(
        run(merge::operation_state(r.clone(), app.state())).unwrap(),
        None
    );
    // Only an id is taken, not a name such as HEAD.
    assert_eq!(
        code(run(refs::revert_commit(
            r.clone(),
            "HEAD".into(),
            app.state()
        ))),
        "err.history.badId"
    );
    let head = repo.git(&["rev-parse", "HEAD"]).trim().to_string();
    let reverted = run(refs::revert_commit(r.clone(), head, app.state())).unwrap();
    assert_eq!(reverted, Outcome::Done);
    run(refs::reset_to(
        r.clone(),
        first.clone(),
        ResetMode::Hard,
        app.state(),
    ))
    .unwrap();
    assert_eq!(repo.git(&["rev-parse", "HEAD"]).trim(), first);
    assert!(run(refs::switch_detached(r, first, app.state())).is_ok());
}

#[test]
fn a_merge_a_rebase_and_the_state_of_the_operation() {
    let app = app();
    let repo = TestRepo::with_branch();
    let r = root(&repo);
    assert_eq!(
        run(merge::operation_state(r.clone(), app.state())).unwrap(),
        None
    );
    assert_eq!(
        run(merge::merge_message(r.clone(), app.state())).unwrap(),
        None
    );
    let plan = run(merge::rebase_plan(r.clone(), "main".into(), app.state()));
    assert!(plan.is_ok());
    run(refs::branch_switch(
        r.clone(),
        "feature".into(),
        app.state(),
    ))
    .unwrap();
    let rebased = run(merge::rebase_onto(r.clone(), "main".into(), app.state())).unwrap();
    assert!(
        matches!(rebased, Outcome::Done | Outcome::UpToDate),
        "{rebased:?}"
    );
    run(refs::branch_switch(r.clone(), "main".into(), app.state())).unwrap();
    let merged = run(merge::merge_branch(
        r.clone(),
        "feature".into(),
        MergeMode::Auto,
        app.state(),
    ))
    .unwrap();
    assert!(
        matches!(merged, Outcome::Done | Outcome::UpToDate),
        "{merged:?}"
    );
    assert_eq!(
        code(run(merge::operation_abort(r, app.state()))),
        "err.op.none"
    );
}

#[test]
fn the_pages_of_the_analysis() {
    let app = app();
    let repo = TestRepo::linear(3);
    let r = root(&repo);
    let overview = run(analysis::analysis_overview(
        r.clone(),
        nurgit_git::OverviewQuery::default(),
        true,
        app.state(),
    ))
    .unwrap();
    assert_eq!(overview.commits, 3);
    assert!(run(analysis::analysis_hygiene(r.clone(), app.state())).is_ok());
    assert!(run(analysis::analysis_health(
        r.clone(),
        nurgit_git::HealthQuery::default(),
        true,
        app.state()
    ))
    .is_ok());
    assert!(run(analysis::analysis_process(
        r.clone(),
        nurgit_git::ProcessQuery::default(),
        true,
        app.state()
    ))
    .is_ok());
    assert!(run(analysis::analysis_size(
        r,
        nurgit_git::SizeQuery::default(),
        true,
        app.state()
    ))
    .is_ok());
}

#[test]
fn submodules_reach_the_right_functions() {
    let app = app();
    let repo = TestRepo::linear(1);
    assert!(run(submodules::submodules_list(root(&repo), app.state()))
        .unwrap()
        .is_empty());
    let none = || "libs/none".to_string();
    assert_eq!(
        code(run(submodules::submodule_update(
            root(&repo),
            Some(none()),
            app.state(),
            app.state()
        ))),
        "err.submodule.unknown"
    );
    assert_eq!(
        code(run(submodules::submodule_advance(
            root(&repo),
            none(),
            app.state(),
            app.state()
        ))),
        "err.submodule.unknown"
    );
    assert_eq!(
        code(run(submodules::submodule_sync(
            root(&repo),
            none(),
            app.state()
        ))),
        "err.submodule.unknown"
    );
    assert_eq!(
        code(run(submodules::submodule_remove(
            root(&repo),
            none(),
            app.state()
        ))),
        "err.submodule.unknown"
    );
    // The address first and the folder second: here only the folder is wrong.
    assert_eq!(
        code(run(submodules::submodule_add(
            root(&repo),
            "https://example.invalid/x.git".into(),
            "../out".into(),
            app.state(),
            app.state()
        ))),
        "err.submodule.path"
    );
}

#[test]
fn a_push_to_a_chosen_branch_keeps_its_arguments_in_order() {
    let app = app();
    let repo = TestRepo::linear(1);
    let push = |branch: &str, remote: &str, target: &str| {
        code(run(network::remote_push_to(
            root(&repo),
            branch.into(),
            remote.into(),
            target.into(),
            false,
            app.state(),
            app.state(),
        )))
    };
    assert_eq!(push("main", "nowhere", "main"), "err.remote.missing");
    repo.git(&["remote", "add", "origin", "/nonexistent/x"]);
    assert_eq!(push("missing", "origin", "main"), "err.branch.missing");
    assert_eq!(push("main", "origin", "-x"), "err.ref.invalidName");
    assert_eq!(
        run(network::remote_push_target(root(&repo), app.state())).unwrap(),
        None
    );
}
