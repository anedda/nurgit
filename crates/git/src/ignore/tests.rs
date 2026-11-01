use nurgit_testrepo::TestRepo;

use super::*;
use crate::coded::Coded;

fn gitignore(r: &TestRepo) -> String {
    std::fs::read_to_string(r.path().join(".gitignore")).unwrap_or_default()
}

fn ignored(r: &TestRepo, path: &str) -> bool {
    r.git_status(&["check-ignore", "-q", "--", path]).0
}

#[test]
fn a_file_is_ignored_from_the_root_and_git_agrees() {
    let r = TestRepo::empty();
    r.write("build/out.log", "x\n");
    r.write("out.log", "x\n");
    let added = ignore_add(r.path(), "out.log", IgnoreScope::File).unwrap();
    assert_eq!(added.pattern, "/out.log");
    assert!(added.added);
    assert_eq!(gitignore(&r), "/out.log\n");
    assert!(ignored(&r, "out.log"));
    assert!(!ignored(&r, "build/out.log"), "only the one at the root");
}

#[test]
fn a_file_in_a_folder_is_ignored_with_its_folder() {
    let r = TestRepo::empty();
    r.write("a/b/c.txt", "x\n");
    ignore_add(r.path(), "a/b/c.txt", IgnoreScope::File).unwrap();
    assert_eq!(gitignore(&r), "/a/b/c.txt\n");
    assert!(ignored(&r, "a/b/c.txt"));
}

#[test]
fn an_extension_is_ignored_everywhere() {
    let r = TestRepo::empty();
    r.write("x/one.tmp", "x\n");
    r.write("two.tmp", "x\n");
    r.write("keep.txt", "x\n");
    let added = ignore_add(r.path(), "x/one.tmp", IgnoreScope::Extension).unwrap();
    assert_eq!(added.pattern, "*.tmp");
    assert!(ignored(&r, "x/one.tmp") && ignored(&r, "two.tmp") && !ignored(&r, "keep.txt"));
    for none in [".env", "Makefile", "name.", "dir.d/Makefile"] {
        let e = ignore_add(r.path(), none, IgnoreScope::Extension).unwrap_err();
        assert_eq!(e.coded().code, "err.ignore.noExtension", "{none}");
    }
}

#[test]
fn a_folder_is_ignored_with_everything_in_it() {
    let r = TestRepo::empty();
    r.write("cache/deep/a.bin", "x\n");
    r.write("other/a.bin", "x\n");
    let added = ignore_add(r.path(), "cache/deep/a.bin", IgnoreScope::Folder).unwrap();
    assert_eq!(added.pattern, "/cache/deep/");
    assert!(ignored(&r, "cache/deep/a.bin") && !ignored(&r, "other/a.bin"));
    let e = ignore_add(r.path(), "a.bin", IgnoreScope::Folder).unwrap_err();
    assert_eq!(e.coded().code, "err.ignore.noFolder");
}

#[test]
fn a_line_that_is_there_already_is_not_added_again() {
    let r = TestRepo::empty();
    r.write(".gitignore", "target\n/out.log\n");
    let again = ignore_add(r.path(), "out.log", IgnoreScope::File).unwrap();
    assert!(!again.added);
    assert_eq!(gitignore(&r), "target\n/out.log\n");
}

#[test]
fn the_lines_of_the_file_and_its_endings_are_kept() {
    let r = TestRepo::empty();
    // No line break at the end: the new line must not stick to the last one.
    r.write(".gitignore", "target");
    ignore_add(r.path(), "a.log", IgnoreScope::File).unwrap();
    assert_eq!(gitignore(&r), "target\n/a.log\n");
    // A file with Windows endings gets a Windows ending.
    r.write(".gitignore", "target\r\n");
    ignore_add(r.path(), "b.log", IgnoreScope::File).unwrap();
    assert_eq!(gitignore(&r), "target\r\n/b.log\r\n");
    // And a line of a file with Windows endings is found.
    let again = ignore_add(r.path(), "b.log", IgnoreScope::File).unwrap();
    assert!(!again.added);
}

// Names with `*`, `[` or a trailing space cannot be created on the disk of Windows.
#[cfg(unix)]
#[test]
fn names_with_special_characters_are_ignored_as_they_are() {
    let r = TestRepo::empty();
    r.write("star*.txt", "x\n");
    r.write("starX.txt", "x\n");
    r.write("sp ace.txt", "x\n");
    ignore_add(r.path(), "star*.txt", IgnoreScope::File).unwrap();
    assert_eq!(gitignore(&r), "/star\\*.txt\n");
    assert!(ignored(&r, "star*.txt"));
    assert!(!ignored(&r, "starX.txt"), "no glob");
    ignore_add(r.path(), "sp ace.txt", IgnoreScope::File).unwrap();
    assert!(ignored(&r, "sp ace.txt"));
    r.write("end ", "x\n");
    ignore_add(r.path(), "end ", IgnoreScope::File).unwrap();
    assert!(ignored(&r, "end "));
}

#[test]
fn a_path_that_leaves_the_repository_or_has_a_line_break_is_refused() {
    let r = TestRepo::empty();
    for bad in ["../x", "/etc/passwd", "a/../../x", ""] {
        let e = ignore_add(r.path(), bad, IgnoreScope::File).unwrap_err();
        assert_eq!(e.coded().code, "err.tree.badPath", "{bad}");
    }
    let e = ignore_add(r.path(), "a\nb", IgnoreScope::File).unwrap_err();
    assert_eq!(e.coded().code, "err.ignore.badName");
    assert_eq!(gitignore(&r), "");
}
