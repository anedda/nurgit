//! The repository as a whole: opening, status, staging, committing, the identity of the commits.

use crate::commands::network::Network;
use crate::support::*;
use nurgit_git::{
    Area, CommitResult, FileDiff, GitVersion, LineAction, RepoInfo, Status, Whitespace,
};

#[tauri::command]
pub async fn git_version(programs: State<'_, ProgramsState>) -> Result<GitVersion, CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::git_version(program)
    })
    .await
}

/// What the external tool compares: a commit if there is one, else the staged or the unstaged changes.
fn diff_target(oid: Option<String>, area: Option<&str>) -> nurgit_git::DiffTarget {
    match (oid, area) {
        (Some(oid), _) => nurgit_git::DiffTarget::Commit(oid),
        (None, Some("staged")) => nurgit_git::DiffTarget::Staged,
        (None, _) => nurgit_git::DiffTarget::Unstaged,
    }
}

/// Opens the diff of a file in the external tool: of the commit `oid` if given, else of the area (`staged` or not).
#[tauri::command]
pub async fn open_difftool(
    repo: String,
    path: String,
    area: Option<String>,
    oid: Option<String>,
    tool: Option<String>,
    programs: State<'_, ProgramsState>,
) -> Result<(), CodedError> {
    let target = diff_target(oid, area.as_deref());
    let tool = tool.filter(|t| !t.trim().is_empty());
    git(programs.git(), move |program| {
        nurgit_git::open_difftool(
            program,
            &PathBuf::from(repo),
            &path,
            &target,
            tool.as_deref().map(str::trim),
        )
    })
    .await
}

/// The name and email in the global configuration of git.
#[tauri::command]
pub async fn git_identity(
    programs: State<'_, ProgramsState>,
) -> Result<nurgit_git::Identity, CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::read_identity(program)
    })
    .await
}

#[tauri::command]
pub async fn repo_identity(
    repo: String,
    programs: State<'_, ProgramsState>,
) -> Result<nurgit_git::RepoIdentity, CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::read_repo_identity(program, &PathBuf::from(repo))
    })
    .await
}

#[tauri::command]
pub async fn set_repo_identity(
    repo: String,
    identity: nurgit_git::Identity,
    programs: State<'_, ProgramsState>,
) -> Result<(), CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::write_repo_identity(program, &PathBuf::from(repo), &identity)
    })
    .await
}

#[tauri::command]
pub async fn set_git_identity(
    identity: nurgit_git::Identity,
    programs: State<'_, ProgramsState>,
) -> Result<(), CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::write_identity(program, &identity)
    })
    .await
}

#[tauri::command]
pub async fn open_repository(
    path: String,
    programs: State<'_, ProgramsState>,
) -> Result<RepoInfo, CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::open_repository(program, &PathBuf::from(path))
    })
    .await
}

#[tauri::command]
pub async fn clone_repository(
    url: String,
    dest: String,
    programs: State<'_, ProgramsState>,
    state: State<'_, Network>,
) -> Result<RepoInfo, CodedError> {
    let (net, _running) = state.begin(&dest);
    git(programs.git(), move |program| {
        nurgit_git::clone_repository(program, &url, &PathBuf::from(dest), &net)
    })
    .await
}

#[tauri::command]
pub async fn init_repository(
    path: String,
    programs: State<'_, ProgramsState>,
) -> Result<RepoInfo, CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::init_repository(program, &PathBuf::from(path))
    })
    .await
}

#[tauri::command]
pub async fn git_status(
    repo: String,
    programs: State<'_, ProgramsState>,
) -> Result<Status, CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::status(program, &PathBuf::from(repo), None)
    })
    .await
}

#[tauri::command]
pub async fn file_diff(
    repo: String,
    path: String,
    area: Area,
    whitespace: Option<Whitespace>,
    programs: State<'_, ProgramsState>,
) -> Result<FileDiff, CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::file_diff_for_path_with(
            program,
            &PathBuf::from(repo),
            &path,
            area,
            whitespace.unwrap_or_default(),
        )
    })
    .await
}

/// Staging, unstaging, discarding and committing. All of them answer nothing (or the commit): the UI asks for
/// the status again, which is the single source of truth.
#[tauri::command]
pub async fn stage_files(
    repo: String,
    paths: Vec<String>,
    programs: State<'_, ProgramsState>,
) -> Result<(), CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::stage(program, &PathBuf::from(repo), &paths)
    })
    .await
}

#[tauri::command]
pub async fn unstage_files(
    repo: String,
    paths: Vec<String>,
    programs: State<'_, ProgramsState>,
) -> Result<(), CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::unstage(program, &PathBuf::from(repo), &paths)
    })
    .await
}

#[tauri::command]
pub async fn stage_all(repo: String, programs: State<'_, ProgramsState>) -> Result<(), CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::stage_all(program, &PathBuf::from(repo))
    })
    .await
}

#[tauri::command]
pub async fn unstage_all(
    repo: String,
    programs: State<'_, ProgramsState>,
) -> Result<(), CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::unstage_all(program, &PathBuf::from(repo))
    })
    .await
}

/// Throws away working-tree changes (and deletes untracked files). The UI asks for confirmation first.
#[tauri::command]
pub async fn discard_files(
    repo: String,
    paths: Vec<String>,
    programs: State<'_, ProgramsState>,
) -> Result<(), CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::discard(program, &PathBuf::from(repo), &paths)
    })
    .await
}

/// Stage, unstage or discard the given rows of the diff of `path`; `token` is the one the diff came with.
#[tauri::command]
pub async fn apply_rows(
    repo: String,
    path: String,
    action: LineAction,
    rows: Vec<usize>,
    token: String,
    programs: State<'_, ProgramsState>,
) -> Result<(), CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::apply_rows(program, &PathBuf::from(repo), &path, action, &rows, &token)
    })
    .await
}

#[tauri::command]
pub async fn commit(
    repo: String,
    message: String,
    amend: bool,
    programs: State<'_, ProgramsState>,
) -> Result<CommitResult, CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::commit(program, &PathBuf::from(repo), &message, amend)
    })
    .await
}

#[tauri::command]
pub async fn last_commit_message(
    repo: String,
    programs: State<'_, ProgramsState>,
) -> Result<Option<String>, CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::last_commit_message(program, &PathBuf::from(repo))
    })
    .await
}

/// The last messages of the current branch, to suggest them for the next commit.
#[tauri::command]
pub async fn recent_commit_messages(
    repo: String,
    programs: State<'_, ProgramsState>,
) -> Result<Vec<String>, CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::recent_commit_messages(program, &PathBuf::from(repo), 5)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use nurgit_git::DiffTarget;

    #[test]
    fn a_commit_wins_over_the_area() {
        assert!(
            matches!(diff_target(Some("abc".into()), Some("staged")), DiffTarget::Commit(o) if o == "abc")
        );
        assert!(matches!(
            diff_target(None, Some("staged")),
            DiffTarget::Staged
        ));
    }

    #[test]
    fn anything_else_is_the_unstaged_changes() {
        assert!(matches!(
            diff_target(None, Some("unstaged")),
            DiffTarget::Unstaged
        ));
        assert!(matches!(
            diff_target(None, Some("whatever")),
            DiffTarget::Unstaged
        ));
        assert!(matches!(diff_target(None, None), DiffTarget::Unstaged));
    }
}
