//! The pages of the analysis of the repository.

use crate::support::*;

/// The numbers of the Overview page of the analysis (see `nurgit_git::analysis`). `fresh` skips what was kept.
#[tauri::command]
pub async fn analysis_overview(
    repo: String,
    query: nurgit_git::OverviewQuery,
    fresh: bool,
    programs: State<'_, ProgramsState>,
) -> Result<nurgit_git::Overview, CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::overview(program, &PathBuf::from(repo), &query, fresh)
    })
    .await
}

/// The Hygiene page of the analysis: files and names that are a nuisance, branches to clean up.
#[tauri::command]
pub async fn analysis_hygiene(
    repo: String,
    programs: State<'_, ProgramsState>,
) -> Result<nurgit_git::HygieneReport, CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::hygiene_report(program, &PathBuf::from(repo))
    })
    .await
}

/// The numbers of the Code health page of the analysis: hotspots, files that change together, folders, odd commits.
#[tauri::command]
pub async fn analysis_health(
    repo: String,
    query: nurgit_git::HealthQuery,
    fresh: bool,
    programs: State<'_, ProgramsState>,
) -> Result<nurgit_git::HealthReport, CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::health_report(program, &PathBuf::from(repo), &query, fresh)
    })
    .await
}

/// The numbers of the Process page of the analysis: messages, size of commits, corrections, releases, branches.
#[tauri::command]
pub async fn analysis_process(
    repo: String,
    query: nurgit_git::ProcessQuery,
    fresh: bool,
    programs: State<'_, ProgramsState>,
) -> Result<nurgit_git::ProcessReport, CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::process_report(program, &PathBuf::from(repo), &query, fresh)
    })
    .await
}

/// The numbers of the Size page of the analysis. It reads every object of the repository: it can take a while.
#[tauri::command]
pub async fn analysis_size(
    repo: String,
    query: nurgit_git::SizeQuery,
    fresh: bool,
    programs: State<'_, ProgramsState>,
) -> Result<nurgit_git::SizeReport, CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::size_report(program, &PathBuf::from(repo), &query, fresh)
    })
    .await
}
