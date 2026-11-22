use nurgit_diff::{Encoding, Eol};
use nurgit_testrepo::TestRepo;

use super::*;
use crate::coded::Coded;

fn head(r: &TestRepo) -> String {
    r.git(&["rev-parse", "HEAD"]).trim().to_string()
}

#[test]
fn the_files_of_a_commit_are_listed_with_their_sizes_and_in_order() {
    let r = TestRepo::empty();
    r.write("README.md", "hello\n");
    r.write("src/main.rs", "fn main() {}\n");
    r.write("src/deep/er/x.txt", "x");
    r.commit_all("one");
    let list = commit_files("git", r.path(), &head(&r)).unwrap();
    let names: Vec<&str> = list.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(names, ["README.md", "src/deep/er/x.txt", "src/main.rs"]);
    assert_eq!(list[0].size, Some(6));
    assert_eq!(list[1].size, Some(1));
    assert!(
        list.iter().all(|f| f.modified.is_none()),
        "a commit has no date for each file"
    );
}

#[test]
fn it_is_the_commit_and_not_the_disk_that_is_listed_and_read() {
    let r = TestRepo::empty();
    r.write("a.txt", "first\n");
    r.write("gone.txt", "will go\n");
    r.commit_all("one");
    let first = head(&r);
    r.write("a.txt", "second, longer\n");
    std::fs::remove_file(r.path().join("gone.txt")).unwrap();
    r.write("new.txt", "new\n");
    r.commit_all("two");
    // The older commit: the old text, and the file that went away is still there.
    let old = commit_files("git", r.path(), &first).unwrap();
    assert_eq!(
        old.iter().map(|f| f.path.as_str()).collect::<Vec<_>>(),
        ["a.txt", "gone.txt"]
    );
    match commit_file("git", r.path(), &first, "a.txt").unwrap() {
        FileContent::Text {
            text,
            bytes,
            encoding,
            eol,
        } => {
            assert_eq!(
                (text.as_str(), bytes, encoding, eol),
                ("first\n", 6, Encoding::Utf8, Eol::Lf)
            );
        }
        other => panic!("{other:?}"),
    }
    // Untracked files and what is changed on the disk now are not in a commit.
    r.write("a.txt", "dirty");
    r.write("untracked.txt", "u");
    let now = commit_files("git", r.path(), &head(&r)).unwrap();
    assert_eq!(
        now.iter().map(|f| f.path.as_str()).collect::<Vec<_>>(),
        ["a.txt", "new.txt"]
    );
    match commit_file("git", r.path(), &head(&r), "a.txt").unwrap() {
        FileContent::Text { text, .. } => assert_eq!(text, "second, longer\n"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn what_is_not_text_a_folder_a_missing_file_and_a_big_file_are_told_apart() {
    let r = TestRepo::empty();
    r.write("dir/in.txt", "in\n");
    r.write_bytes("pic.bin", &[0, 1, 2, 3]);
    r.write_bytes("big.txt", &vec![b'x'; (MAX_PREVIEW_BYTES + 1) as usize]);
    r.commit_all("one");
    let oid = head(&r);
    let read = |path: &str| commit_file("git", r.path(), &oid, path).unwrap();
    assert_eq!(read("pic.bin"), FileContent::Binary { bytes: 4 });
    assert_eq!(
        read("big.txt"),
        FileContent::TooLarge {
            bytes: MAX_PREVIEW_BYTES + 1
        }
    );
    assert_eq!(read("dir"), FileContent::NotAFile, "a folder is not read");
    assert_eq!(read("ghost.txt"), FileContent::Missing);
    assert_eq!(read(""), FileContent::NotAFile);
    assert_eq!(read("sub/"), FileContent::NotAFile);
}

#[test]
fn a_submodule_is_one_entry_that_ends_in_a_slash_and_a_link_is_its_target() {
    let r = TestRepo::empty();
    r.write("a.txt", "a\n");
    r.git(&[
        "update-index",
        "--add",
        "--cacheinfo",
        &format!("160000,{},vendor/lib", "1".repeat(40)),
    ]);
    r.add_to_index_with_mode("link", "a.txt", "120000");
    // Not `commit_all`: `add -A` would stage the deletion of what is in the index and not on the disk.
    r.git(&["add", "a.txt"]);
    r.git(&["commit", "-q", "-m", "one"]);
    let oid = head(&r);
    let list = commit_files("git", r.path(), &oid).unwrap();
    let sub = list
        .iter()
        .find(|f| f.path == "vendor/lib/")
        .expect("the submodule");
    assert_eq!(sub.size, None);
    assert_eq!(
        commit_file("git", r.path(), &oid, "vendor/lib/").unwrap(),
        FileContent::NotAFile
    );
    match commit_file("git", r.path(), &oid, "link").unwrap() {
        FileContent::Text { text, .. } => assert_eq!(text, "a.txt"),
        other => panic!("{other:?}"),
    }
}

#[cfg(target_os = "linux")]
#[test]
fn a_name_that_is_not_utf8_is_listed_and_read_by_its_own_bytes() {
    use std::os::unix::ffi::OsStringExt;
    let r = TestRepo::empty();
    let name = std::ffi::OsString::from_vec(b"caf\xe9.txt".to_vec());
    std::fs::write(r.path().join(&name), "latin\n").unwrap();
    r.commit_all("one");
    let oid = head(&r);
    let list = commit_files("git", r.path(), &oid).unwrap();
    assert_eq!(list.len(), 1);
    match commit_file("git", r.path(), &oid, &list[0].path).unwrap() {
        FileContent::Text { text, .. } => assert_eq!(text, "latin\n"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn only_a_commit_id_is_asked() {
    let r = TestRepo::linear(1);
    for bad in ["HEAD", "--output=/tmp/x", "zz"] {
        assert_eq!(
            commit_files("git", r.path(), bad).unwrap_err().coded().code,
            "err.history.badId"
        );
        assert_eq!(
            commit_file("git", r.path(), bad, "a")
                .unwrap_err()
                .coded()
                .code,
            "err.history.badId"
        );
    }
    // An id that is well made and is not there: git says so.
    assert!(commit_files("git", r.path(), &"0".repeat(40)).is_err());
}
