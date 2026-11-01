//! Reading the contents of a file as Git has it: in a commit, in the index, in a conflict stage.

use std::ffi::OsStr;
use std::path::Path;

use crate::runner::{run_git, GitError};

/// Bytes of the blob `spec` points to (`HEAD:path`, `:path` for the index, `:2:path` for "ours" in a conflict).
/// `None` if there is no such file in that place: a new file has nothing in `HEAD`, a deleted one nothing in the index,
/// and in a repository without commits `HEAD` itself does not exist yet.
///
/// A file larger than `max_bytes` is not read: the second value is its size, and the bytes are `None`.
pub fn read_blob(
    program: &str,
    repo: &Path,
    spec: impl AsRef<OsStr>,
    max_bytes: u64,
) -> Result<(Option<Vec<u8>>, u64), GitError> {
    // The size first: reading a huge file just to refuse it would be the slow way.
    let spec = spec.as_ref();
    let size = match run_git(
        program,
        Some(repo),
        &[OsStr::new("cat-file"), OsStr::new("-s"), spec],
    ) {
        Ok(out) => String::from_utf8_lossy(&out.stdout)
            .trim()
            .parse::<u64>()
            .map_err(|_| GitError::UnexpectedOutput {
                what: "git cat-file -s".into(),
                detail: String::from_utf8_lossy(&out.stdout).into_owned(),
            })?,
        Err(GitError::Failed { stderr, .. }) if is_missing(&stderr) => return Ok((None, 0)),
        Err(e) => return Err(e),
    };
    if size > max_bytes {
        return Ok((None, size));
    }
    let out = run_git(
        program,
        Some(repo),
        &[OsStr::new("cat-file"), OsStr::new("blob"), spec],
    )?;
    Ok((Some(out.stdout), size))
}

/// The messages of git for "that name points to nothing" (the wording is fixed by `LC_ALL=C`).
fn is_missing(stderr: &str) -> bool {
    stderr.contains("Not a valid object name")
        // `HEAD` (or `HEAD~5`) that does not exist: a repository without commits, or a history that is too short.
        || stderr.contains("invalid object name")
        || stderr.contains("does not exist")
        || stderr.contains("exists on disk, but not in")
}

#[cfg(test)]
mod tests {
    use super::*;
    use nurgit_testrepo::TestRepo;

    #[test]
    fn reads_head_and_index() {
        let repo = TestRepo::linear(2);
        let (head, size) = read_blob("git", repo.path(), "HEAD:file.txt", 1 << 20).unwrap();
        assert_eq!(head.unwrap(), b"line 1\nline 2\n");
        assert_eq!(size, 14);
        repo.write("file.txt", "changed\n");
        repo.git(&["add", "file.txt"]);
        let (index, _) = read_blob("git", repo.path(), ":file.txt", 1 << 20).unwrap();
        assert_eq!(index.unwrap(), b"changed\n");
    }

    #[test]
    fn missing_things_are_none_not_errors() {
        let repo = TestRepo::linear(1);
        for spec in ["HEAD:nope.txt", ":nope.txt", "HEAD~5:file.txt"] {
            let (bytes, _) = read_blob("git", repo.path(), spec, 1 << 20).unwrap();
            assert_eq!(bytes, None, "{spec}");
        }
    }

    #[test]
    fn head_of_a_repository_without_commits_is_none() {
        let repo = TestRepo::empty();
        repo.write("a.txt", "a\n");
        repo.git(&["add", "a.txt"]);
        assert_eq!(
            read_blob("git", repo.path(), "HEAD:a.txt", 1 << 20)
                .unwrap()
                .0,
            None
        );
        assert_eq!(
            read_blob("git", repo.path(), ":a.txt", 1 << 20)
                .unwrap()
                .0
                .unwrap(),
            b"a\n"
        );
    }

    #[test]
    fn a_file_over_the_limit_is_not_read() {
        let repo = TestRepo::empty();
        repo.write("big.txt", &"x".repeat(5000));
        repo.commit_all("big");
        let (bytes, size) = read_blob("git", repo.path(), "HEAD:big.txt", 1000).unwrap();
        assert_eq!((bytes, size), (None, 5000));
    }

    #[test]
    fn a_name_with_spaces_and_unicode_is_one_argument() {
        let repo = TestRepo::empty();
        repo.write("dir with space/ünï.txt", "u\n");
        repo.commit_all("names");
        let spec = "HEAD:dir with space/ünï.txt";
        assert_eq!(
            read_blob("git", repo.path(), spec, 1 << 20)
                .unwrap()
                .0
                .unwrap(),
            b"u\n"
        );
    }
}
