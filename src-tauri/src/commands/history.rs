//! The history of the open repository, served by windows, and what is read from it: details, blame, reflog, comparisons.

use crate::support::*;
use nurgit_git::{CommitDetail, CommitRow, FileDiff, HistoryIndex, Scope, Whitespace};
use std::sync::{Arc, Mutex};

/// The history of the open repository, read once and served by windows (see `nurgit_git::history`).
#[derive(Default)]
pub struct History(Mutex<Option<Arc<HistoryIndex>>>);

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryInfo {
    total: usize,
    max_width: u16,
}

/// Reads the history again (after any change of the references) and keeps it for `history_rows`.
#[tauri::command]
pub async fn history_load(
    state: State<'_, History>,
    repo: String,
    scope: Scope,
    programs: State<'_, ProgramsState>,
) -> Result<HistoryInfo, CodedError> {
    let index = git(programs.git(), move |program| {
        nurgit_git::load_history(program, &PathBuf::from(repo), scope)
    })
    .await?;
    let info = HistoryInfo {
        total: index.len(),
        max_width: index.max_width(),
    };
    *state
        .0
        .lock()
        .map_err(|_| CodedError::new("err.internal"))? = Some(Arc::new(index));
    Ok(info)
}

pub fn loaded(state: &State<'_, History>) -> Result<Arc<HistoryIndex>, CodedError> {
    state
        .0
        .lock()
        .map_err(|_| CodedError::new("err.internal"))?
        .clone()
        .ok_or_else(|| CodedError::new("err.history.notLoaded"))
}

#[tauri::command]
pub fn history_rows(
    state: State<'_, History>,
    start: usize,
    count: usize,
) -> Result<Vec<CommitRow>, CodedError> {
    // A window is a few hundred rows at most, whatever the UI asks.
    Ok(loaded(&state)?.window(start, count.min(500)).to_vec())
}

/// The next commit that matches a search (see `HistoryFilter`). A search in the content asks git, which takes
/// a while on a big repository; the other searches only look at the rows already loaded.
#[tauri::command]
pub async fn history_search(
    state: State<'_, History>,
    repo: String,
    scope: Scope,
    filter: nurgit_git::HistoryFilter,
    from: Option<usize>,
    forward: bool,
    programs: State<'_, ProgramsState>,
) -> Result<Option<usize>, CodedError> {
    let index = loaded(&state)?;
    let only = if filter.field == nurgit_git::SearchField::Content {
        let text = filter.query.trim().to_string();
        Some(
            git(programs.git(), move |program| {
                nurgit_git::content_oids(program, &PathBuf::from(repo), scope, &text)
            })
            .await?,
        )
    } else {
        None
    };
    Ok(index.find_matching(&filter, only.as_ref(), from, forward))
}

#[tauri::command]
pub fn history_position(
    state: State<'_, History>,
    oid: String,
) -> Result<Option<usize>, CodedError> {
    Ok(loaded(&state)?.position(&oid))
}

#[tauri::command]
pub async fn commit_detail(
    repo: String,
    oid: String,
    programs: State<'_, ProgramsState>,
) -> Result<CommitDetail, CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::commit_detail(program, &PathBuf::from(repo), &oid)
    })
    .await
}

/// The files of a commit, as Git has them (for browsing the commit).
#[tauri::command]
pub async fn commit_files(
    repo: String,
    oid: String,
    programs: State<'_, ProgramsState>,
) -> Result<Vec<nurgit_git::FileEntry>, CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::commit_files(program, &PathBuf::from(repo), &oid)
    })
    .await
}

/// The text of one file of a commit.
#[tauri::command]
pub async fn commit_file(
    repo: String,
    oid: String,
    path: String,
    programs: State<'_, ProgramsState>,
) -> Result<nurgit_git::FileContent, CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::commit_file(program, &PathBuf::from(repo), &oid, &path)
    })
    .await
}

/// The branches and tags that have a commit in their history.
#[tauri::command]
pub async fn commit_containing(
    repo: String,
    oid: String,
    programs: State<'_, ProgramsState>,
) -> Result<nurgit_git::Containing, CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::refs_containing(program, &PathBuf::from(repo), &oid)
    })
    .await
}

#[tauri::command]
pub async fn compare_commits(
    repo: String,
    a: String,
    b: String,
    programs: State<'_, ProgramsState>,
) -> Result<nurgit_git::Comparison, CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::compare_commits(program, &PathBuf::from(repo), &a, &b)
    })
    .await
}

#[tauri::command]
pub async fn compare_file_diff(
    repo: String,
    from: String,
    to: String,
    path: String,
    orig_path: Option<String>,
    whitespace: Option<Whitespace>,
    programs: State<'_, ProgramsState>,
) -> Result<FileDiff, CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::compare_file_diff_with(
            program,
            &PathBuf::from(repo),
            &from,
            &to,
            &path,
            orig_path.as_deref(),
            whitespace.unwrap_or_default(),
        )
    })
    .await
}

/// Who last changed each line of a file, as it was at a commit.
#[tauri::command]
pub async fn blame(
    repo: String,
    oid: String,
    path: String,
    programs: State<'_, ProgramsState>,
) -> Result<nurgit_git::Blame, CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::blame(program, &PathBuf::from(repo), &oid, &path)
    })
    .await
}

/// Where `HEAD` has been.
#[tauri::command]
pub async fn reflog(
    repo: String,
    programs: State<'_, ProgramsState>,
) -> Result<nurgit_git::Reflog, CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::reflog(program, &PathBuf::from(repo))
    })
    .await
}

/// The commits that changed one file, renames followed.
#[tauri::command]
pub async fn file_history(
    repo: String,
    path: String,
    programs: State<'_, ProgramsState>,
) -> Result<nurgit_git::FileHistory, CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::file_history(program, &PathBuf::from(repo), &path)
    })
    .await
}

/// A file of the working tree goes back to its version at a commit.
#[tauri::command]
pub async fn restore_file(
    repo: String,
    oid: String,
    path: String,
    programs: State<'_, ProgramsState>,
) -> Result<(), CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::restore_file(program, &PathBuf::from(repo), &oid, &path)
    })
    .await
}

#[tauri::command]
pub async fn commit_file_diff(
    repo: String,
    oid: String,
    path: String,
    orig_path: Option<String>,
    whitespace: Option<Whitespace>,
    programs: State<'_, ProgramsState>,
) -> Result<FileDiff, CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::commit_file_diff_with(
            program,
            &PathBuf::from(repo),
            &oid,
            &path,
            orig_path.as_deref(),
            whitespace.unwrap_or_default(),
        )
    })
    .await
}
