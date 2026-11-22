//! The files of a commit as Git has them (not as the disk has them now), and the text of one of them.
//!
//! This is what "browse the files at this commit" shows: `git ls-tree` for the list and `git cat-file` for a file. The
//! entries are the same as the ones of the working tree (`FileEntry`), without a date: a commit has none for each file.

use std::path::Path;

use crate::content::read_blob;
use crate::history::check_oid;
use crate::pathbytes::{encode, spec};
use crate::runner::{run_git, GitError};
use crate::tree::{content_of, FileContent, FileEntry, MAX_PREVIEW_BYTES};

/// Every file of the commit `oid`, by path, with its size. A folder that is a repository of its own (a submodule)
/// is one entry ending in `/`, like in the working tree.
pub fn commit_files(program: &str, repo: &Path, oid: &str) -> Result<Vec<FileEntry>, GitError> {
    check_oid(oid)?;
    // `-l`: the size of each blob; `-z`: names are not quoted. The line is `<mode> <type> <id> <size>\t<path>`.
    let out = run_git(
        program,
        Some(repo),
        &["ls-tree", "-r", "-l", "-z", "--full-tree", oid],
    )?;
    let mut entries: Vec<FileEntry> = out
        .stdout
        .split(|&b| b == 0)
        .filter(|line| !line.is_empty())
        .filter_map(|line| {
            let tab = line.iter().position(|&b| b == b'\t')?;
            let (meta, name) = (&line[..tab], &line[tab + 1..]);
            let meta = String::from_utf8_lossy(meta);
            let mut parts = meta.split_whitespace();
            let (_mode, kind, _id, size) =
                (parts.next()?, parts.next()?, parts.next()?, parts.next()?);
            let path = encode(name);
            Some(if kind == "commit" {
                FileEntry {
                    path: format!("{path}/"),
                    size: None,
                    modified: None,
                }
            } else {
                FileEntry {
                    path,
                    size: size.parse().ok(),
                    modified: None,
                }
            })
        })
        .collect();
    entries.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(entries)
}

/// The text of a file as it is in the commit `oid` (at most `MAX_PREVIEW_BYTES`).
pub fn commit_file(
    program: &str,
    repo: &Path,
    oid: &str,
    path: &str,
) -> Result<FileContent, GitError> {
    check_oid(oid)?;
    // A submodule is not a file, and an empty name is the commit itself.
    if path.is_empty() || path.ends_with('/') {
        return Ok(FileContent::NotAFile);
    }
    let name = spec(&format!("{oid}:"), path);
    // A folder has a size too: look at what it is before reading it as a file.
    let kind = match run_git(
        program,
        Some(repo),
        &[
            std::ffi::OsStr::new("cat-file"),
            std::ffi::OsStr::new("-t"),
            &name,
        ],
    ) {
        Ok(out) => String::from_utf8_lossy(&out.stdout).trim().to_string(),
        Err(GitError::Failed { .. }) => return Ok(FileContent::Missing),
        Err(e) => return Err(e),
    };
    if kind != "blob" {
        return Ok(FileContent::NotAFile);
    }
    Ok(match read_blob(program, repo, &name, MAX_PREVIEW_BYTES)? {
        (Some(bytes), _) => content_of(&bytes),
        (None, 0) => FileContent::Missing,
        (None, size) => FileContent::TooLarge { bytes: size },
    })
}

#[cfg(test)]
mod tests;
