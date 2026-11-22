//! Branches, tags, stashes and the actions on a commit (cherry-pick, revert, reset).

use crate::support::*;

#[tauri::command]
pub async fn refs_list(
    repo: String,
    programs: State<'_, ProgramsState>,
) -> Result<nurgit_git::RefList, CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::list_refs(program, &PathBuf::from(repo))
    })
    .await
}

#[tauri::command]
pub async fn branch_create(
    repo: String,
    name: String,
    start: Option<String>,
    switch: bool,
    programs: State<'_, ProgramsState>,
) -> Result<(), CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::create_branch(
            program,
            &PathBuf::from(repo),
            &name,
            start.as_deref(),
            switch,
        )
    })
    .await
}

#[tauri::command]
pub async fn branch_switch(
    repo: String,
    name: String,
    programs: State<'_, ProgramsState>,
) -> Result<(), CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::switch_branch(program, &PathBuf::from(repo), &name)
    })
    .await
}

#[tauri::command]
pub async fn branch_switch_remote(
    repo: String,
    name: String,
    programs: State<'_, ProgramsState>,
) -> Result<(), CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::switch_remote_branch(program, &PathBuf::from(repo), &name)
    })
    .await
}

#[tauri::command]
pub async fn switch_detached(
    repo: String,
    oid: String,
    programs: State<'_, ProgramsState>,
) -> Result<(), CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::switch_detached(program, &PathBuf::from(repo), &oid)
    })
    .await
}

#[tauri::command]
pub async fn branch_rename(
    repo: String,
    old: String,
    new: String,
    programs: State<'_, ProgramsState>,
) -> Result<(), CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::rename_branch(program, &PathBuf::from(repo), &old, &new)
    })
    .await
}

/// Makes a branch follow a remote branch (`origin/main`), or stop following one when `upstream` is `None`.
#[tauri::command]
pub async fn branch_set_upstream(
    repo: String,
    name: String,
    upstream: Option<String>,
    programs: State<'_, ProgramsState>,
) -> Result<(), CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::set_upstream(program, &PathBuf::from(repo), &name, upstream.as_deref())
    })
    .await
}

#[tauri::command]
pub async fn branch_delete(
    repo: String,
    name: String,
    force: bool,
    programs: State<'_, ProgramsState>,
) -> Result<(), CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::delete_branch(program, &PathBuf::from(repo), &name, force)
    })
    .await
}

#[tauri::command]
pub async fn tag_create(
    repo: String,
    name: String,
    target: Option<String>,
    message: Option<String>,
    programs: State<'_, ProgramsState>,
) -> Result<(), CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::create_tag(
            program,
            &PathBuf::from(repo),
            &name,
            target.as_deref(),
            message.as_deref(),
        )
    })
    .await
}

#[tauri::command]
pub async fn tag_delete(
    repo: String,
    name: String,
    programs: State<'_, ProgramsState>,
) -> Result<(), CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::delete_tag(program, &PathBuf::from(repo), &name)
    })
    .await
}

#[tauri::command]
pub async fn stash_push(
    repo: String,
    message: Option<String>,
    untracked: bool,
    programs: State<'_, ProgramsState>,
) -> Result<(), CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::stash_push(program, &PathBuf::from(repo), message.as_deref(), untracked)
    })
    .await
}

#[tauri::command]
pub async fn stash_apply(
    repo: String,
    index: u32,
    programs: State<'_, ProgramsState>,
) -> Result<(), CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::stash_apply(program, &PathBuf::from(repo), index)
    })
    .await
}

#[tauri::command]
pub async fn stash_pop(
    repo: String,
    index: u32,
    programs: State<'_, ProgramsState>,
) -> Result<(), CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::stash_pop(program, &PathBuf::from(repo), index)
    })
    .await
}

#[tauri::command]
pub async fn stash_drop(
    repo: String,
    index: u32,
    programs: State<'_, ProgramsState>,
) -> Result<(), CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::stash_drop(program, &PathBuf::from(repo), index)
    })
    .await
}

/// Several commits, oldest first, one after the other on top of HEAD.
#[tauri::command]
pub async fn cherry_pick_many(
    repo: String,
    oids: Vec<String>,
    programs: State<'_, ProgramsState>,
) -> Result<nurgit_git::Outcome, CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::cherry_pick_many(program, &PathBuf::from(repo), &oids)
    })
    .await
}

#[tauri::command]
pub async fn cherry_pick(
    repo: String,
    oid: String,
    programs: State<'_, ProgramsState>,
) -> Result<nurgit_git::Outcome, CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::cherry_pick(program, &PathBuf::from(repo), &oid)
    })
    .await
}

#[tauri::command]
pub async fn revert_commit(
    repo: String,
    oid: String,
    programs: State<'_, ProgramsState>,
) -> Result<nurgit_git::Outcome, CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::revert(program, &PathBuf::from(repo), &oid)
    })
    .await
}

#[tauri::command]
pub async fn reset_to(
    repo: String,
    oid: String,
    mode: nurgit_git::ResetMode,
    programs: State<'_, ProgramsState>,
) -> Result<(), CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::reset(program, &PathBuf::from(repo), &oid, mode)
    })
    .await
}
