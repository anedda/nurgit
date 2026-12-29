//! The history: the commits of the repository in topological order, with their graph, decorations
//! (branches, tags...) and a search; and the detail of one commit.
//!
//! `git log` is read once into a [`HistoryIndex`]; the UI then asks for windows of rows as the user scrolls,
//! so a history of 100 000 commits never travels whole. The index is rebuilt when the references change.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use nurgit_graph::{layout, GraphRow};
use serde::{Deserialize, Serialize};

use crate::file_diff::{blob, compare_with, FileDiff, Side};
use crate::pathbytes::{encode, spec};
use crate::runner::{run_git, run_git_input, GitError};
use crate::stage::has_head;
use crate::submodule::tree_change;
use nurgit_diff::Whitespace;

/// Which commits to list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Scope {
    /// What the current branch (or detached `HEAD`) can reach.
    Current,
    /// Every branch, remote branch, tag and stash.
    All,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum RefKind {
    /// `HEAD` when it is detached.
    Head,
    Branch,
    Remote,
    Tag,
    Stash,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RefLabel {
    /// Short name: `main`, `origin/main`, `v1.0`.
    pub name: String,
    pub kind: RefKind,
    /// The branch checked out (what `HEAD` points to).
    pub current: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitRow {
    pub oid: String,
    pub parents: Vec<String>,
    pub author: String,
    pub email: String,
    /// Author date, seconds since 1970.
    pub time: i64,
    pub subject: String,
    pub refs: Vec<RefLabel>,
    pub graph: GraphRow,
}

/// The commits of a repository, ready to be served by windows.
#[derive(Debug)]
pub struct HistoryIndex {
    rows: Vec<CommitRow>,
    max_width: u16,
}

impl HistoryIndex {
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// The most columns the graph needs anywhere.
    pub fn max_width(&self) -> u16 {
        self.max_width
    }

    /// Rows `start..start + count` (fewer at the end).
    pub fn window(&self, start: usize, count: usize) -> &[CommitRow] {
        let start = start.min(self.rows.len());
        let end = start.saturating_add(count).min(self.rows.len());
        &self.rows[start..end]
    }

    /// The row of a commit.
    pub fn position(&self, oid: &str) -> Option<usize> {
        self.rows.iter().position(|r| r.oid == oid)
    }

    /// The next row (after `from`, or before it if `forward` is false, wrapping around) whose subject, author,
    /// e-mail or id contains `query`, ignoring case. `from` is where the user is now; `None` starts at the end.
    pub fn find(&self, query: &str, from: Option<usize>, forward: bool) -> Option<usize> {
        self.find_matching(
            &HistoryFilter {
                query: query.to_string(),
                ..HistoryFilter::default()
            },
            None,
            from,
            forward,
        )
    }

    /// Like [`find`](Self::find), but through a [`HistoryFilter`]: the text can be looked for in one place only,
    /// the commits can be limited to a stretch of time, and `only` (the commits whose content changed the searched
    /// text, see [`content_oids`]) replaces the text test when it is given.
    pub fn find_matching(
        &self,
        filter: &HistoryFilter,
        only: Option<&HashSet<String>>,
        from: Option<usize>,
        forward: bool,
    ) -> Option<usize> {
        let q = filter.query.trim().to_lowercase();
        let n = self.rows.len();
        if n == 0
            || (only.is_none() && q.is_empty() && filter.since.is_none() && filter.until.is_none())
        {
            return None;
        }
        let hit = |r: &CommitRow| {
            if filter.since.is_some_and(|t| r.time < t) || filter.until.is_some_and(|t| r.time > t)
            {
                return false;
            }
            if let Some(oids) = only {
                return oids.contains(&r.oid);
            }
            if q.is_empty() {
                return true;
            }
            let by_author =
                r.author.to_lowercase().contains(&q) || r.email.to_lowercase().contains(&q);
            match filter.field {
                SearchField::Any => {
                    by_author || r.subject.to_lowercase().contains(&q) || r.oid.starts_with(&q)
                }
                SearchField::Author => by_author,
                SearchField::Message => r.subject.to_lowercase().contains(&q),
                SearchField::Content => false,
            }
        };
        // One full turn, starting next to `from`.
        let start = match (from, forward) {
            (Some(f), true) => f + 1,
            (Some(f), false) => f + n - 1,
            (None, true) => 0,
            (None, false) => n - 1,
        };
        (0..n)
            .map(|k| {
                if forward {
                    (start + k) % n
                } else {
                    (start + n - k) % n
                }
            })
            .find(|&i| hit(&self.rows[i]))
    }
}

/// Where a search looks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SearchField {
    /// Message, author, e-mail and id.
    #[default]
    Any,
    Message,
    Author,
    /// The lines the commits added or removed (`git log -S`).
    Content,
}

/// What a search asks for: a text, where to look for it, and optionally a stretch of time (seconds since 1970,
/// author date, both ends included).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryFilter {
    #[serde(default)]
    pub query: String,
    #[serde(default)]
    pub field: SearchField,
    pub since: Option<i64>,
    pub until: Option<i64>,
}

/// The commits that added or removed `text` somewhere in their changes (the pickaxe, `git log -S`): the ones
/// that touched how many times it occurs. It reads the content of every commit, so it takes a while on a big
/// repository: it is run when the user asks, not while typing.
pub fn content_oids(
    program: &str,
    repo: &Path,
    scope: Scope,
    text: &str,
) -> Result<HashSet<String>, GitError> {
    if text.is_empty() || (scope == Scope::Current && !has_head(program, repo)?) {
        return Ok(HashSet::new());
    }
    let pick = format!("-S{text}");
    let out = run_git(
        program,
        Some(repo),
        &[
            "log",
            "--format=%H",
            "--no-textconv",
            &pick,
            match scope {
                Scope::Current => "HEAD",
                Scope::All => "--all",
            },
        ],
    )?;
    Ok(String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::to_string)
        .collect())
}

fn parse_refs(decorations: &str) -> Vec<RefLabel> {
    let mut out = Vec::new();
    for item in decorations.split(", ").filter(|s| !s.is_empty()) {
        if item == "HEAD" {
            out.push(RefLabel {
                name: "HEAD".into(),
                kind: RefKind::Head,
                current: true,
            });
            continue;
        }
        let (item, current) = match item.strip_prefix("HEAD -> ") {
            Some(rest) => (rest, true),
            None => (item, false),
        };
        let item = item.strip_prefix("tag: ").unwrap_or(item);
        let (kind, name) = if let Some(n) = item.strip_prefix("refs/heads/") {
            (RefKind::Branch, n)
        } else if let Some(n) = item.strip_prefix("refs/remotes/") {
            (RefKind::Remote, n)
        } else if let Some(n) = item.strip_prefix("refs/tags/") {
            (RefKind::Tag, n)
        } else if item == "refs/stash" {
            (RefKind::Stash, "stash")
        } else {
            (RefKind::Other, item.strip_prefix("refs/").unwrap_or(item))
        };
        // `origin/HEAD` is a pointer, not something to show next to the branch it points to.
        if kind == RefKind::Remote && name.ends_with("/HEAD") {
            continue;
        }
        out.push(RefLabel {
            name: name.to_string(),
            kind,
            current,
        });
    }
    out
}

/// Reads the history. With no commits (a new repository) the index is empty.
pub fn load_history(program: &str, repo: &Path, scope: Scope) -> Result<HistoryIndex, GitError> {
    if scope == Scope::Current && !has_head(program, repo)? {
        return Ok(HistoryIndex {
            rows: Vec::new(),
            max_width: 1,
        });
    }
    let mut args = vec![
        "log",
        "--topo-order",
        "--decorate=full",
        "-z",
        "--format=%H%x1f%P%x1f%an%x1f%ae%x1f%at%x1f%D%x1f%s",
    ];
    args.push(match scope {
        Scope::Current => "HEAD",
        Scope::All => "--all",
    });
    let out = run_git(program, Some(repo), &args)?;

    struct Raw {
        oid: String,
        parents: Vec<String>,
        author: String,
        email: String,
        time: i64,
        refs: Vec<RefLabel>,
        subject: String,
    }
    let mut raws: Vec<Raw> = Vec::new();
    for record in out.stdout.split(|&b| b == 0).filter(|r| !r.is_empty()) {
        let text = String::from_utf8_lossy(record);
        // A message can never hold the separator (0x1f), but a record may start with a newline git adds.
        let f: Vec<&str> = text.trim_start_matches('\n').splitn(7, '\u{1f}').collect();
        if f.len() != 7 {
            return Err(GitError::UnexpectedOutput {
                what: "git log".into(),
                detail: text.chars().take(200).collect(),
            });
        }
        raws.push(Raw {
            oid: f[0].to_string(),
            parents: f[1].split_whitespace().map(str::to_string).collect(),
            author: f[2].to_string(),
            email: f[3].to_string(),
            time: f[4].parse().unwrap_or(0),
            refs: parse_refs(f[5]),
            subject: f[6].to_string(),
        });
    }

    let by_oid: HashMap<&str, usize> = raws
        .iter()
        .enumerate()
        .map(|(i, r)| (r.oid.as_str(), i))
        .collect();
    // Only parents that come later in the list are lines to draw (`--topo-order` puts every child first;
    // a parent that is missing or earlier would only happen with a broken repository).
    let parent_rows: Vec<Vec<Option<usize>>> = raws
        .iter()
        .enumerate()
        .map(|(i, r)| {
            r.parents
                .iter()
                .map(|p| by_oid.get(p.as_str()).copied().filter(|&j| j > i))
                .collect()
        })
        .collect();
    let graph = layout(&parent_rows);
    let max_width = graph.iter().map(|g| g.width).max().unwrap_or(1);
    let rows = raws
        .into_iter()
        .zip(graph)
        .map(|(r, graph)| CommitRow {
            oid: r.oid,
            parents: r.parents,
            author: r.author,
            email: r.email,
            time: r.time,
            subject: r.subject,
            refs: r.refs,
            graph,
        })
        .collect();
    Ok(HistoryIndex { rows, max_width })
}

// --- The detail of one commit ----------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Person {
    pub name: String,
    pub email: String,
    pub time: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitFile {
    pub path: String,
    /// For a rename or a copy: the old path.
    pub orig_path: Option<String>,
    /// `A`dded, `M`odified, `D`eleted, `R`enamed, `C`opied, `T`ype changed.
    pub status: char,
    /// Lines added and removed; `None` for a file that is not text.
    pub additions: Option<u32>,
    pub deletions: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitDetail {
    pub oid: String,
    pub parents: Vec<String>,
    pub author: Person,
    pub committer: Person,
    /// The whole message, subject first.
    pub message: String,
    /// What the commit changed with respect to its first parent (for a merge, to the first parent).
    pub files: Vec<CommitFile>,
}

/// An id typed or sent by the UI must be hexadecimal: it ends up on a git command line.
pub(crate) fn check_oid(oid: &str) -> Result<(), GitError> {
    if (4..=64).contains(&oid.len()) && oid.bytes().all(|b| b.is_ascii_hexdigit()) {
        Ok(())
    } else {
        Err(GitError::Refused {
            code: "err.history.badId",
            detail: oid.chars().take(80).collect(),
        })
    }
}

pub(crate) fn empty_tree(program: &str, repo: &Path) -> Result<String, GitError> {
    let out = run_git_input(
        program,
        Some(repo),
        &["hash-object", "-t", "tree", "--stdin"],
        b"",
    )?;
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

pub(crate) fn first_parent(
    program: &str,
    repo: &Path,
    oid: &str,
) -> Result<Option<String>, GitError> {
    let out = run_git(program, Some(repo), &["show", "-s", "--format=%P", oid])?;
    Ok(String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .next()
        .map(str::to_string))
}

fn person(name: &str, email: &str, time: &str) -> Person {
    Person {
        name: name.to_string(),
        email: email.to_string(),
        time: time.parse().unwrap_or(0),
    }
}

/// Lines added and removed, by the new path of the file.
type LineCounts = HashMap<String, (Option<u32>, Option<u32>)>;

/// Lines added and removed per file (by its new path), as `git diff --numstat` counts them; binary files have none.
fn line_counts(
    program: &str,
    repo: &Path,
    base: &str,
    target: &str,
) -> Result<LineCounts, GitError> {
    let out = run_git(
        program,
        Some(repo),
        &[
            "diff",
            "--numstat",
            "-z",
            "-M",
            "--no-ext-diff",
            "--no-color",
            base,
            target,
        ],
    )?;
    let mut counts = HashMap::new();
    let mut fields = out.stdout.split(|&b| b == 0).filter(|r| !r.is_empty());
    while let Some(record) = fields.next() {
        let text = String::from_utf8_lossy(record);
        let mut parts = text.splitn(3, '\t');
        let (Some(a), Some(d), Some(name)) = (parts.next(), parts.next(), parts.next()) else {
            continue;
        };
        // A rename has an empty name here, then the old and the new path as two more fields.
        let path = if name.is_empty() {
            fields.next();
            fields.next().map(encode).unwrap_or_default()
        } else {
            encode(name.as_bytes())
        };
        counts.insert(path, (a.parse().ok(), d.parse().ok()));
    }
    Ok(counts)
}

/// The files that differ between two commits (or trees), as `git diff --name-status` lists them.
pub(crate) fn changed_files(
    program: &str,
    repo: &Path,
    base: &str,
    target: &str,
) -> Result<Vec<CommitFile>, GitError> {
    let diff = run_git(
        program,
        Some(repo),
        &[
            "diff",
            "--name-status",
            "-z",
            "-M",
            "--no-ext-diff",
            "--no-color",
            base,
            target,
        ],
    )?;
    let mut files = Vec::new();
    let mut fields = diff.stdout.split(|&b| b == 0).filter(|r| !r.is_empty());
    while let Some(status) = fields.next() {
        let letter = status.first().copied().unwrap_or(b'M') as char;
        let first = fields.next().map(encode).unwrap_or_default();
        if letter == 'R' || letter == 'C' {
            let second = fields.next().map(encode).unwrap_or_default();
            files.push(CommitFile {
                path: second,
                orig_path: Some(first),
                status: letter,
                additions: None,
                deletions: None,
            });
        } else {
            files.push(CommitFile {
                path: first,
                orig_path: None,
                status: letter,
                additions: None,
                deletions: None,
            });
        }
    }
    let counts = line_counts(program, repo, base, target)?;
    for f in &mut files {
        if let Some(&(a, d)) = counts.get(&f.path) {
            f.additions = a;
            f.deletions = d;
        }
    }
    Ok(files)
}

pub fn commit_detail(program: &str, repo: &Path, oid: &str) -> Result<CommitDetail, GitError> {
    check_oid(oid)?;
    let out = run_git(
        program,
        Some(repo),
        &[
            "show",
            "-s",
            "--format=%H%x1f%P%x1f%an%x1f%ae%x1f%at%x1f%cn%x1f%ce%x1f%ct%x1f%B",
            oid,
        ],
    )?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let f: Vec<&str> = text.splitn(9, '\u{1f}').collect();
    if f.len() != 9 {
        return Err(GitError::UnexpectedOutput {
            what: "git show".into(),
            detail: text.chars().take(200).collect(),
        });
    }
    let parents: Vec<String> = f[1].split_whitespace().map(str::to_string).collect();

    let base = match parents.first() {
        Some(p) => p.clone(),
        None => empty_tree(program, repo)?,
    };
    let files = changed_files(program, repo, &base, f[0])?;

    Ok(CommitDetail {
        oid: f[0].to_string(),
        parents,
        author: person(f[2], f[3], f[4]),
        committer: person(f[5], f[6], f[7]),
        message: f[8].trim_end().to_string(),
        files,
    })
}

/// The difference of one file of a commit against the first parent (a new file against nothing).
pub fn commit_file_diff(
    program: &str,
    repo: &Path,
    oid: &str,
    path: &str,
    orig_path: Option<&str>,
) -> Result<FileDiff, GitError> {
    commit_file_diff_with(program, repo, oid, path, orig_path, Whitespace::None)
}

/// [`commit_file_diff`] with some whitespace differences not counting.
pub fn commit_file_diff_with(
    program: &str,
    repo: &Path,
    oid: &str,
    path: &str,
    orig_path: Option<&str>,
    whitespace: Whitespace,
) -> Result<FileDiff, GitError> {
    check_oid(oid)?;
    let parent = first_parent(program, repo, oid)?;
    let left = match &parent {
        Some(p) => blob(
            program,
            repo,
            spec(&format!("{p}:"), orig_path.unwrap_or(path)),
        ),
        None => Ok(Side::Missing),
    };
    let right = blob(program, repo, spec(&format!("{oid}:"), path));
    // A submodule has no file to read: its commit is not an object of this repository.
    let readable = |s: &Result<Side, GitError>| matches!(s, Ok(Side::Bytes(_) | Side::TooLarge(_)));
    if !(readable(&left) && readable(&right)) {
        if let Some(diff) = tree_change(program, repo, parent.as_deref(), oid, path, orig_path)? {
            return Ok(diff);
        }
    }
    compare_with(left?, right?, whitespace)
}

#[cfg(test)]
mod tests;
