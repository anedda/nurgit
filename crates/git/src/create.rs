//! Getting a repository: cloning one from an address, or starting a new one in a folder.

use std::path::Path;

use crate::remote::Net;
use crate::repo::{open_repository, RepoInfo};
use crate::runner::{refused, run_git, run_git_with, GitError};

/// A folder that cannot be read or created (permissions, a name the system refuses).
fn io_error(path: &Path, e: &std::io::Error) -> GitError {
    refused("err.create.io", format!("{}: {e}", path.display()))
}

/// True when the folder does not exist or has nothing in it.
fn is_empty_folder(path: &Path) -> Result<bool, GitError> {
    if !path.exists() {
        return Ok(true);
    }
    if !path.is_dir() {
        return Ok(false);
    }
    let mut entries = std::fs::read_dir(path).map_err(|e| io_error(path, &e))?;
    Ok(entries.next().is_none())
}

/// Clones `url` into `dest` (a new folder, or an empty one) and opens it. The network goes through `net`, so a
/// password is asked in the window and the operation can be stopped. If it fails or is stopped git removes
/// what it created.
pub fn clone_repository(
    program: &str,
    url: &str,
    dest: &Path,
    net: &Net,
) -> Result<RepoInfo, GitError> {
    let url = url.trim();
    // An address that starts with "-" would be read by git as an option.
    if url.is_empty() || url.starts_with('-') || url.contains('\0') || url.contains('\n') {
        return Err(refused("err.clone.url", url));
    }
    if dest.as_os_str().is_empty() {
        return Err(refused("err.clone.dest", ""));
    }
    if !is_empty_folder(dest)? {
        return Err(refused(
            "err.clone.destNotEmpty",
            dest.display().to_string(),
        ));
    }
    let dest_text = dest.as_os_str();
    run_git_with(
        program,
        None,
        &[
            std::ffi::OsStr::new("-c"),
            // The "ext::" addresses run any command: never from an address typed or pasted in a window.
            std::ffi::OsStr::new("protocol.ext.allow=never"),
            std::ffi::OsStr::new("clone"),
            std::ffi::OsStr::new("--"),
            std::ffi::OsStr::new(url),
            dest_text,
        ],
        net.cancel.as_ref(),
        &net.env,
    )?;
    open_repository(program, dest)
}

/// Starts a repository in `path` (created if missing). A folder that already is the top of a repository is refused.
pub fn init_repository(program: &str, path: &Path) -> Result<RepoInfo, GitError> {
    if path.as_os_str().is_empty() {
        return Err(refused("err.init.path", ""));
    }
    if path.exists() && !path.is_dir() {
        return Err(refused("err.init.path", path.display().to_string()));
    }
    if path.join(".git").exists() {
        return Err(refused("err.init.already", path.display().to_string()));
    }
    std::fs::create_dir_all(path).map_err(|e| io_error(path, &e))?;
    run_git(program, Some(path), &["init", "--quiet"])?;
    open_repository(program, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Coded;
    use nurgit_testrepo::TestRepo;

    fn code(e: &GitError) -> String {
        e.coded().code.to_string()
    }

    #[test]
    fn clones_a_local_repository() {
        let source = TestRepo::linear(3);
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("copy");
        let info = clone_repository(
            "git",
            &source.path().display().to_string(),
            &dest,
            &Net::default(),
        )
        .unwrap();
        assert_eq!(info.name, "copy");
        assert!(dest.join(".git").exists());
        let log = run_git("git", Some(&dest), &["rev-list", "--count", "HEAD"]).unwrap();
        assert_eq!(String::from_utf8_lossy(&log.stdout).trim(), "3");
    }

    #[test]
    fn clones_into_an_empty_existing_folder_and_creates_missing_parents() {
        let source = TestRepo::linear(1);
        let dir = tempfile::tempdir().unwrap();
        let empty = dir.path().join("empty");
        std::fs::create_dir(&empty).unwrap();
        let url = source.path().display().to_string();
        clone_repository("git", &url, &empty, &Net::default()).unwrap();
        let deep = dir.path().join("a/b/c");
        clone_repository("git", &url, &deep, &Net::default()).unwrap();
        assert!(deep.join(".git").exists());
    }

    #[test]
    fn refuses_a_folder_with_files_in_it() {
        let source = TestRepo::linear(1);
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("x.txt"), "x").unwrap();
        let e = clone_repository(
            "git",
            &source.path().display().to_string(),
            dir.path(),
            &Net::default(),
        )
        .unwrap_err();
        assert_eq!(code(&e), "err.clone.destNotEmpty");
        assert!(dir.path().join("x.txt").exists());
    }

    #[test]
    fn refuses_addresses_that_are_options_or_empty() {
        let dir = tempfile::tempdir().unwrap();
        for url in ["", "   ", "--upload-pack=touch /tmp/x", "-c"] {
            let e =
                clone_repository("git", url, &dir.path().join("d"), &Net::default()).unwrap_err();
            assert_eq!(code(&e), "err.clone.url", "{url:?}");
        }
        assert!(!dir.path().join("d").exists());
    }

    #[test]
    fn ext_addresses_do_not_run_commands() {
        let dir = tempfile::tempdir().unwrap();
        let marker = dir.path().join("ran");
        let url = format!("ext::sh -c touch% {}", marker.display());
        let dest = dir.path().join("d");
        assert!(clone_repository("git", &url, &dest, &Net::default()).is_err());
        assert!(!marker.exists());
    }

    #[test]
    fn a_failed_clone_leaves_nothing_behind() {
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("d");
        let missing = dir.path().join("no-such-repo");
        let e = clone_repository(
            "git",
            &missing.display().to_string(),
            &dest,
            &Net::default(),
        )
        .unwrap_err();
        assert!(matches!(e, GitError::Failed { .. }), "{e:?}");
        assert!(!dest.exists());
    }

    #[test]
    fn init_creates_the_folder_and_the_repository() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("new/project");
        let info = init_repository("git", &path).unwrap();
        assert_eq!(info.name, "project");
        assert!(path.join(".git").exists());
    }

    #[test]
    fn init_keeps_the_files_already_in_the_folder() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.txt"), "a").unwrap();
        init_repository("git", dir.path()).unwrap();
        assert!(dir.path().join("a.txt").exists());
    }

    #[test]
    fn init_refuses_a_repository_and_a_file() {
        let repo = TestRepo::linear(1);
        let e = init_repository("git", repo.path()).unwrap_err();
        assert_eq!(code(&e), "err.init.already");
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("f");
        std::fs::write(&file, "x").unwrap();
        let e = init_repository("git", &file).unwrap_err();
        assert_eq!(code(&e), "err.init.path");
    }
}
