//! `nurgit-fixgen [out.json]`: builds a repository with every kind of change (staged, modified, untracked,
//! renamed, deleted, binary, huge, line endings only, odd names), asks the git crate for the status and for the diff of
//! every file, and prints it all as JSON. The UI test answers the app's commands with this file, so what it
//! shows is what the real code produces from real git output.

use std::collections::BTreeMap;
use std::fs;

use nurgit_git::{
    blame, commit_detail, commit_file_diff, file_diff, list_files, list_refs, load_history,
    open_repository, read_file, status, Area, FileDiff, Scope, StatusEntry,
};
use nurgit_testrepo::TestRepo;
use serde_json::{json, Value};

const APP_TSX: &str = r#"import { useEffect, useState } from "react";

export default function Home() {
  const t = useT();
  const version = useGitVersion();
  const [open, setOpen] = useState(false);

  return (
    <main>
      <Logo size={96} />
      <h1>NurGit</h1>
    </main>
  );
}
"#;

const APP_TSX_NEW: &str = r#"import { useEffect, useState } from "react";

export default function Home() {
  const t = useT();
  const [git, setGit] = useState(null);
  const [open, setOpen] = useState(false);

  useEffect(() => {
    let gone = false;
  }, []);

  return (
    <main className="home">
      <Logo size={96} />
      <h1>NurGit</h1>
      <p>{t("home.tagline")}</p>
    </main>
  );
}
"#;

fn scenario() -> TestRepo {
    let repo = TestRepo::empty_named("nurdiff");
    repo.write("README.md", "# NurDiff\n\nCompare files and folders.\n");
    repo.write("src/App.tsx", APP_TSX);
    repo.write("both.txt", "one\ntwo\nthree\n");
    repo.write("old.txt", "to be deleted\nsecond line\n");
    repo.write("rename-me.txt", "alpha\nbeta\ngamma\ndelta\nepsilon\n");
    repo.write("crlf.txt", "first\nsecond\n");
    repo.commit_all("Initial commit");
    repo.git(&["tag", "v0.1.0"]);

    // A history with a branch that was merged, and a remote branch, for the history view.
    repo.git(&["checkout", "-q", "-b", "feature/i18n"]);
    repo.write("docs/i18n.md", "# Translations\n\nEnglish and Italian.\n");
    repo.commit_all("Add the Italian catalog");
    repo.write(
        "docs/i18n.md",
        "# Translations\n\nEnglish and Italian.\nMore languages later.\n",
    );
    repo.commit_all("Document how to add a language\n\nA new catalog is a copy of en.json.");
    repo.git(&["checkout", "-q", "main"]);
    repo.write("docs/changelog.txt", "alpha\nbeta\ngamma\ndelta\nepsilon\n");
    repo.commit_all("Start the changelog");
    repo.git(&[
        "merge",
        "-q",
        "--no-ff",
        "-m",
        "Merge branch 'feature/i18n'",
        "feature/i18n",
    ]);
    repo.git(&["mv", "docs/changelog.txt", "docs/history.txt"]);
    repo.write("docs/history.txt", "alpha\nbeta\nGAMMA\ndelta\nepsilon\n");
    repo.write(
        "docs/i18n.md",
        "# Translations\n\nEnglish and Italian.\nMore languages later.\nSee history.txt.\n",
    );
    repo.commit_all("Rename the changelog and link it");
    let head = repo.git(&["rev-parse", "HEAD"]).trim().to_string();
    repo.git(&["update-ref", "refs/remotes/origin/main", &head]);
    // A branch that was never merged: only "all branches" shows it.
    repo.git(&["checkout", "-q", "-b", "experiment", "v0.1.0"]);
    repo.write("docs/experiment.md", "# An idea\n");
    repo.commit_all("Try a new idea");
    repo.git(&["checkout", "-q", "main"]);

    // staged
    repo.write(
        "README.md",
        "# NurDiff\n\nCompare files and folders, side by side.\n\nSee the docs.\n",
    );
    repo.git(&["add", "README.md"]);
    repo.write("docs/piano.md", "# Plan\n\n- M0\n- M1\n");
    repo.git(&["add", "docs/piano.md"]);
    repo.git(&["mv", "rename-me.txt", "renamed.txt"]);
    repo.write("renamed.txt", "alpha\nbeta\nGAMMA\ndelta\nepsilon\n");
    repo.git(&["add", "renamed.txt"]);
    // staged and then modified again
    repo.write("both.txt", "one\ntwo staged\nthree\n");
    repo.git(&["add", "both.txt"]);
    repo.write(
        "both.txt",
        "one\ntwo staged\nthree\nfour in the working tree\n",
    );
    // modified, not staged
    repo.write("src/App.tsx", APP_TSX_NEW);
    fs::remove_file(repo.path().join("old.txt")).unwrap();
    repo.write_bytes("crlf.txt", b"first\r\nsecond\r\n");
    // untracked
    repo.write("notes.txt", "remember to try it\non a real repository\n");
    repo.write("dir with space/ünï cödé.txt", "unicode names work\n");
    // A name that is not UTF-8 (Linux only: other systems refuse to create it).
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::ffi::OsStrExt;
        let name = std::ffi::OsStr::from_bytes(b"caf\xe9 \xff.txt");
        fs::write(repo.path().join(name), "not utf-8\nname\n").expect("write");
    }
    repo.write_bytes("logo.bin", &[0x89, b'P', b'N', b'G', 0, 0, 0, 1, 2, 3]);
    repo.write("huge.log", &"a line of a very long log\n".repeat(120_000));
    repo
}

fn main() {
    let repo = scenario();
    let info = open_repository("git", repo.path()).expect("open");
    let st = status("git", repo.path(), None).expect("status");
    let version = nurgit_git::git_version("git").expect("version");

    let mut diffs: BTreeMap<String, Value> = BTreeMap::new();
    let mut add = |entry: &StatusEntry, area: Area, key: &str| {
        let d: FileDiff = file_diff("git", repo.path(), entry, area).expect("file_diff");
        diffs.insert(
            format!("{key}:{}", entry.path),
            serde_json::to_value(d).unwrap(),
        );
    };
    for e in &st.entries {
        if e.conflict.is_some() || e.untracked {
            add(e, Area::Unstaged, "unstaged");
        } else {
            if e.index.is_some() {
                add(e, Area::Staged, "staged");
            }
            if e.worktree.is_some() {
                add(e, Area::Unstaged, "unstaged");
            }
        }
    }

    // The history, for both scopes, with the detail and the file diffs of every commit.
    let mut history = serde_json::Map::new();
    let mut details: BTreeMap<String, Value> = BTreeMap::new();
    let mut commit_diffs: BTreeMap<String, Value> = BTreeMap::new();
    let mut blames: BTreeMap<String, Value> = BTreeMap::new();
    for (name, scope) in [("all", Scope::All), ("current", Scope::Current)] {
        let ix = load_history("git", repo.path(), scope).expect("history");
        let rows = ix.window(0, usize::MAX);
        history.insert(
            name.to_string(),
            json!({ "total": ix.len(), "maxWidth": ix.max_width(), "rows": rows }),
        );
        for row in rows {
            if details.contains_key(&row.oid) {
                continue;
            }
            let d = commit_detail("git", repo.path(), &row.oid).expect("detail");
            for f in &d.files {
                let diff = commit_file_diff(
                    "git",
                    repo.path(),
                    &row.oid,
                    &f.path,
                    f.orig_path.as_deref(),
                )
                .expect("commit file diff");
                commit_diffs.insert(
                    format!("{}:{}", row.oid, f.path),
                    serde_json::to_value(diff).unwrap(),
                );
                // The blame of a file that is still there after the commit (a deleted one has none).
                if f.status != 'D' {
                    let b = blame("git", repo.path(), &row.oid, &f.path).expect("blame");
                    blames.insert(
                        format!("{}:{}", row.oid, f.path),
                        serde_json::to_value(b).unwrap(),
                    );
                }
            }
            details.insert(row.oid.clone(), serde_json::to_value(d).unwrap());
        }
    }

    // The files of the working tree and what the preview shows for each.
    let files = list_files("git", repo.path()).expect("files");
    let mut file_contents: BTreeMap<String, Value> = BTreeMap::new();
    for f in files.iter().map(|e| &e.path) {
        let c = read_file(repo.path(), f).expect("file content");
        file_contents.insert(f.clone(), serde_json::to_value(c).unwrap());
    }

    let out = json!({
        "version": version,
        "repo": info,
        "status": st,
        "diffs": diffs,
        "history": history,
        "refs": list_refs("git", repo.path()).expect("refs"),
        "details": details,
        "commitDiffs": commit_diffs,
        "blames": blames,
        "files": files,
        "fileContents": file_contents,
    });
    let text = serde_json::to_string(&out).unwrap();
    match std::env::args().nth(1) {
        Some(path) => fs::write(path, text).expect("write"),
        None => println!("{text}"),
    }
}
