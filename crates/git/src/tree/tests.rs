use nurgit_testrepo::TestRepo;

use super::*;

fn names(repo: &TestRepo) -> Vec<String> {
    list_files("git", repo.path())
        .unwrap()
        .into_iter()
        .map(|e| e.path)
        .collect()
}

// --- The list ---------------------------------------------------------------------------------------

#[test]
fn it_lists_tracked_and_new_files_in_folders_and_not_the_ignored_ones() {
    let repo = TestRepo::empty();
    repo.write(".gitignore", "*.log\nbuild/\n");
    repo.write("README.md", "hello\n");
    repo.write("src/main.rs", "fn main() {}\n");
    repo.write("src/deep/er/lib.rs", "// lib\n");
    repo.commit_all("first");
    repo.write("notes.txt", "new\n");
    repo.write("debug.log", "ignored\n");
    repo.write("build/out.bin", "ignored\n");
    assert_eq!(
        names(&repo),
        [
            ".gitignore",
            "README.md",
            "notes.txt",
            "src/deep/er/lib.rs",
            "src/main.rs"
        ]
    );
}

#[test]
fn a_tracked_file_deleted_from_the_disk_is_still_listed() {
    let repo = TestRepo::empty();
    repo.write("gone.txt", "x\n");
    repo.write("kept.txt", "y\n");
    repo.commit_all("first");
    std::fs::remove_file(repo.path().join("gone.txt")).unwrap();
    assert_eq!(names(&repo), ["gone.txt", "kept.txt"]);
}

#[test]
fn a_repository_without_commits_lists_the_new_files() {
    let repo = TestRepo::empty();
    repo.write("a.txt", "x\n");
    assert_eq!(names(&repo), ["a.txt"]);
    assert!(names(&TestRepo::empty()).is_empty());
}

#[test]
fn a_file_with_a_conflict_is_listed_once() {
    let repo = TestRepo::empty();
    repo.write("f.txt", "base\n");
    repo.commit_all("base");
    repo.git(&["checkout", "-q", "-b", "other"]);
    repo.write("f.txt", "other\n");
    repo.commit_all("other");
    repo.git(&["checkout", "-q", "-"]);
    repo.write("f.txt", "mine\n");
    repo.commit_all("mine");
    let (ok, _) = repo.git_status(&["merge", "other"]);
    assert!(!ok, "the merge must conflict");
    assert_eq!(names(&repo), ["f.txt"]);
}

#[test]
fn names_with_spaces_and_accents_are_listed_as_they_are() {
    let repo = TestRepo::empty();
    repo.write("dir with space/ünï cödé.txt", "x\n");
    repo.commit_all("odd");
    assert_eq!(names(&repo), ["dir with space/ünï cödé.txt"]);
}

// A name that is not UTF-8 cannot be created on macOS (APFS answers "Illegal byte sequence") or on Windows.
#[cfg(target_os = "linux")]
#[test]
fn a_name_that_is_not_utf8_comes_back_exactly() {
    use std::os::unix::ffi::OsStrExt;
    let repo = TestRepo::empty();
    let raw: &[u8] = b"caf\xe9.txt";
    std::fs::write(repo.path().join(std::ffi::OsStr::from_bytes(raw)), "x\n").unwrap();
    let listed = names(&repo);
    assert_eq!(listed.len(), 1);
    assert_eq!(crate::pathbytes::decode(&listed[0]), raw);
    // and the same string reads the file
    assert!(matches!(
        read_file(repo.path(), &listed[0]).unwrap(),
        FileContent::Text { .. }
    ));
}

// --- The text of one file ---------------------------------------------------------------------------

fn text_of(repo: &TestRepo, rel: &str) -> String {
    match read_file(repo.path(), rel).unwrap() {
        FileContent::Text { text, .. } => text,
        other => panic!("{other:?}"),
    }
}

#[test]
fn it_reads_the_text_of_a_file_with_its_size_encoding_and_line_endings() {
    let repo = TestRepo::empty();
    repo.write("a.txt", "one\ntwo\n");
    match read_file(repo.path(), "a.txt").unwrap() {
        FileContent::Text {
            text,
            bytes,
            encoding,
            eol,
        } => {
            assert_eq!(text, "one\ntwo\n");
            assert_eq!(bytes, 8);
            assert_eq!(encoding, Encoding::Utf8);
            assert_eq!(eol, Eol::Lf);
        }
        other => panic!("{other:?}"),
    }
    repo.write_bytes("w.txt", b"one\r\ntwo\r\n");
    assert!(matches!(
        read_file(repo.path(), "w.txt").unwrap(),
        FileContent::Text { eol: Eol::CrLf, .. }
    ));
}

#[test]
fn it_reads_a_file_in_a_folder_and_one_with_a_odd_name() {
    let repo = TestRepo::empty();
    repo.write("dir with space/ünï.txt", "deep\n");
    assert_eq!(text_of(&repo, "dir with space/ünï.txt"), "deep\n");
}

#[test]
fn an_empty_file_is_empty_text() {
    let repo = TestRepo::empty();
    repo.write("e.txt", "");
    assert_eq!(text_of(&repo, "e.txt"), "");
}

#[test]
fn a_file_with_nul_bytes_is_binary() {
    let repo = TestRepo::empty();
    repo.write_bytes("b.bin", b"abc\0def");
    assert_eq!(
        read_file(repo.path(), "b.bin").unwrap(),
        FileContent::Binary { bytes: 7 }
    );
}

#[test]
fn a_big_file_is_not_read() {
    let repo = TestRepo::empty();
    repo.write("big.txt", &"x".repeat(100));
    assert_eq!(
        read_limited(repo.path(), "big.txt", 50).unwrap(),
        FileContent::TooLarge { bytes: 100 }
    );
    assert!(matches!(
        read_limited(repo.path(), "big.txt", 100).unwrap(),
        FileContent::Text { .. }
    ));
}

#[test]
fn a_missing_file_and_a_folder_are_said_so() {
    let repo = TestRepo::empty();
    repo.write("dir/f.txt", "x\n");
    assert_eq!(
        read_file(repo.path(), "nope.txt").unwrap(),
        FileContent::Missing
    );
    assert_eq!(
        read_file(repo.path(), "dir").unwrap(),
        FileContent::NotAFile
    );
}

#[test]
fn a_path_that_leaves_the_repository_is_refused() {
    let repo = TestRepo::empty();
    repo.write("f.txt", "x\n");
    for bad in ["../x", "dir/../../x", "/etc/passwd", "", "."] {
        assert!(
            matches!(
                read_file(repo.path(), bad),
                Err(GitError::Refused {
                    code: "err.tree.badPath",
                    ..
                })
            ),
            "{bad:?} must be refused"
        );
    }
}

#[cfg(unix)]
#[test]
fn a_link_that_leads_out_of_the_repository_is_not_followed() {
    let repo = TestRepo::empty();
    let outside = tempfile::tempdir().unwrap();
    std::fs::write(outside.path().join("secret.txt"), "secret\n").unwrap();
    std::os::unix::fs::symlink(outside.path().join("secret.txt"), repo.path().join("link"))
        .unwrap();
    assert_eq!(
        read_file(repo.path(), "link").unwrap(),
        FileContent::NotAFile
    );
}

#[cfg(unix)]
#[test]
fn a_link_to_a_file_inside_the_repository_is_read() {
    let repo = TestRepo::empty();
    repo.write("real.txt", "inside\n");
    std::os::unix::fs::symlink("real.txt", repo.path().join("alias")).unwrap();
    assert_eq!(text_of(&repo, "alias"), "inside\n");
}

#[cfg(unix)]
#[test]
fn a_link_that_goes_nowhere_is_missing() {
    let repo = TestRepo::empty();
    std::os::unix::fs::symlink("nothing-here", repo.path().join("dangling")).unwrap();
    assert_eq!(
        read_file(repo.path(), "dangling").unwrap(),
        FileContent::Missing
    );
}

#[test]
fn each_file_has_its_size_and_the_date_it_was_changed() {
    let repo = TestRepo::empty();
    repo.write("a.txt", "12345\n");
    repo.write("dir/b.txt", "");
    repo.commit_all("first");
    std::fs::remove_file(repo.path().join("a.txt")).unwrap();
    let list = list_files("git", repo.path()).unwrap();
    assert_eq!(list[0].path, "a.txt");
    assert_eq!(
        (list[0].size, list[0].modified),
        (None, None),
        "gone from the disk"
    );
    assert_eq!(list[1].path, "dir/b.txt");
    assert_eq!(list[1].size, Some(0));
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    assert!((now - list[1].modified.unwrap()).abs() < 600);
}

// --- Showing a path in the file manager -----------------------------------------------------------------

#[test]
fn a_file_is_shown_itself_and_a_folder_is_opened() {
    let repo = TestRepo::empty();
    repo.write("src/main.rs", "x\n");
    repo.commit_all("first");
    let root = repo.path();
    assert_eq!(
        reveal_target(root, "src/main.rs").unwrap(),
        (root.join("src/main.rs"), false)
    );
    assert_eq!(
        reveal_target(root, "src").unwrap(),
        (root.join("src"), true)
    );
    assert_eq!(
        reveal_target(root, "src/").unwrap(),
        (root.join("src"), true)
    );
}

#[test]
fn a_path_gone_from_the_disk_gives_the_nearest_folder_left() {
    let repo = TestRepo::empty();
    repo.write("a/b/c.txt", "x\n");
    repo.write("top.txt", "y\n");
    repo.commit_all("first");
    let root = repo.path();
    std::fs::remove_dir_all(root.join("a/b")).unwrap();
    std::fs::remove_file(root.join("top.txt")).unwrap();
    assert_eq!(
        reveal_target(root, "a/b/c.txt").unwrap(),
        (root.join("a"), true)
    );
    assert_eq!(
        reveal_target(root, "top.txt").unwrap(),
        (root.to_path_buf(), true)
    );
}

#[test]
fn showing_a_path_that_leaves_the_repository_is_refused() {
    let repo = TestRepo::empty();
    for bad in ["../x", "/etc/passwd", "a/../../x", ""] {
        assert!(reveal_target(repo.path(), bad).is_err(), "{bad}");
    }
}
