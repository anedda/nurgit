use std::collections::HashMap;
use std::io::Write;
use std::process::{Command, Stdio};

use nurgit_testrepo::TestRepo;

use super::*;
use crate::coded::Coded;
use crate::file_diff::FileDiff;

fn load(repo: &TestRepo, scope: Scope) -> HistoryIndex {
    load_history("git", repo.path(), scope).unwrap()
}

fn subjects(ix: &HistoryIndex) -> Vec<String> {
    ix.window(0, usize::MAX)
        .iter()
        .map(|r| r.subject.clone())
        .collect()
}

// --- Rows ---------------------------------------------------------------------------------------

#[test]
fn linear_history_newest_first_in_one_column() {
    let repo = TestRepo::linear(4);
    let ix = load(&repo, Scope::Current);
    assert_eq!(
        subjects(&ix),
        vec!["commit 4", "commit 3", "commit 2", "commit 1"]
    );
    assert_eq!(ix.len(), 4);
    assert_eq!(ix.max_width(), 1);
    let rows = ix.window(0, 10);
    assert!(rows.iter().all(|r| r.graph.node == 0));
    assert_eq!(rows[0].parents, vec![rows[1].oid.clone()]);
    assert!(rows[3].parents.is_empty());
    assert!(!rows[0].author.is_empty());
    assert!(rows[0].time > 0);
}

#[test]
fn a_repository_without_commits_has_an_empty_history() {
    let repo = TestRepo::empty();
    assert!(load(&repo, Scope::Current).is_empty());
    assert!(load(&repo, Scope::All).is_empty());
}

#[test]
fn windows_are_clamped() {
    let repo = TestRepo::linear(5);
    let ix = load(&repo, Scope::Current);
    assert_eq!(ix.window(1, 2).len(), 2);
    assert_eq!(ix.window(4, 10).len(), 1);
    assert_eq!(ix.window(5, 10).len(), 0);
    assert_eq!(ix.window(99, 10).len(), 0);
    assert_eq!(ix.window(0, usize::MAX).len(), 5);
}

#[test]
fn scope_current_or_all() {
    let repo = TestRepo::with_branch();
    repo.git(&["checkout", "-q", "main"]);
    let current = load(&repo, Scope::Current);
    let all = load(&repo, Scope::All);
    assert!(
        all.len() > current.len(),
        "{} vs {}",
        all.len(),
        current.len()
    );
}

#[test]
fn decorations() {
    let repo = TestRepo::linear(3);
    repo.git(&["tag", "v1"]);
    repo.git(&["tag", "-a", "-m", "annotated", "v2"]);
    repo.git(&["branch", "feature/x"]);
    let head = repo.git(&["rev-parse", "HEAD"]).trim().to_string();
    repo.git(&["update-ref", "refs/remotes/origin/main", &head]);
    repo.git(&[
        "symbolic-ref",
        "refs/remotes/origin/HEAD",
        "refs/remotes/origin/main",
    ]);
    let ix = load(&repo, Scope::All);
    let refs = &ix.window(0, 1)[0].refs;
    let find = |n: &str| {
        refs.iter()
            .find(|r| r.name == n)
            .unwrap_or_else(|| panic!("{n} in {refs:?}"))
    };
    assert_eq!(
        (find("main").kind, find("main").current),
        (RefKind::Branch, true)
    );
    assert_eq!(find("feature/x").kind, RefKind::Branch);
    assert!(!find("feature/x").current);
    assert_eq!(find("origin/main").kind, RefKind::Remote);
    assert_eq!(find("v1").kind, RefKind::Tag);
    assert_eq!(find("v2").kind, RefKind::Tag, "an annotated tag shows too");
    assert!(
        !refs.iter().any(|r| r.name == "origin/HEAD"),
        "origin/HEAD is only a pointer"
    );
    assert!(ix.window(1, 1)[0].refs.is_empty());
}

#[test]
fn detached_head_is_labelled() {
    let repo = TestRepo::linear(3);
    repo.git(&["checkout", "-q", "--detach", "HEAD~1"]);
    let ix = load(&repo, Scope::All);
    let labels: Vec<&RefLabel> = ix
        .window(0, 10)
        .iter()
        .flat_map(|r| r.refs.iter())
        .collect();
    assert!(labels.iter().any(|r| r.kind == RefKind::Head));
    // `Current` follows the detached HEAD: two commits.
    assert_eq!(load(&repo, Scope::Current).len(), 2);
}

#[test]
fn stash_and_unusual_refs() {
    let repo = TestRepo::linear(2);
    repo.write("file.txt", "changed\n");
    repo.git(&["config", "user.name", "T"]);
    repo.git(&["config", "user.email", "t@example.invalid"]);
    repo.git(&["stash", "push", "-q"]);
    let ix = load(&repo, Scope::All);
    let kinds: Vec<RefKind> = ix
        .window(0, 20)
        .iter()
        .flat_map(|r| r.refs.iter().map(|l| l.kind))
        .collect();
    assert!(kinds.contains(&RefKind::Stash), "{kinds:?}");
}

// --- Search -------------------------------------------------------------------------------------

#[test]
fn search_by_subject_author_and_id_with_wrap_around() {
    let repo = TestRepo::linear(5); // newest first: commit 5 (row 0) .. commit 1 (row 4)
    let ix = load(&repo, Scope::Current);
    assert_eq!(ix.find("commit 3", None, true), Some(2));
    assert_eq!(
        ix.find("COMMIT 3", None, true),
        Some(2),
        "case does not matter"
    );
    assert_eq!(
        ix.find("commit", Some(2), true),
        Some(3),
        "next match after the current row"
    );
    assert_eq!(
        ix.find("commit", Some(4), true),
        Some(0),
        "wraps around the end"
    );
    assert_eq!(
        ix.find("commit", Some(0), false),
        Some(4),
        "backwards wraps too"
    );
    assert_eq!(ix.find("commit", Some(3), false), Some(2));
    assert_eq!(ix.find("nothing like this", None, true), None);
    assert_eq!(ix.find("  ", None, true), None, "blank query finds nothing");
    let author = ix.window(0, 1)[0].author.clone();
    assert!(ix.find(&author, None, true).is_some());
    let oid = ix.window(3, 1)[0].oid.clone();
    assert_eq!(ix.find(&oid[..8], None, true), Some(3));
    assert_eq!(ix.position(&oid), Some(3));
    assert_eq!(ix.position("0000"), None);
}

// --- Detail of a commit -------------------------------------------------------------------------

fn filter(query: &str, field: SearchField) -> HistoryFilter {
    HistoryFilter {
        query: query.to_string(),
        field,
        ..HistoryFilter::default()
    }
}

#[test]
fn search_in_one_place_only() {
    let repo = TestRepo::empty();
    repo.write("a.txt", "one\n");
    repo.commit_all("mentions Grace in the message");
    repo.git(&[
        "commit",
        "-q",
        "--amend",
        "--no-edit",
        "--author=Ada Lovelace <ada@example.invalid>",
    ]);
    repo.write("a.txt", "two\n");
    repo.commit_all("plain subject");
    repo.git(&[
        "commit",
        "-q",
        "--amend",
        "--no-edit",
        "--author=Grace Hopper <grace@example.invalid>",
    ]);
    let ix = load(&repo, Scope::Current); // row 0: Grace's commit, row 1: Ada's
    let f = |q, field| ix.find_matching(&filter(q, field), None, None, true);
    assert_eq!(f("grace", SearchField::Any), Some(0));
    assert_eq!(f("grace", SearchField::Author), Some(0));
    assert_eq!(f("grace", SearchField::Message), Some(1));
    assert_eq!(f("ada", SearchField::Message), None);
    assert_eq!(f("ada", SearchField::Author), Some(1));
}

#[test]
fn search_limited_to_a_stretch_of_time() {
    let repo = TestRepo::linear(3);
    let ix = load(&repo, Scope::Current);
    let times: Vec<i64> = ix.window(0, 3).iter().map(|r| r.time).collect();
    let mut f = filter("commit", SearchField::Any);
    f.since = Some(times.iter().copied().max().unwrap() + 1000);
    assert_eq!(
        ix.find_matching(&f, None, None, true),
        None,
        "all older than `since`"
    );
    f.since = Some(times.iter().copied().min().unwrap());
    f.until = Some(times.iter().copied().max().unwrap());
    assert!(ix.find_matching(&f, None, None, true).is_some());
    // Only dates, no text: the commits of that stretch.
    let only_dates = HistoryFilter {
        since: f.since,
        until: f.until,
        ..HistoryFilter::default()
    };
    assert!(ix.find_matching(&only_dates, None, None, true).is_some());
}

#[test]
fn content_search_finds_the_commits_that_changed_the_text() {
    let repo = TestRepo::empty();
    repo.git(&["config", "user.name", "T"]);
    repo.git(&["config", "user.email", "t@example.invalid"]);
    repo.write("a.txt", "alpha\n");
    let first = repo.commit_all("first");
    repo.write("a.txt", "alpha\nneedle\n");
    let second = repo.commit_all("adds the needle");
    repo.write("a.txt", "alpha\nneedle\nomega\n");
    repo.commit_all("unrelated");
    repo.write("a.txt", "alpha\nomega\n");
    let fourth = repo.commit_all("removes the needle");
    let oids = content_oids("git", repo.path(), Scope::Current, "needle").unwrap();
    assert_eq!(oids, HashSet::from([second, fourth]));
    assert!(!oids.contains(&first));
    let ix = load(&repo, Scope::Current); // rows: removes(0), unrelated(1), adds(2), first(3)
    let f = filter("needle", SearchField::Content);
    assert_eq!(ix.find_matching(&f, Some(&oids), None, true), Some(0));
    assert_eq!(ix.find_matching(&f, Some(&oids), Some(0), true), Some(2));
    assert!(content_oids("git", repo.path(), Scope::All, "")
        .unwrap()
        .is_empty());
    assert!(content_oids("git", repo.path(), Scope::All, "absent text")
        .unwrap()
        .is_empty());
}

#[test]
fn content_search_on_an_empty_repository_finds_nothing() {
    let repo = TestRepo::empty();
    assert!(content_oids("git", repo.path(), Scope::Current, "x")
        .unwrap()
        .is_empty());
}

#[test]
fn detail_of_a_commit_with_added_modified_deleted_and_renamed_files() {
    let repo = TestRepo::empty();
    repo.write("keep.txt", "one\ntwo\n");
    repo.write("gone.txt", "bye\n");
    repo.write("old-name.txt", "alpha\nbeta\ngamma\ndelta\nepsilon\n");
    repo.commit_all("base");
    repo.write("keep.txt", "one\nTWO\n");
    std::fs::remove_file(repo.path().join("gone.txt")).unwrap();
    repo.write("new.txt", "fresh\n");
    std::fs::rename(
        repo.path().join("old-name.txt"),
        repo.path().join("new-name.txt"),
    )
    .unwrap();
    repo.git(&["add", "-A"]);
    repo.git(&[
        "commit",
        "-q",
        "-m",
        "Subject line\n\nBody paragraph.\n\n- bullet",
    ]);
    let oid = repo.git(&["rev-parse", "HEAD"]).trim().to_string();
    let d = commit_detail("git", repo.path(), &oid).unwrap();
    assert_eq!(d.oid, oid);
    assert_eq!(d.message, "Subject line\n\nBody paragraph.\n\n- bullet");
    assert_eq!(d.parents.len(), 1);
    assert!(!d.author.name.is_empty() && d.author.time > 0 && !d.committer.email.is_empty());
    let by: HashMap<&str, &CommitFile> = d.files.iter().map(|f| (f.path.as_str(), f)).collect();
    assert_eq!(by["keep.txt"].status, 'M');
    assert_eq!(by["gone.txt"].status, 'D');
    assert_eq!(by["new.txt"].status, 'A');
    assert_eq!(by["new-name.txt"].status, 'R');
    assert_eq!(
        by["new-name.txt"].orig_path.as_deref(),
        Some("old-name.txt")
    );
    assert_eq!(d.files.len(), 4);
}

#[test]
fn the_files_of_a_commit_have_their_lines_added_and_removed() {
    let repo = TestRepo::empty();
    repo.write("keep.txt", "one\ntwo\nthree\n");
    repo.write("gone.txt", "a\nb\n");
    repo.write("old-name.txt", "1\n2\n3\n4\n5\n6\n7\n8\n");
    repo.write("caffè è.txt", "x\n");
    std::fs::write(repo.path().join("pic.bin"), [0u8, 1, 2]).unwrap();
    repo.commit_all("base");
    repo.write("keep.txt", "one\nTWO\nthree\nfour\nfive\n");
    std::fs::remove_file(repo.path().join("gone.txt")).unwrap();
    std::fs::rename(
        repo.path().join("old-name.txt"),
        repo.path().join("new-name.txt"),
    )
    .unwrap();
    repo.write("new-name.txt", "1\n2\n3\n4\n5\n6\n7\n8\nnine\n");
    repo.write("caffè è.txt", "x\ny\n");
    repo.write("added.txt", "p\nq\nr\n");
    std::fs::write(repo.path().join("pic.bin"), [0u8, 9, 9, 9]).unwrap();
    repo.commit_all("change");
    let oid = repo.git(&["rev-parse", "HEAD"]).trim().to_string();
    let d = commit_detail("git", repo.path(), &oid).unwrap();
    let by: HashMap<&str, &CommitFile> = d.files.iter().map(|f| (f.path.as_str(), f)).collect();
    let counts = |name: &str| (by[name].additions, by[name].deletions);
    assert_eq!(counts("keep.txt"), (Some(3), Some(1)));
    assert_eq!(counts("gone.txt"), (Some(0), Some(2)));
    assert_eq!(counts("added.txt"), (Some(3), Some(0)));
    assert_eq!(counts("new-name.txt"), (Some(1), Some(0)));
    assert_eq!(counts("caffè è.txt"), (Some(1), Some(0)));
    assert_eq!(counts("pic.bin"), (None, None));
}

#[test]
fn detail_of_the_root_commit_lists_everything_as_added() {
    let repo = TestRepo::linear(2);
    let root = repo
        .git(&["rev-list", "--max-parents=0", "HEAD"])
        .trim()
        .to_string();
    let d = commit_detail("git", repo.path(), &root).unwrap();
    assert!(d.parents.is_empty());
    assert_eq!(d.files.len(), 1);
    assert_eq!(d.files[0].status, 'A');
}

#[test]
fn a_merge_is_compared_with_its_first_parent() {
    let repo = TestRepo::empty();
    repo.write("base.txt", "base\n");
    repo.commit_all("base");
    repo.git(&["checkout", "-q", "-b", "side"]);
    repo.write("side.txt", "side\n");
    repo.commit_all("side");
    repo.git(&["checkout", "-q", "main"]);
    repo.write("main.txt", "main\n");
    repo.commit_all("main");
    repo.git(&["merge", "-q", "--no-ff", "-m", "merge side", "side"]);
    let oid = repo.git(&["rev-parse", "HEAD"]).trim().to_string();
    let d = commit_detail("git", repo.path(), &oid).unwrap();
    assert_eq!(d.parents.len(), 2);
    let names: Vec<&str> = d.files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(names, vec!["side.txt"], "what the merge brought into main");
}

#[test]
fn only_hexadecimal_ids_reach_git() {
    let repo = TestRepo::linear(1);
    for bad in [
        "--output=/tmp/x",
        "HEAD",
        "-p",
        "abc",
        "zzzz",
        "",
        "a b c d",
    ] {
        let e = commit_detail("git", repo.path(), bad).unwrap_err();
        assert_eq!(e.coded().code, "err.history.badId", "{bad:?}");
        let e = commit_file_diff("git", repo.path(), bad, "file.txt", None).unwrap_err();
        assert_eq!(e.coded().code, "err.history.badId", "{bad:?}");
    }
}

#[test]
fn an_unknown_id_is_an_error_not_a_panic() {
    let repo = TestRepo::linear(1);
    assert!(commit_detail("git", repo.path(), "deadbeefdeadbeef").is_err());
}

// --- Diff of a file in a commit -----------------------------------------------------------------

fn text_rows(d: FileDiff) -> Vec<nurgit_diff::Row> {
    match d {
        FileDiff::Text { rows, .. } => rows,
        other => panic!("{other:?}"),
    }
}

#[test]
fn file_diff_in_a_commit() {
    let repo = TestRepo::empty();
    repo.write("a.txt", "one\ntwo\nthree\n");
    repo.write("r-old.txt", "1\n2\n3\n4\n5\n6\n");
    repo.write("gone.txt", "x\ny\n");
    repo.commit_all("base");
    repo.write("a.txt", "one\nTWO\nthree\nfour\n");
    repo.write("added.txt", "new\n");
    std::fs::remove_file(repo.path().join("gone.txt")).unwrap();
    std::fs::rename(repo.path().join("r-old.txt"), repo.path().join("r-new.txt")).unwrap();
    repo.write("r-new.txt", "1\n2\n3\n4\n5\nsix\n");
    repo.commit_all("change");
    let oid = repo.git(&["rev-parse", "HEAD"]).trim().to_string();
    let modified = text_rows(commit_file_diff("git", repo.path(), &oid, "a.txt", None).unwrap());
    assert_eq!(
        modified
            .iter()
            .filter(|r| r.kind != nurgit_diff::RowKind::Equal)
            .count(),
        2
    );
    let added = text_rows(commit_file_diff("git", repo.path(), &oid, "added.txt", None).unwrap());
    assert_eq!(added.len(), 1);
    assert_eq!(added[0].kind, nurgit_diff::RowKind::RightOnly);
    let gone = text_rows(commit_file_diff("git", repo.path(), &oid, "gone.txt", None).unwrap());
    assert!(gone
        .iter()
        .all(|r| r.kind == nurgit_diff::RowKind::LeftOnly));
    let renamed = text_rows(
        commit_file_diff("git", repo.path(), &oid, "r-new.txt", Some("r-old.txt")).unwrap(),
    );
    assert_eq!(
        renamed
            .iter()
            .filter(|r| r.kind != nurgit_diff::RowKind::Equal)
            .count(),
        1
    );
}

#[test]
fn file_diff_in_the_root_commit_and_of_binary_files() {
    let repo = TestRepo::empty();
    repo.write("a.txt", "hello\n");
    repo.write_bytes("b.bin", &[0, 1, 2, 3]);
    repo.commit_all("root");
    let oid = repo.git(&["rev-parse", "HEAD"]).trim().to_string();
    let rows = text_rows(commit_file_diff("git", repo.path(), &oid, "a.txt", None).unwrap());
    assert_eq!(rows.len(), 1);
    assert_eq!(
        commit_file_diff("git", repo.path(), &oid, "b.bin", None).unwrap(),
        FileDiff::Binary
    );
}

// --- The graph against `git log --graph` -------------------------------------------------------

/// Builds a repository whose commit `i` has the parents `dag[i]` (all smaller than `i`), with `git fast-import`.
/// The commits nobody has as a parent get a branch (`tip<i>`), so that `--all` reaches every commit.
fn import_dag(repo: &TestRepo, dag: &[Vec<usize>]) {
    let mut has_child = vec![false; dag.len()];
    for ps in dag {
        for &p in ps {
            has_child[p] = true;
        }
    }
    let mut stream = Vec::new();
    for (i, ps) in dag.iter().enumerate() {
        let name = if has_child[i] {
            format!("refs/tmp/c{i}")
        } else {
            format!("refs/heads/tip{i}")
        };
        let msg = format!("c{i}");
        let when = 1_000_000_000 + i as u64 * 60;
        writeln!(stream, "commit {name}").unwrap();
        writeln!(stream, "mark :{}", i + 1).unwrap();
        writeln!(stream, "author T <t@example.invalid> {when} +0000").unwrap();
        writeln!(stream, "committer T <t@example.invalid> {when} +0000").unwrap();
        writeln!(stream, "data {}", msg.len()).unwrap();
        writeln!(stream, "{msg}").unwrap();
        if let Some(&p0) = ps.first() {
            writeln!(stream, "from :{}", p0 + 1).unwrap();
        }
        for &p in ps.iter().skip(1) {
            writeln!(stream, "merge :{}", p + 1).unwrap();
        }
        writeln!(stream).unwrap();
    }
    let mut child = Command::new("git")
        .args(["fast-import", "--quiet", "--force"])
        .current_dir(repo.path())
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(&stream).unwrap();
    assert!(child.wait().unwrap().success());
    let refs = repo.git(&["for-each-ref", "--format=delete %(refname)", "refs/tmp"]);
    let mut up = Command::new("git")
        .args(["update-ref", "--stdin"])
        .current_dir(repo.path())
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    up.stdin.take().unwrap().write_all(refs.as_bytes()).unwrap();
    assert!(up.wait().unwrap().success());
}

/// The column of every commit in `git log --graph`: where the `*` is, divided by two.
fn git_columns(repo: &TestRepo) -> HashMap<String, u16> {
    // Recent git indents the "visual roots" of the graph (`log.graphIndent`); the classic columns are the ones we draw.
    // Older versions ignore the setting.
    let out = repo.git(&[
        "-c",
        "log.graphIndent=false",
        "log",
        "--graph",
        "--all",
        "--topo-order",
        "--format=%H",
    ]);
    out.lines()
        .filter(|l| l.contains('*'))
        .map(|l| {
            let col = l.find('*').unwrap() / 2;
            let oid = l.split_whitespace().last().unwrap().to_string();
            (oid, col as u16)
        })
        .collect()
}

fn assert_same_columns_as_git(repo: &TestRepo) {
    let ix = load(repo, Scope::All);
    let git = git_columns(repo);
    assert_eq!(git.len(), ix.len());
    let mut wrong = Vec::new();
    for (i, r) in ix.window(0, usize::MAX).iter().enumerate() {
        if git[&r.oid] != r.graph.node {
            wrong.push((i, r.subject.clone(), git[&r.oid], r.graph.node));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} of {} rows differ (row, subject, git, ours): {:?}",
        wrong.len(),
        ix.len(),
        &wrong[..wrong.len().min(8)]
    );
}

#[test]
fn graph_of_branches_merges_and_an_octopus_matches_git() {
    // 0 root; 1,2,3 on top of it; 4 merges 1 and 2; 5 octopus of 4, 3, 2; 6 on 5; 7 a second root; 8 merges 6 and 7.
    let dag: Vec<Vec<usize>> = vec![
        vec![],
        vec![0],
        vec![0],
        vec![0],
        vec![1, 2],
        vec![4, 3, 2],
        vec![5],
        vec![],
        vec![6, 7],
    ];
    let repo = TestRepo::empty();
    import_dag(&repo, &dag);
    assert_same_columns_as_git(&repo);
}

/// A repeatable pseudo-random sequence (no dependency on a random-number crate).
struct Lcg(u64);
impl Lcg {
    fn next(&mut self, bound: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 33) as usize) % bound.max(1)
    }
}

fn random_dag(seed: u64, n: usize) -> Vec<Vec<usize>> {
    let mut rng = Lcg(seed);
    let mut dag: Vec<Vec<usize>> = vec![vec![]];
    for i in 1..n {
        let mut ps = Vec::new();
        if rng.next(40) == 0 {
            dag.push(ps); // another root
            continue;
        }
        let window = i.min(10);
        ps.push(i - 1 - rng.next(window));
        while rng.next(100) < 28 && ps.len() < 4 {
            let p = i - 1 - rng.next(i.min(25));
            if !ps.contains(&p) {
                ps.push(p);
            }
        }
        dag.push(ps);
    }
    dag
}

#[test]
fn graph_of_random_histories_matches_git() {
    for seed in 1..=6u64 {
        let repo = TestRepo::empty();
        let dag = random_dag(seed, 150);
        import_dag(&repo, &dag);
        assert_same_columns_as_git(&repo);
    }
}

#[test]
fn every_line_of_the_graph_ends_where_the_next_row_starts() {
    // The segments of a row end at columns (bottom) that the next row has at its top.
    let repo = TestRepo::empty();
    import_dag(&repo, &random_dag(42, 200));
    let ix = load(&repo, Scope::All);
    let rows = ix.window(0, usize::MAX);
    for pair in rows.windows(2) {
        let mut bottoms: Vec<u16> = pair[0]
            .graph
            .segments
            .iter()
            .filter_map(|s| s.bottom)
            .collect();
        let mut tops: Vec<u16> = pair[1]
            .graph
            .segments
            .iter()
            .filter_map(|s| s.top)
            .collect();
        bottoms.sort_unstable();
        bottoms.dedup();
        tops.sort_unstable();
        tops.dedup();
        // Every line that leaves a row is picked up by the next one (a new tip's column appears only on its own row).
        assert!(
            bottoms.iter().all(|b| tops.contains(b)),
            "{} -> {}: {bottoms:?} vs {tops:?}",
            pair[0].subject,
            pair[1].subject
        );
    }
}

// --- Size ---------------------------------------------------------------------------------------

/// `cargo test -p nurgit-git --release -- --ignored history_of_100000 --nocapture`
#[test]
#[ignore = "slow: builds a repository of 100 000 commits"]
fn history_of_100000_commits_loads_and_scrolls_fast() {
    use std::time::Instant;
    let mut rng = Lcg(7);
    let n = 100_000;
    let mut dag: Vec<Vec<usize>> = vec![vec![]];
    for i in 1..n {
        let mut ps = vec![i - 1 - rng.next(i.min(6))];
        if rng.next(100) < 12 {
            let p = i - 1 - rng.next(i.min(30));
            if !ps.contains(&p) {
                ps.push(p);
            }
        }
        dag.push(ps);
    }
    let repo = TestRepo::empty();
    let t = Instant::now();
    import_dag(&repo, &dag);
    println!("built {n} commits in {:?}", t.elapsed());
    let t = Instant::now();
    let ix = load(&repo, Scope::All);
    let load_time = t.elapsed();
    println!(
        "loaded {} commits, graph width {}, in {:?}",
        ix.len(),
        ix.max_width(),
        load_time
    );
    assert_eq!(ix.len(), n);
    let t = Instant::now();
    for k in 0..200 {
        assert_eq!(ix.window(k * 400, 100).len(), 100);
    }
    let windows = t.elapsed();
    let t = Instant::now();
    let found = ix.find("c99999", None, true);
    let search = t.elapsed();
    println!("200 windows in {windows:?}; one search in {search:?} (found {found:?})");
    assert!(load_time.as_secs() < 10, "loading took {load_time:?}");
    assert!(windows.as_millis() < 50);
    assert!(search.as_millis() < 500);
}
