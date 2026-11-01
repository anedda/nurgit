//! Repeatable Git repositories for tests.
//!
//! Everything that makes a repository differ from run to run is fixed: author, committer, dates
//! (one minute apart, from 2026-01-01), the default branch (`main`), and the user and system
//! configuration of the machine are ignored. Two repositories built the same way therefore have
//! the same commit hashes, and a test can state exactly what it expects.
//!
//! The commands are real `git` commands: the point is to test against the behavior of Git itself.

use std::cell::Cell;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use tempfile::TempDir;

/// A repository in a folder that is deleted when the value is dropped (unless it was created in a given folder).
pub struct TestRepo {
    root: PathBuf,
    /// An empty file used as the global and system configuration, so the machine's settings do not leak in.
    empty_config: PathBuf,
    tick: Cell<u32>,
    _tmp: Option<TempDir>,
}

impl TestRepo {
    /// A repository with no commit: `git init` and nothing else.
    pub fn empty() -> TestRepo {
        let tmp = tempfile::tempdir().expect("temporary folder");
        let root = tmp.path().join("repo");
        Self::init(root, Some(tmp))
    }

    /// Like `empty()`, with the folder of the repository named `name` (the name shows in the tab of the app).
    pub fn empty_named(name: &str) -> TestRepo {
        let tmp = tempfile::tempdir().expect("temporary folder");
        let root = tmp.path().join(name);
        Self::init(root, Some(tmp))
    }

    /// `n` commits on `main`, each changing `file.txt` (the file ends with one line per commit).
    pub fn linear(n: u32) -> TestRepo {
        let repo = Self::empty();
        repo.add_linear_commits(n);
        repo
    }

    /// `main` with three commits, and a branch `feature` that leaves it after the second one and has two commits of its own.
    /// HEAD is on `main`, the working tree is clean.
    ///
    /// ```text
    /// * feature-2   (feature)
    /// * feature-1
    /// | * commit 3  (main, HEAD)
    /// |/
    /// * commit 2
    /// * commit 1
    /// ```
    pub fn with_branch() -> TestRepo {
        let repo = Self::linear(3);
        repo.git(&["switch", "-c", "feature", "HEAD~1"]);
        repo.write("feature.txt", "feature 1\n");
        repo.commit_all("feature-1");
        repo.write("feature.txt", "feature 1\nfeature 2\n");
        repo.commit_all("feature-2");
        repo.git(&["switch", "main"]);
        repo
    }

    /// The same as `empty()`, but in a folder of your choice (it must not exist yet or be empty); it is not deleted.
    pub fn create_in(dir: &Path) -> TestRepo {
        Self::init(dir.to_path_buf(), None)
    }

    fn init(root: PathBuf, tmp: Option<TempDir>) -> TestRepo {
        fs::create_dir_all(&root).expect("repository folder");
        let empty_config = root.with_file_name(format!(
            "{}.gitconfig-empty",
            root.file_name().and_then(|n| n.to_str()).unwrap_or("repo")
        ));
        fs::write(&empty_config, "").expect("empty configuration file");
        let repo = TestRepo {
            root,
            empty_config,
            tick: Cell::new(0),
            _tmp: tmp,
        };
        repo.git(&["init", "-q", "-b", "main"]);
        // The nurgit code under test runs the real `git` with the real configuration, which on Windows usually says
        // `core.autocrlf=true`: the files would come back from a merge or a restore with CRLF. The tests ask for it
        // when they want it.
        repo.git(&["config", "core.autocrlf", "false"]);
        // On Windows git refuses, even in the index, the names that NTFS cannot hold (`aux.txt`, `a*.txt`): the tests that
        // are about those names (`add_to_index`) need it off. Elsewhere it is off already.
        repo.git(&["config", "core.protectNTFS", "false"]);
        repo
    }

    pub fn path(&self) -> &Path {
        &self.root
    }

    /// Writes a file (creating folders as needed); the contents are written exactly as given, bytes included.
    pub fn write(&self, rel: &str, contents: &str) {
        self.write_bytes(rel, contents.as_bytes());
    }

    pub fn write_bytes(&self, rel: &str, contents: &[u8]) {
        let path = self.root.join(rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("folder");
        }
        fs::write(path, contents).expect("file");
    }

    /// Puts a file straight into the index, without creating it on the disk: for names the disk of some systems refuses
    /// or merges (`aux.txt` on Windows, `Readme.txt` next to `readme.txt` where the case does not count).
    /// Set `core.ignoreCase` to `false` first if names differ only by case.
    pub fn add_to_index(&self, rel: &str, contents: &str) {
        self.add_to_index_with_mode(rel, contents, "100644");
    }

    /// Like `add_to_index`, with the mode of the entry (`100755` for an executable file).
    pub fn add_to_index_with_mode(&self, rel: &str, contents: &str, mode: &str) {
        let blob = self.root.with_file_name(format!(
            "{}.blob",
            self.root
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("repo")
        ));
        fs::write(&blob, contents).expect("blob file");
        let oid = self
            .git(&["hash-object", "-w", &blob.to_string_lossy()])
            .trim()
            .to_string();
        let _ = fs::remove_file(&blob);
        self.git(&[
            "update-index",
            "--add",
            "--cacheinfo",
            &format!("{mode},{oid},{rel}"),
        ]);
    }

    /// `git add -A` and `git commit` with the next fixed date. Returns the hash of the new commit.
    pub fn commit_all(&self, message: &str) -> String {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "--allow-empty", "-m", message]);
        self.git(&["rev-parse", "HEAD"]).trim().to_string()
    }

    /// Runs `git <args>` in the repository and returns what it printed. Panics if git fails:
    /// a test that needs a failing command runs it through `git_status`.
    pub fn git(&self, args: &[&str]) -> String {
        let (ok, out, err) = self.run(args);
        assert!(ok, "git {args:?} failed: {err}");
        out
    }

    /// Like `git`, but tells whether the command succeeded instead of panicking.
    pub fn git_status(&self, args: &[&str]) -> (bool, String) {
        let (ok, out, err) = self.run(args);
        (ok, if ok { out } else { err })
    }

    fn run(&self, args: &[&str]) -> (bool, String, String) {
        // One minute per call that can create a commit or tag keeps the dates distinct and the hashes stable.
        let n = self.tick.get();
        self.tick.set(n + 1);
        let date = format!("2026-01-01T12:{:02}:{:02}+0000", (n / 60) % 60, n % 60);
        let out = Command::new("git")
            .args(args)
            .current_dir(&self.root)
            .env("LC_ALL", "C")
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_CONFIG_GLOBAL", &self.empty_config)
            .env("GIT_CONFIG_SYSTEM", &self.empty_config)
            .env("GIT_AUTHOR_NAME", "Test Author")
            .env("GIT_AUTHOR_EMAIL", "author@test.invalid")
            .env("GIT_AUTHOR_DATE", &date)
            .env("GIT_COMMITTER_NAME", "Test Committer")
            .env("GIT_COMMITTER_EMAIL", "committer@test.invalid")
            .env("GIT_COMMITTER_DATE", &date)
            .output()
            .expect("git must be installed to run the tests");
        (
            out.status.success(),
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    }

    fn add_linear_commits(&self, n: u32) {
        let mut text = String::new();
        for i in 1..=n {
            text.push_str(&format!("line {i}\n"));
            self.write("file.txt", &text);
            self.commit_all(&format!("commit {i}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_repository_has_no_commit() {
        let repo = TestRepo::empty();
        let (ok, _) = repo.git_status(&["rev-parse", "--verify", "HEAD"]);
        assert!(!ok);
        assert_eq!(
            repo.git(&["symbolic-ref", "--short", "HEAD"]).trim(),
            "main"
        );
    }

    #[test]
    fn linear_history() {
        let repo = TestRepo::linear(3);
        assert_eq!(repo.git(&["rev-list", "--count", "HEAD"]).trim(), "3");
        let log = repo.git(&["log", "--format=%s"]);
        assert_eq!(
            log.lines().collect::<Vec<_>>(),
            ["commit 3", "commit 2", "commit 1"]
        );
        assert_eq!(
            repo.git(&["status", "--porcelain"]),
            "",
            "the working tree is clean"
        );
    }

    #[test]
    fn branch_layout() {
        let repo = TestRepo::with_branch();
        assert_eq!(
            repo.git(&["symbolic-ref", "--short", "HEAD"]).trim(),
            "main"
        );
        assert_eq!(repo.git(&["rev-list", "--count", "main"]).trim(), "3");
        assert_eq!(repo.git(&["rev-list", "--count", "feature"]).trim(), "4");
        assert_eq!(repo.git(&["rev-list", "--count", "--all"]).trim(), "5");
        // `feature` leaves `main` after the second commit.
        assert_eq!(
            repo.git(&["merge-base", "main", "feature"]).trim(),
            repo.git(&["rev-parse", "main~1"]).trim()
        );
        assert_eq!(repo.git(&["status", "--porcelain"]), "");
    }

    #[test]
    fn hashes_are_repeatable() {
        let a = TestRepo::with_branch();
        let b = TestRepo::with_branch();
        for rev in ["main", "feature"] {
            assert_eq!(
                a.git(&["rev-parse", rev]),
                b.git(&["rev-parse", rev]),
                "{rev}"
            );
        }
    }

    #[test]
    fn machine_configuration_does_not_leak_in() {
        let repo = TestRepo::empty();
        let (_, name) = repo.git_status(&["config", "--get", "user.name"]);
        assert!(
            !name.contains("Test Author"),
            "identity comes from the environment, not from the configuration"
        );
        // Even with a global identity on the machine, the commits use the fixed one.
        repo.write("a.txt", "a\n");
        repo.commit_all("first");
        assert_eq!(
            repo.git(&["log", "-1", "--format=%an <%ae>"]).trim(),
            "Test Author <author@test.invalid>"
        );
    }

    #[test]
    fn create_in_keeps_the_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("kept");
        {
            let repo = TestRepo::create_in(&dir);
            repo.write("x.txt", "x\n");
            repo.commit_all("kept");
        }
        assert!(
            dir.join(".git").is_dir(),
            "the repository is still there after the value is dropped"
        );
    }
}
