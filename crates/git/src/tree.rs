//! The files of the working tree: the ones git knows (tracked) and the new ones it does not ignore, and the text of one of them.

use std::ffi::OsString;
use std::fs;
use std::path::{Component, Path, PathBuf};

use nurgit_diff::{decode, Encoding, Eol};
use serde::Serialize;

use crate::pathbytes::{encode, to_os};
use crate::runner::{run_git, GitError};

/// A file larger than this is not read for the preview.
pub const MAX_PREVIEW_BYTES: u64 = 1024 * 1024;

/// A file of the list: where it is, how big it is and when it was last changed on the disk. Both are `None` for a
/// folder that is a repository of its own, or a file that is gone from the disk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileEntry {
    pub path: String,
    pub size: Option<u64>,
    /// Seconds since 1970.
    pub modified: Option<i64>,
}

/// Size and date of what is at `path` (a link is not followed: it is the link that is listed).
fn stat(repo: &Path, path: &str) -> (Option<u64>, Option<i64>) {
    let Ok(meta) = fs::symlink_metadata(repo.join(to_os(path))) else {
        return (None, None);
    };
    let modified = meta
        .modified()
        .ok()
        .map(|t| match t.duration_since(std::time::UNIX_EPOCH) {
            Ok(d) => i64::try_from(d.as_secs()).unwrap_or(i64::MAX),
            Err(e) => -i64::try_from(e.duration().as_secs()).unwrap_or(i64::MAX),
        });
    (meta.is_file().then_some(meta.len()), modified)
}

/// Every file of the working tree that is tracked or new and not ignored, by path (names that are not UTF-8 are
/// encoded by `pathbytes`). A tracked file that was deleted from the disk is still listed: git still has it.
/// A folder that is a repository of its own is one entry ending in `/`.
pub fn list_files(program: &str, repo: &Path) -> Result<Vec<FileEntry>, GitError> {
    let out = run_git(
        program,
        Some(repo),
        &[
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
            "--deduplicate",
        ],
    )?;
    // git lists the tracked files and then the new ones: one list, in the order of the names.
    let mut names: Vec<String> = out
        .stdout
        .split(|&b| b == 0)
        .filter(|name| !name.is_empty())
        .map(encode)
        .collect();
    names.sort();
    Ok(names
        .into_iter()
        .map(|path| {
            let (size, modified) = if path.ends_with('/') {
                (None, None)
            } else {
                stat(repo, &path)
            };
            FileEntry {
                path,
                size,
                modified,
            }
        })
        .collect())
}

/// What the preview of a file can show.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum FileContent {
    #[serde(rename_all = "camelCase")]
    Text {
        text: String,
        bytes: u64,
        encoding: Encoding,
        eol: Eol,
    },
    /// Not text (NUL bytes, invalid UTF-16).
    #[serde(rename_all = "camelCase")]
    Binary { bytes: u64 },
    #[serde(rename_all = "camelCase")]
    TooLarge { bytes: u64 },
    /// Nothing at that path: a tracked file deleted from the disk, or a file that went away since the list was made.
    Missing,
    /// A folder, or a link that leads out of the repository: it is not read.
    NotAFile,
}

fn bad_path(path: &str) -> GitError {
    GitError::Refused {
        code: "err.tree.badPath",
        detail: path.chars().take(200).collect(),
    }
}

/// The path of a file of the repository, for reading it. Only a relative path that stays inside is accepted.
pub(crate) fn inside(repo: &Path, rel: &str) -> Result<PathBuf, GitError> {
    let os: OsString = to_os(rel);
    let relative = Path::new(&os);
    if rel.is_empty()
        || relative
            .components()
            .any(|c| !matches!(c, Component::Normal(_)))
    {
        return Err(bad_path(rel));
    }
    Ok(repo.join(relative))
}

/// What to show in a file manager for a path of the repository (a trailing `/` is ignored): the file itself, so
/// that it can be selected, or the folder. A path that is gone from the disk gives the nearest folder that is not.
/// The flag says whether the result is a folder.
pub fn reveal_target(repo: &Path, rel: &str) -> Result<(PathBuf, bool), GitError> {
    let mut path = inside(repo, rel.trim_end_matches('/'))?;
    loop {
        match fs::symlink_metadata(&path) {
            Ok(meta) if !meta.is_dir() && path.starts_with(repo) && path != repo => {
                return Ok((path, false));
            }
            Ok(_) => return Ok((path, true)),
            Err(_) if path.as_path() != repo => {
                if !path.pop() {
                    return Ok((repo.to_path_buf(), true));
                }
            }
            Err(_) => return Ok((path, true)),
        }
    }
}

fn read_limited(repo: &Path, rel: &str, max_bytes: u64) -> Result<FileContent, GitError> {
    let path = inside(repo, rel)?;
    let Ok(meta) = fs::symlink_metadata(&path) else {
        return Ok(FileContent::Missing);
    };
    // A link is followed only if it ends up inside the repository: the preview must not read what is outside it.
    if meta.file_type().is_symlink() {
        let (Ok(target), Ok(root)) = (fs::canonicalize(&path), fs::canonicalize(repo)) else {
            return Ok(FileContent::Missing);
        };
        if !target.starts_with(&root) {
            return Ok(FileContent::NotAFile);
        }
    }
    let Ok(meta) = fs::metadata(&path) else {
        return Ok(FileContent::Missing);
    };
    if !meta.is_file() {
        return Ok(FileContent::NotAFile);
    }
    if meta.len() > max_bytes {
        return Ok(FileContent::TooLarge { bytes: meta.len() });
    }
    let bytes = fs::read(&path).map_err(|e| GitError::Failed {
        code: None,
        stderr: format!("{rel}: {e}"),
    })?;
    Ok(content_of(&bytes))
}

/// What the preview shows of these bytes: the text with its encoding and line ends, or "binary".
pub(crate) fn content_of(bytes: &[u8]) -> FileContent {
    let size = bytes.len() as u64;
    match decode(bytes) {
        Some(file) => FileContent::Text {
            text: file.text,
            bytes: size,
            encoding: file.encoding,
            eol: file.eol,
        },
        None => FileContent::Binary { bytes: size },
    }
}

/// The text of a file of the working tree, for the preview (at most `MAX_PREVIEW_BYTES`).
pub fn read_file(repo: &Path, rel: &str) -> Result<FileContent, GitError> {
    read_limited(repo, rel, MAX_PREVIEW_BYTES)
}

#[cfg(test)]
mod tests;
