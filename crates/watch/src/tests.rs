use super::*;
use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Instant;

fn root() -> &'static Path {
    Path::new("/r")
}

#[test]
fn working_tree_files_count() {
    assert!(is_relevant(root(), Path::new("/r/src/main.rs")));
    assert!(is_relevant(root(), Path::new("/r/.gitignore")));
    assert!(is_relevant(root(), Path::new("/r/dir/.github/ci.yml")));
}

#[test]
fn outside_root_does_not() {
    assert!(!is_relevant(root(), Path::new("/other/file")));
}

#[test]
fn git_dir_only_what_changes_the_state() {
    for yes in [
        "HEAD",
        "index",
        "packed-refs",
        "MERGE_HEAD",
        "refs/heads/main",
        "refs/tags/v1",
        "modules/libs/one/HEAD",
        "modules/libs/one/refs/heads/main",
    ] {
        assert!(
            is_relevant(root(), &Path::new("/r/.git").join(yes)),
            "{yes}"
        );
    }
    for no in [
        "objects/ab/cdef",
        "logs/HEAD",
        "config",
        "index.lock",
        "refs/heads/main.lock",
        "hooks/pre-commit",
        "COMMIT_EDITMSG",
        "modules/libs/one/objects/ab/cdef",
        "modules/libs/one/index.lock",
    ] {
        assert!(!is_relevant(root(), &Path::new("/r/.git").join(no)), "{no}");
    }
    assert!(!is_relevant(root(), Path::new("/r/.git")));
}

#[test]
fn lock_files_anywhere_are_noise() {
    assert!(!is_relevant(root(), Path::new("/r/yarn.lock")));
}

#[test]
fn a_directory_called_git_in_a_subfolder_is_still_git_internals() {
    // A nested repository's `.git`: not ours to watch.
    assert!(!is_relevant(
        root(),
        Path::new("/r/vendor/lib/.git/objects/x")
    ));
}

fn counter() -> (Arc<AtomicUsize>, impl Fn() + Send + 'static) {
    let n = Arc::new(AtomicUsize::new(0));
    let n2 = n.clone();
    (n, move || {
        n2.fetch_add(1, Ordering::SeqCst);
    })
}

fn wait_for(n: &AtomicUsize, at_least: usize, secs: u64) -> bool {
    let end = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < end {
        if n.load(Ordering::SeqCst) >= at_least {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

#[test]
fn a_burst_of_writes_gives_one_callback() {
    let dir = tempfile::tempdir().unwrap();
    let (n, cb) = counter();
    let w = RepoWatcher::start(dir.path(), Duration::from_millis(300), cb).unwrap();
    for i in 0..30 {
        fs::write(dir.path().join(format!("f{i}.txt")), "x").unwrap();
    }
    assert!(wait_for(&n, 1, 5), "no callback");
    std::thread::sleep(Duration::from_millis(800));
    assert_eq!(n.load(Ordering::SeqCst), 1);
    drop(w);
}

#[test]
fn changes_in_git_noise_do_not_call_back() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join(".git/objects")).unwrap();
    let (n, cb) = counter();
    let w = RepoWatcher::start(dir.path(), Duration::from_millis(200), cb).unwrap();
    fs::write(dir.path().join(".git/objects/ab"), "x").unwrap();
    fs::write(dir.path().join(".git/index.lock"), "x").unwrap();
    std::thread::sleep(Duration::from_millis(900));
    assert_eq!(n.load(Ordering::SeqCst), 0);
    // ...but the index counts.
    fs::write(dir.path().join(".git/index"), "x").unwrap();
    assert!(wait_for(&n, 1, 5), "index change not seen");
    drop(w);
}

#[test]
fn changes_in_subfolders_are_seen() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join("a/b")).unwrap();
    let (n, cb) = counter();
    let w = RepoWatcher::start(dir.path(), Duration::from_millis(200), cb).unwrap();
    fs::write(dir.path().join("a/b/deep.txt"), "x").unwrap();
    assert!(wait_for(&n, 1, 5));
    drop(w);
}

#[test]
fn dropping_stops_the_callbacks_and_does_not_hang() {
    let dir = tempfile::tempdir().unwrap();
    let (n, cb) = counter();
    let w = RepoWatcher::start(dir.path(), Duration::from_millis(100), cb).unwrap();
    drop(w);
    fs::write(dir.path().join("late.txt"), "x").unwrap();
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(n.load(Ordering::SeqCst), 0);
}

#[test]
fn a_missing_folder_is_an_error() {
    assert!(RepoWatcher::start(
        Path::new("/definitely/not/here"),
        Duration::from_millis(10),
        || {}
    )
    .is_err());
}

#[test]
fn real_git_staging_is_seen_but_status_is_not() {
    let repo = nurgit_testrepo::TestRepo::linear(2);
    let (n, cb) = counter();
    let w = RepoWatcher::start(repo.path(), Duration::from_millis(300), cb).unwrap();
    // The creation of the repository may still be reported (macOS delivers events late): let it settle, and count from here.
    std::thread::sleep(Duration::from_millis(1500));
    let settled = n.load(Ordering::SeqCst);
    // Our own reading must stay invisible (otherwise refresh would call itself forever).
    for _ in 0..3 {
        nurgit_git::status("git", repo.path(), None).unwrap();
    }
    std::thread::sleep(Duration::from_millis(900));
    assert_eq!(n.load(Ordering::SeqCst), settled, "status woke the watcher");
    // An external `git add` changes only the index.
    fs::write(repo.path().join("new.txt"), "x").unwrap();
    assert!(wait_for(&n, settled + 1, 5));
    let before = n.load(Ordering::SeqCst);
    std::thread::sleep(Duration::from_millis(700));
    repo.git(&["add", "new.txt"]);
    assert!(wait_for(&n, before + 1, 5), "git add not seen");
    drop(w);
}

#[test]
fn the_folder_of_git_of_a_submodule_is_watched_though_it_is_elsewhere() {
    let dir = tempfile::tempdir().unwrap();
    let (work, git) = (dir.path().join("work"), dir.path().join("modules/one"));
    fs::create_dir_all(&work).unwrap();
    fs::create_dir_all(git.join("objects")).unwrap();
    fs::write(work.join(".git"), "gitdir: ../modules/one\n").unwrap();
    let (n, cb) = counter();
    let w = RepoWatcher::start(&work, Duration::from_millis(200), cb).unwrap();
    std::thread::sleep(Duration::from_millis(1500));
    let settled = n.load(Ordering::SeqCst);
    fs::write(git.join("objects/ab"), "x").unwrap();
    std::thread::sleep(Duration::from_millis(700));
    assert_eq!(n.load(Ordering::SeqCst), settled);
    fs::write(git.join("HEAD"), "ref: refs/heads/main\n").unwrap();
    assert!(
        wait_for(&n, settled + 1, 5),
        "HEAD of the submodule not seen"
    );
    drop(w);
}
