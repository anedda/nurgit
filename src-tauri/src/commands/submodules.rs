//! Submodules: the list, downloading and updating them, adding and removing one.

use crate::commands::network::Network;
use crate::support::*;

#[tauri::command]
pub async fn submodules_list(
    repo: String,
    programs: State<'_, ProgramsState>,
) -> Result<Vec<nurgit_git::Submodule>, CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::list_submodules(program, &PathBuf::from(repo))
    })
    .await
}

/// Downloads the submodules (one, or all of them) and takes them to the commits recorded.
#[tauri::command]
pub async fn submodule_update(
    repo: String,
    path: Option<String>,
    programs: State<'_, ProgramsState>,
    state: State<'_, Network>,
) -> Result<(), CodedError> {
    let (net, _running) = state.begin(&repo);
    git(programs.git(), move |program| {
        nurgit_git::update_submodules(program, &PathBuf::from(repo), path.as_deref(), &net)
    })
    .await
}

/// Takes a submodule to the last commit of its branch on the server.
#[tauri::command]
pub async fn submodule_advance(
    repo: String,
    path: String,
    programs: State<'_, ProgramsState>,
    state: State<'_, Network>,
) -> Result<(), CodedError> {
    let (net, _running) = state.begin(&repo);
    git(programs.git(), move |program| {
        nurgit_git::advance_submodule(program, &PathBuf::from(repo), &path, &net)
    })
    .await
}

#[tauri::command]
pub async fn submodule_sync(
    repo: String,
    path: String,
    programs: State<'_, ProgramsState>,
) -> Result<(), CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::sync_submodule(program, &PathBuf::from(repo), &path)
    })
    .await
}

#[tauri::command]
pub async fn submodule_add(
    repo: String,
    url: String,
    path: String,
    programs: State<'_, ProgramsState>,
    state: State<'_, Network>,
) -> Result<(), CodedError> {
    let (net, _running) = state.begin(&repo);
    git(programs.git(), move |program| {
        nurgit_git::add_submodule(program, &PathBuf::from(repo), &url, &path, &net)
    })
    .await
}

#[tauri::command]
pub async fn submodule_remove(
    repo: String,
    path: String,
    programs: State<'_, ProgramsState>,
) -> Result<(), CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::remove_submodule(program, &PathBuf::from(repo), &path)
    })
    .await
}
