use nurgit_testrepo::TestRepo;

use super::*;

fn lines_of(b: &Blame) -> Vec<(u32, String, &str)> {
    b.lines
        .iter()
        .map(|l| {
            (
                l.number,
                b.commits[l.commit].summary.clone(),
                l.text.as_str(),
            )
        })
        .collect()
}

// --- The parser, on text written by hand ------------------------------------------------------------

const A: &str = "1111111111111111111111111111111111111111";
const B: &str = "2222222222222222222222222222222222222222";

#[test]
fn parser_reads_headers_facts_and_text() {
    let text = format!(
        "{A} 1 1 2\nauthor Ada Lovelace\nauthor-mail <ada@example.org>\nauthor-time 1700000000\nauthor-tz +0100\nsummary First\nboundary\nfilename f.txt\n\tone\n{A} 2 2\n\ttwo\n{B} 1 3 1\nauthor Bob\nauthor-mail <bob@example.org>\nauthor-time 1700000100\nsummary Second\nfilename f.txt\n\tthree\n"
    );
    let b = parse_porcelain(text.as_bytes(), 100).unwrap();
    assert_eq!(b.commits.len(), 2);
    assert_eq!(b.commits[0].oid, A);
    assert_eq!(b.commits[0].author, "Ada Lovelace");
    assert_eq!(b.commits[0].email, "ada@example.org");
    assert_eq!(b.commits[0].time, 1_700_000_000);
    assert_eq!(b.commits[0].summary, "First");
    assert!(b.commits[0].boundary);
    assert!(!b.commits[1].boundary);
    assert_eq!(
        b.lines.iter().map(|l| l.number).collect::<Vec<_>>(),
        [1, 2, 3]
    );
    assert_eq!(
        b.lines.iter().map(|l| l.commit).collect::<Vec<_>>(),
        [0, 0, 1]
    );
    assert_eq!(
        b.lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(),
        ["one", "two", "three"]
    );
    assert!(!b.truncated);
}

#[test]
fn parser_keeps_tabs_inside_the_text_and_drops_the_carriage_return() {
    let text = format!("{A} 1 1 2\nauthor X\nsummary S\n\ta\tb\r\n{A} 2 2\n\t\tindented\n");
    let b = parse_porcelain(text.as_bytes(), 100).unwrap();
    assert_eq!(b.lines[0].text, "a\tb");
    assert_eq!(b.lines[1].text, "\tindented");
}

#[test]
fn parser_does_not_take_a_line_of_text_for_a_header() {
    // The text of a line that looks like a header is still text: it follows a tab.
    let text = format!("{A} 1 1 1\nauthor X\nsummary S\n\t{B} 9 9 9\n");
    let b = parse_porcelain(text.as_bytes(), 100).unwrap();
    assert_eq!(b.commits.len(), 1);
    assert_eq!(b.lines[0].text, format!("{B} 9 9 9"));
}

#[test]
fn parser_stops_at_the_limit_and_says_so() {
    let mut text = String::new();
    for n in 1..=5 {
        text.push_str(&format!("{A} {n} {n}\nauthor X\nsummary S\n\tline {n}\n"));
    }
    let b = parse_porcelain(text.as_bytes(), 3).unwrap();
    assert_eq!(b.lines.len(), 3);
    assert!(b.truncated);
    let all = parse_porcelain(text.as_bytes(), 5).unwrap();
    assert_eq!(all.lines.len(), 5);
    assert!(!all.truncated);
}

#[test]
fn parser_refuses_text_that_has_a_nul_byte() {
    let mut text = format!("{A} 1 1 1\nauthor X\nsummary S\n\t").into_bytes();
    text.extend_from_slice(b"bin\0ary\n");
    match parse_porcelain(&text, 100) {
        Err(GitError::Refused { code, .. }) => assert_eq!(code, "err.blame.binary"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn parser_complains_about_text_with_no_header() {
    assert!(matches!(
        parse_porcelain(b"\tlost\n", 100),
        Err(GitError::UnexpectedOutput { .. })
    ));
}

#[test]
fn parser_of_nothing_is_an_empty_blame() {
    let b = parse_porcelain(b"", 100).unwrap();
    assert!(b.lines.is_empty() && b.commits.is_empty() && !b.truncated);
}

// --- git, on real repositories ----------------------------------------------------------------------

#[test]
fn each_line_comes_from_the_commit_that_last_changed_it() {
    let repo = TestRepo::empty();
    repo.write("f.txt", "a\nb\nc\n");
    repo.commit_all("first");
    repo.write("f.txt", "a\nB\nc\n");
    let second = repo.commit_all("second");
    let b = blame("git", repo.path(), &second, "f.txt").unwrap();
    assert_eq!(
        lines_of(&b),
        [
            (1, "first".to_string(), "a"),
            (2, "second".to_string(), "B"),
            (3, "first".to_string(), "c")
        ]
    );
    assert_eq!(b.commits.len(), 2);
    assert_eq!(b.commits[1].oid, second);
    assert!(b.commits[0].boundary, "the first commit is the boundary");
    assert!(!b.commits[1].boundary);
    assert!(!b.commits[0].author.is_empty());
    assert!(b.commits[0].email.contains('@'));
    assert!(b.commits[0].time > 0);
}

#[test]
fn it_is_the_file_as_it_was_at_the_commit_asked_for() {
    let repo = TestRepo::empty();
    repo.write("f.txt", "one\ntwo\n");
    let first = repo.commit_all("first");
    repo.write("f.txt", "one\ntwo\nthree\n");
    repo.commit_all("second");
    let old = blame("git", repo.path(), &first, "f.txt").unwrap();
    assert_eq!(old.lines.len(), 2);
    assert!(old
        .lines
        .iter()
        .all(|l| old.commits[l.commit].summary == "first"));
}

#[test]
fn a_renamed_file_is_followed_back_through_its_history() {
    let repo = TestRepo::empty();
    repo.write("old.txt", "keep\nkeep too\n");
    repo.commit_all("created");
    repo.git(&["mv", "old.txt", "new.txt"]);
    let renamed = repo.commit_all("renamed");
    let b = blame("git", repo.path(), &renamed, "new.txt").unwrap();
    assert!(b
        .lines
        .iter()
        .all(|l| b.commits[l.commit].summary == "created"));
}

#[test]
fn names_with_spaces_and_accents_work() {
    let repo = TestRepo::empty();
    repo.write("dir with space/ünï cödé.txt", "x\n");
    let c = repo.commit_all("odd name");
    let b = blame("git", repo.path(), &c, "dir with space/ünï cödé.txt").unwrap();
    assert_eq!(b.lines.len(), 1);
}

#[test]
fn a_name_that_looks_like_a_pathspec_is_taken_literally() {
    let repo = TestRepo::empty();
    // Straight into the index: a name with `*` cannot be created on the disk of Windows.
    repo.add_to_index("a*.txt", "star\n");
    repo.add_to_index("ab.txt", "plain\n");
    repo.git(&["commit", "-q", "-m", "globs"]);
    let c = repo.git(&["rev-parse", "HEAD"]).trim().to_string();
    let b = blame("git", repo.path(), &c, "a*.txt").unwrap();
    assert_eq!(b.lines.len(), 1);
    assert_eq!(b.lines[0].text, "star");
}

#[test]
fn crlf_lines_come_without_the_carriage_return() {
    let repo = TestRepo::empty();
    repo.git(&["config", "core.autocrlf", "false"]);
    repo.write_bytes("w.txt", b"one\r\ntwo\r\n");
    let c = repo.commit_all("windows");
    let b = blame("git", repo.path(), &c, "w.txt").unwrap();
    assert_eq!(
        b.lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(),
        ["one", "two"]
    );
}

#[test]
fn an_empty_file_has_no_lines() {
    let repo = TestRepo::empty();
    repo.write("e.txt", "");
    let c = repo.commit_all("empty");
    let b = blame("git", repo.path(), &c, "e.txt").unwrap();
    assert!(b.lines.is_empty());
}

#[test]
fn a_path_that_is_not_in_the_commit_is_refused_with_a_code() {
    let repo = TestRepo::empty();
    repo.write("f.txt", "x\n");
    let c = repo.commit_all("first");
    match blame("git", repo.path(), &c, "nope.txt") {
        Err(GitError::Refused { code, detail }) => {
            assert_eq!(code, "err.blame.noFile");
            assert_eq!(detail, "nope.txt");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_binary_file_is_refused_with_a_code() {
    let repo = TestRepo::empty();
    repo.write_bytes("b.bin", b"abc\0def\nghi\n");
    let c = repo.commit_all("binary");
    match blame("git", repo.path(), &c, "b.bin") {
        Err(GitError::Refused { code, .. }) => assert_eq!(code, "err.blame.binary"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn something_that_is_not_a_commit_id_never_reaches_git() {
    let repo = TestRepo::empty();
    repo.write("f.txt", "x\n");
    repo.commit_all("first");
    assert!(matches!(
        blame("git", repo.path(), "--output=/tmp/x", "f.txt"),
        Err(GitError::Refused {
            code: "err.history.badId",
            ..
        })
    ));
}

#[test]
fn a_long_file_is_cut_at_the_limit() {
    let repo = TestRepo::empty();
    repo.write("long.txt", &"line\n".repeat(10));
    let c = repo.commit_all("long");
    let b = blame_limited("git", repo.path(), &c, "long.txt", 4).unwrap();
    assert_eq!(b.lines.len(), 4);
    assert!(b.truncated);
}
