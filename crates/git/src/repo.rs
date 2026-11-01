//! Opening a folder as a repository.

use std::path::Path;

use serde::Serialize;

use crate::runner::{run_git, GitError};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoInfo {
    /// The top folder of the working tree (the folder chosen can be any folder inside it).
    pub root: String,
    /// Name to show in the tab: the last part of `root`.
    pub name: String,
}

/// Finds the repository that contains `path`. A folder that is not inside a repository
/// (or that does not exist) is `GitError::NotARepository`, which the UI explains in plain words.
pub fn open_repository(program: &str, path: &Path) -> Result<RepoInfo, GitError> {
    let not_a_repo = || GitError::NotARepository {
        path: path.display().to_string(),
    };
    if !path.is_dir() {
        return Err(not_a_repo());
    }
    let out = match run_git(program, Some(path), &["rev-parse", "--show-toplevel"]) {
        Ok(out) => out,
        Err(GitError::Failed { stderr, .. }) if stderr.contains("not a git repository") => {
            return Err(not_a_repo())
        }
        Err(e) => return Err(e),
    };
    let root = String::from_utf8_lossy(&out.stdout)
        .trim_end_matches(['\n', '\r'])
        .to_string();
    let name = root
        .rsplit(['/', '\\'])
        .find(|part| !part.is_empty())
        .unwrap_or(&root)
        .to_string();
    Ok(RepoInfo { root, name })
}

#[cfg(test)]
mod tests {
    use super::*;
    use nurgit_testrepo::TestRepo;

    #[test]
    fn opens_the_root_of_a_repository() {
        let repo = TestRepo::linear(1);
        let info = open_repository("git", repo.path()).unwrap();
        assert_eq!(info.name, "repo");
        // Same folder, whatever the spelling of the path (symlinks, 8.3 names, separators).
        let given = std::fs::canonicalize(repo.path()).unwrap();
        let found = std::fs::canonicalize(&info.root).unwrap();
        assert_eq!(found, given);
    }

    #[test]
    fn a_folder_inside_the_repository_opens_the_whole_repository() {
        let repo = TestRepo::linear(1);
        repo.write("src/deep/file.txt", "x\n");
        let info = open_repository("git", &repo.path().join("src/deep")).unwrap();
        assert_eq!(info.name, "repo");
    }

    #[test]
    fn a_plain_folder_is_not_a_repository() {
        let dir = tempfile::tempdir().unwrap();
        let e = open_repository("git", dir.path()).unwrap_err();
        assert!(matches!(e, GitError::NotARepository { .. }), "{e:?}");
        use crate::Coded;
        assert_eq!(e.coded().code, "err.git.notARepository");
    }

    #[test]
    fn a_missing_folder_is_not_a_repository() {
        let dir = tempfile::tempdir().unwrap();
        let e = open_repository("git", &dir.path().join("nope")).unwrap_err();
        assert!(matches!(e, GitError::NotARepository { .. }));
    }
}
