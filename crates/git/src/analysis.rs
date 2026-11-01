//! The analysis of a repository: one page of the interface for each part, with what they share.
//!
//! - `overview`: the numbers of the Overview page (commits over time, who writes, when, in what).
//! - `health`, `hygiene`, `process`, `size`: the other pages.
//! - Here: the helpers that more than one page uses (the names of generated files and of languages, the months, the check of
//!   a branch) and the cache in `.git/nurgit/`, where the answer of a question is kept while the branches have not moved.
//!
//! Everything comes from a few `git` commands, read once. What it does *not* do: `git blame`.

use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;

use crate::refs::check_branch_name;
use crate::runner::{refused, run_git, text, GitError};

/// More commits than this are not read: the answer says it was cut.
pub const MAX_ANALYSED_COMMITS: usize = 200_000;

/// Files kept in the cache folder.
const MAX_CACHED: usize = 20;

/// Lockfiles, generated and vendored files: their lines say nothing about who writes the code.
pub fn is_generated(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    const NAMES: [&str; 14] = [
        "package-lock.json",
        "yarn.lock",
        "pnpm-lock.yaml",
        "Cargo.lock",
        "go.sum",
        "composer.lock",
        "poetry.lock",
        "Pipfile.lock",
        "Gemfile.lock",
        "packages.lock.json",
        "pubspec.lock",
        "mix.lock",
        "flake.lock",
        "bun.lockb",
    ];
    const DIRS: [&str; 7] = [
        "node_modules",
        "vendor",
        "dist",
        "build",
        "target",
        "__pycache__",
        ".yarn",
    ];
    NAMES.contains(&name)
        || name.ends_with(".min.js")
        || name.ends_with(".min.css")
        || name.ends_with(".map")
        || name.ends_with(".lock")
        || name.ends_with(".generated.ts")
        || path.split('/').rev().skip(1).any(|d| DIRS.contains(&d))
}

/// The name of the language of a file, from its extension; `None` for what is not code or text worth counting.
pub fn language_of(path: &str) -> &'static str {
    let name = path.rsplit('/').next().unwrap_or(path);
    let ext = match name.rsplit_once('.') {
        Some((stem, e)) if !stem.is_empty() => e.to_ascii_lowercase(),
        _ => String::new(),
    };
    match ext.as_str() {
        "ts" | "tsx" | "mts" | "cts" => "TypeScript",
        "js" | "jsx" | "mjs" | "cjs" => "JavaScript",
        "rs" => "Rust",
        "py" | "pyw" => "Python",
        "go" => "Go",
        "java" => "Java",
        "kt" | "kts" => "Kotlin",
        "swift" => "Swift",
        "c" | "h" => "C",
        "cc" | "cpp" | "cxx" | "hpp" | "hh" => "C++",
        "cs" => "C#",
        "rb" => "Ruby",
        "php" => "PHP",
        "sh" | "bash" | "zsh" => "Shell",
        "css" | "scss" | "sass" | "less" => "CSS",
        "html" | "htm" | "vue" | "svelte" => "HTML",
        "sql" => "SQL",
        "md" | "markdown" | "rst" | "txt" => "Markdown and text",
        "json" | "yaml" | "yml" | "toml" | "xml" | "ini" => "Config",
        _ => "Other",
    }
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// What a branch is, checked: it has to exist in this repository.
pub(crate) fn check_branch(program: &str, repo: &Path, name: &str) -> Result<(), GitError> {
    check_branch_name(program, repo, name)?;
    let spec = format!("{name}^{{commit}}");
    match run_git(program, Some(repo), &["rev-parse", "--verify", "-q", &spec]) {
        Ok(_) => Ok(()),
        Err(GitError::Failed { code: Some(1), .. }) => Err(refused("err.branch.missing", name)),
        Err(e) => Err(e),
    }
}

/// Every month from the oldest commit (or the start of the period) to now, `2026-09` style.
fn month_range(first: &str, last: &str) -> Vec<String> {
    let parse = |m: &str| -> Option<(i32, u32)> {
        let (y, mo) = m.split_once('-')?;
        Some((y.parse().ok()?, mo.parse().ok()?))
    };
    let (Some((mut y, mut m)), Some(end)) = (parse(first), parse(last)) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    while (y, m) <= end && out.len() < 1200 {
        out.push(format!("{y:04}-{m:02}"));
        m += 1;
        if m > 12 {
            m = 1;
            y += 1;
        }
    }
    out
}

/// The month of a time in seconds (UTC), `2026-09`.
fn month_of(secs: i64) -> String {
    // Days since 1970 to a civil date (Howard Hinnant's algorithm).
    let z = secs.div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}")
}

/// Where the answers are kept: `.git/nurgit/`.
fn cache_dir(program: &str, repo: &Path) -> Option<PathBuf> {
    let out = run_git(program, Some(repo), &["rev-parse", "--absolute-git-dir"]).ok()?;
    let dir = PathBuf::from(text(&out.stdout).trim());
    dir.is_absolute().then(|| dir.join("nurgit"))
}

/// What an answer depends on: the page, the question, where every branch and `HEAD` are, and the day (a period moves).
fn cache_key<Q: Hash>(program: &str, repo: &Path, kind: &str, q: &Q) -> Result<String, GitError> {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    kind.hash(&mut h);
    q.hash(&mut h);
    let refs = run_git(
        program,
        Some(repo),
        &["for-each-ref", "--format=%(objectname) %(refname)"],
    )?;
    refs.stdout.hash(&mut h);
    if let Ok(head) = run_git(
        program,
        Some(repo),
        &["rev-parse", "-q", "--verify", "HEAD"],
    ) {
        head.stdout.hash(&mut h);
    }
    (now() / 86_400).hash(&mut h);
    Ok(format!("{kind}-{:016x}.json", h.finish()))
}

fn keep_few(dir: &Path, kind: &str) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    let prefix = format!("{kind}-");
    let mut files: Vec<(SystemTime, PathBuf)> = rd
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with(&prefix))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    if files.len() <= MAX_CACHED {
        return;
    }
    files.sort();
    for (_, p) in files.iter().take(files.len() - MAX_CACHED) {
        let _ = fs::remove_file(p);
    }
}

/// The answer of a page for `query`: read from `.git/nurgit/` while no branch has moved (and it is the same day),
/// else made by `compute` and kept. `fresh` ignores what was kept.
pub(crate) fn cached<Q: Hash, T: Serialize + serde::de::DeserializeOwned>(
    program: &str,
    repo: &Path,
    kind: &str,
    query: &Q,
    fresh: bool,
    compute: impl FnOnce() -> Result<T, GitError>,
) -> Result<T, GitError> {
    let cache = cache_dir(program, repo).zip(cache_key(program, repo, kind, query).ok());
    if let (Some((dir, name)), false) = (&cache, fresh) {
        if let Ok(bytes) = fs::read(dir.join(name)) {
            if let Ok(found) = serde_json::from_slice::<T>(&bytes) {
                return Ok(found);
            }
        }
    }
    let result = compute()?;
    if let Some((dir, name)) = &cache {
        if fs::create_dir_all(dir).is_ok() {
            if let Ok(json) = serde_json::to_vec(&result) {
                let _ = fs::write(dir.join(name), json);
                keep_few(dir, kind);
            }
        }
    }
    Ok(result)
}

mod overview;
pub use overview::{overview, AuthorStat, Language, MonthCount, Overview, OverviewQuery};
mod health;
mod hygiene;
mod process;
mod size;
pub use health::{
    complexity, health_report, is_generic_message, Coupling, CouplingKind, FolderRisk, HealthQuery,
    HealthReport, Hotspot, Level, Suspect, SuspectReason,
};
pub use hygiene::{
    hygiene_report, name_problems, BadName, CaseGroup, CleanBranch, EolCounts, GoneBranch,
    HygieneReport, NameProblem,
};
pub use process::{
    conventional_type, is_fix, process_report, BranchState, FixMonth, ProcessBranch, ProcessQuery,
    ProcessReport, TagInfo, TypeCount, CONVENTIONAL_TYPES, SIZE_LIMITS,
};
pub use size::{size_report, BigFile, FolderSize, QuarterSize, SizeQuery, SizeReport, SizeScope};

#[cfg(test)]
mod tests;
