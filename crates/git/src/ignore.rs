//! Adding a line to the `.gitignore` of the repository, for a file, for the files with its extension or for its folder.

use std::fs;
use std::io::Write;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::pathbytes::decode;
use crate::runner::GitError;
use crate::tree::inside;

/// What the new line says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum IgnoreScope {
    /// This file, from the root of the repository: `/dir/name.ext`.
    File,
    /// Every file with this extension, anywhere: `*.ext`.
    Extension,
    /// The folder of the file, from the root: `/dir/`.
    Folder,
}

/// The line that was added, or found already there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IgnoreAdded {
    pub pattern: String,
    /// `false`: the line was in the file already, and nothing was written.
    pub added: bool,
}

fn refused(code: &'static str, detail: impl Into<String>) -> GitError {
    GitError::Refused {
        code,
        detail: detail.into(),
    }
}

/// A name as a literal pattern: the characters that mean something to git are escaped, and so is a space at the end.
fn escape(name: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(name.len() + 2);
    for (i, &b) in name.iter().enumerate() {
        let trailing_space = b == b' ' && i + 1 == name.len();
        if matches!(b, b'\\' | b'*' | b'?' | b'[') || trailing_space {
            out.push(b'\\');
        }
        out.push(b);
    }
    out
}

/// The line for `path` (a path of the repository, as `pathbytes` carries it).
fn pattern_for(path: &str, scope: IgnoreScope) -> Result<Vec<u8>, GitError> {
    let bytes = decode(path.trim_end_matches('/'));
    // A line is a line: a name with a line break in it cannot be one.
    if bytes.iter().any(|&b| b == b'\n' || b == b'\r' || b == 0) {
        return Err(refused("err.ignore.badName", path));
    }
    let (dir, name) = match bytes.iter().rposition(|&b| b == b'/') {
        Some(at) => (&bytes[..at], &bytes[at + 1..]),
        None => (&bytes[..0], &bytes[..]),
    };
    let mut line = Vec::new();
    match scope {
        IgnoreScope::File => {
            line.push(b'/');
            line.extend(escape(&bytes));
        }
        IgnoreScope::Extension => {
            // `.env` and `Makefile` have no extension, `name.` neither.
            let dot = name.iter().rposition(|&b| b == b'.');
            match dot {
                Some(d) if d > 0 && d + 1 < name.len() => {
                    line.extend(b"*.");
                    line.extend(escape(&name[d + 1..]));
                }
                _ => return Err(refused("err.ignore.noExtension", path)),
            }
        }
        IgnoreScope::Folder => {
            if dir.is_empty() {
                return Err(refused("err.ignore.noFolder", path));
            }
            line.push(b'/');
            line.extend(escape(dir));
            line.push(b'/');
        }
    }
    Ok(line)
}

/// Adds the line for `path` to `.gitignore` (created if it is not there), unless it is there already. The file keeps its line
/// endings (a new line uses the ones it has) and its other lines.
pub fn ignore_add(repo: &Path, path: &str, scope: IgnoreScope) -> Result<IgnoreAdded, GitError> {
    inside(repo, path.trim_end_matches('/'))?;
    let line = pattern_for(path, scope)?;
    let file = repo.join(".gitignore");
    let existing = match fs::read(&file) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(e) => return Err(refused("err.ignore.write", e.to_string())),
    };
    let shown = String::from_utf8_lossy(&line).into_owned();
    if existing
        .split(|&b| b == b'\n')
        .any(|l| l.strip_suffix(b"\r").unwrap_or(l) == line.as_slice())
    {
        return Ok(IgnoreAdded {
            pattern: shown,
            added: false,
        });
    }
    let windows = existing.windows(2).any(|w| w == b"\r\n");
    let eol: &[u8] = if windows { b"\r\n" } else { b"\n" };
    let mut add = Vec::new();
    if !existing.is_empty() && !existing.ends_with(b"\n") {
        add.extend(eol);
    }
    add.extend(&line);
    add.extend(eol);
    fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&file)
        .and_then(|mut f| f.write_all(&add))
        .map_err(|e| refused("err.ignore.write", e.to_string()))?;
    Ok(IgnoreAdded {
        pattern: shown,
        added: true,
    })
}

#[cfg(test)]
mod tests;
