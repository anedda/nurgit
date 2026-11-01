use nurgit_testrepo::TestRepo;

use super::*;

/// `n` bytes that do not compress (a fixed pseudo-random sequence), so size and size on disk are close.
fn noise(n: usize, seed: u32) -> Vec<u8> {
    let mut x = seed.wrapping_mul(2_654_435_761).wrapping_add(1);
    (0..n)
        .map(|_| {
            x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (x >> 24) as u8
        })
        .collect()
}

fn by(r: &TestRepo, name: &str, message: &str) {
    r.git(&["add", "-A"]);
    let author = format!("--author={name} <{}@example.invalid>", name.to_lowercase());
    r.git(&["commit", "-q", &author, "-m", message]);
}

fn q(min: u64) -> SizeQuery {
    SizeQuery {
        min_bytes: min,
        ..SizeQuery::default()
    }
}

/// A big file that was deleted, a database with two versions that is still there, and small things.
fn weighty() -> TestRepo {
    let r = TestRepo::empty();
    r.write("small.txt", "hello\n");
    r.write_bytes("assets/promo.bin", &noise(20_000, 1));
    r.write_bytes("data/db.sqlite", &noise(30_000, 2));
    by(&r, "Ada", "add the media and the data");
    r.git(&["rm", "-q", "assets/promo.bin"]);
    r.write_bytes("data/db.sqlite", &noise(40_000, 3));
    by(&r, "Grace", "drop the media, grow the data");
    r
}

#[test]
fn the_biggest_files_with_their_versions_and_who_brought_them() {
    let r = weighty();
    let rep = size_report("git", r.path(), &q(10_000), true).unwrap();
    let names: Vec<&str> = rep.files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(
        names,
        ["data/db.sqlite", "assets/promo.bin"],
        "small.txt is under the limit"
    );
    let db = &rep.files[0];
    assert_eq!((db.size, db.versions, db.in_head), (40_000, 2, true));
    assert!(db.cumulative_disk > db.disk, "both versions are kept");
    assert_eq!(
        db.author.as_deref(),
        Some("Grace"),
        "its biggest version came with the second commit"
    );
    assert_eq!(db.subject.as_deref(), Some("drop the media, grow the data"));
    let promo = &rep.files[1];
    assert_eq!(
        (promo.size, promo.versions, promo.in_head),
        (20_000, 1, false)
    );
    assert_eq!(promo.author.as_deref(), Some("Ada"));
    assert!(promo.commit.as_deref().is_some_and(|c| c.len() == 40));
    // What would go away if the history lost the files that are gone.
    assert_eq!(rep.history_only_bytes, promo.cumulative_disk);
}

#[test]
fn the_weight_by_folder_and_by_quarter() {
    let r = weighty();
    let rep = size_report("git", r.path(), &q(0), true).unwrap();
    let names: Vec<&str> = rep.folders.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(
        names,
        ["data", "assets", "."],
        "heaviest first, the root files as a dot"
    );
    assert_eq!(rep.folders[0].files, 1);
    assert_eq!(rep.folders[0].top_extensions, [".sqlite"]);
    assert_eq!(rep.folders[0].logical, 70_000);
    assert_eq!(rep.total_logical, 70_000 + 20_000 + 6);
    assert_eq!(rep.growth.len(), 1);
    assert_eq!(rep.growth[0].quarter, "2026-Q1");
    assert_eq!(rep.growth[0].cumulative, rep.growth[0].added);
    assert_eq!(
        rep.growth[0].added, rep.total_disk,
        "everything came in that quarter"
    );
    assert!(rep.repo_bytes > 0 && rep.objects > 0);
}

#[test]
fn the_thresholds_count_the_files_over_10_50_and_100_megabytes() {
    let r = TestRepo::empty();
    r.write_bytes("a.bin", &noise(11 * 1024 * 1024, 7));
    by(&r, "Ada", "a big one");
    let rep = size_report("git", r.path(), &q(0), true).unwrap();
    assert_eq!((rep.over_10, rep.over_50, rep.over_100), (1, 0, 0));
}

#[test]
fn what_nothing_reaches_is_counted_apart() {
    let r = weighty();
    let none = size_report("git", r.path(), &q(0), true).unwrap();
    assert_eq!(none.unreachable_objects, 0);
    // A blob that nothing points to.
    std::fs::write(r.path().join("lost.tmp"), noise(5_000, 9)).unwrap();
    r.git(&["hash-object", "-w", "lost.tmp"]);
    let rep = size_report("git", r.path(), &q(0), true).unwrap();
    assert_eq!(rep.unreachable_objects, 1);
    assert!(rep.unreachable_bytes >= 4_000);
}

#[test]
fn the_scope_decides_which_commits_are_looked_at() {
    let r = weighty();
    r.git(&["switch", "-q", "-c", "side"]);
    r.write_bytes("side/only.bin", &noise(15_000, 5));
    by(&r, "Linus", "on the side");
    r.git(&["switch", "-q", "main"]);
    let all = size_report("git", r.path(), &q(10_000), true).unwrap();
    let cur = size_report(
        "git",
        r.path(),
        &SizeQuery {
            scope: SizeScope::Current,
            ..q(10_000)
        },
        true,
    )
    .unwrap();
    assert!(all.files.iter().any(|f| f.path == "side/only.bin"));
    assert!(!cur.files.iter().any(|f| f.path == "side/only.bin"));
}

#[test]
fn a_repository_with_no_commit_has_an_empty_report_and_the_answer_is_kept() {
    let r = TestRepo::empty();
    let rep = size_report("git", r.path(), &q(0), false).unwrap();
    assert!(rep.files.is_empty() && rep.folders.is_empty() && rep.growth.is_empty());
    let r = weighty();
    let first = size_report("git", r.path(), &q(0), false).unwrap();
    let again = size_report("git", r.path(), &q(0), false).unwrap();
    assert_eq!(first, again);
    let kept = std::fs::read_dir(r.path().join(".git").join("nurgit"))
        .unwrap()
        .filter(|e| {
            e.as_ref()
                .unwrap()
                .file_name()
                .to_string_lossy()
                .starts_with("size-")
        })
        .count();
    assert_eq!(kept, 1);
}
