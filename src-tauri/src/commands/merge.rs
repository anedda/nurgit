//! Merge, rebase, the operation waiting on conflicts, and the resolution of the conflicts.

use crate::support::*;

#[tauri::command]
pub async fn operation_state(
    repo: String,
    programs: State<'_, ProgramsState>,
) -> Result<Option<nurgit_git::Operation>, CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::operation(program, &PathBuf::from(repo))
    })
    .await
}

#[tauri::command]
pub async fn merge_branch(
    repo: String,
    target: String,
    mode: nurgit_git::MergeMode,
    programs: State<'_, ProgramsState>,
) -> Result<nurgit_git::Outcome, CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::merge(program, &PathBuf::from(repo), &target, mode)
    })
    .await
}

#[tauri::command]
pub async fn rebase_onto(
    repo: String,
    onto: String,
    programs: State<'_, ProgramsState>,
) -> Result<nurgit_git::Outcome, CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::rebase(program, &PathBuf::from(repo), &onto)
    })
    .await
}

#[tauri::command]
pub async fn rebase_plan(
    repo: String,
    onto: String,
    programs: State<'_, ProgramsState>,
) -> Result<Vec<nurgit_git::PlanCommit>, CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::rebase_plan(program, &PathBuf::from(repo), &onto)
    })
    .await
}

#[tauri::command]
pub async fn rebase_interactive(
    repo: String,
    onto: String,
    steps: Vec<nurgit_git::Step>,
    programs: State<'_, ProgramsState>,
) -> Result<nurgit_git::Outcome, CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::rebase_interactive(program, &PathBuf::from(repo), &onto, &steps)
    })
    .await
}

#[tauri::command]
pub async fn operation_continue(
    repo: String,
    message: Option<String>,
    programs: State<'_, ProgramsState>,
) -> Result<nurgit_git::Outcome, CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::continue_operation(program, &PathBuf::from(repo), message.as_deref())
    })
    .await
}

#[tauri::command]
pub async fn operation_abort(
    repo: String,
    programs: State<'_, ProgramsState>,
) -> Result<(), CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::abort_operation(program, &PathBuf::from(repo))
    })
    .await
}

#[tauri::command]
pub async fn operation_skip(
    repo: String,
    programs: State<'_, ProgramsState>,
) -> Result<nurgit_git::Outcome, CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::skip_step(program, &PathBuf::from(repo))
    })
    .await
}

#[tauri::command]
pub async fn merge_message(
    repo: String,
    programs: State<'_, ProgramsState>,
) -> Result<Option<String>, CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::merge_message(program, &PathBuf::from(repo))
    })
    .await
}

#[tauri::command]
pub async fn conflict_read(
    repo: String,
    path: String,
    programs: State<'_, ProgramsState>,
) -> Result<nurgit_git::ConflictFile, CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::read_conflict(program, &PathBuf::from(repo), &path)
    })
    .await
}

#[tauri::command]
pub async fn conflict_resolve(
    repo: String,
    path: String,
    choices: Vec<nurgit_git::Choice>,
    programs: State<'_, ProgramsState>,
) -> Result<(), CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::resolve_conflict(program, &PathBuf::from(repo), &path, &choices)
    })
    .await
}

#[tauri::command]
pub async fn conflict_resolve_whole(
    repo: String,
    path: String,
    resolution: nurgit_git::Resolution,
    programs: State<'_, ProgramsState>,
) -> Result<(), CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::resolve_whole(program, &PathBuf::from(repo), &path, resolution)
    })
    .await
}
