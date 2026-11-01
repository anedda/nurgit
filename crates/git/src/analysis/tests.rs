use super::*;

#[test]
fn generated_files_and_languages_are_told_by_name() {
    for p in [
        "Cargo.lock",
        "web/package-lock.json",
        "a/node_modules/x/y.js",
        "app.min.js",
        "vendor/lib/a.go",
        "x.map",
    ] {
        assert!(is_generated(p), "{p}");
    }
    for p in ["src/main.rs", "docs/vendor.md", "build.rs", "lock.txt"] {
        assert!(!is_generated(p), "{p}");
    }
    assert_eq!(language_of("a/b/Main.TSX"), "TypeScript");
    assert_eq!(language_of("Makefile"), "Other");
    assert_eq!(language_of(".gitignore"), "Other");
    assert_eq!(language_of("README.md"), "Markdown and text");
}

#[test]
fn months_of_a_time_and_between_two_months() {
    assert_eq!(month_of(0), "1970-01");
    assert_eq!(month_of(1_767_225_600), "2026-01"); // 2026-01-01T00:00:00Z
    assert_eq!(
        month_range("2025-11", "2026-02"),
        vec!["2025-11", "2025-12", "2026-01", "2026-02"]
    );
    assert!(month_range("2026-03", "2026-01").is_empty());
}
