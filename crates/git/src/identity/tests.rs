use super::*;

/// A global configuration of its own, so that the tests do not touch the one of the person who runs them.
struct Home {
    _dir: tempfile::TempDir,
    env: Vec<(String, String)>,
}

fn home() -> Home {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("gitconfig");
    let env = vec![
        ("GIT_CONFIG_GLOBAL".to_string(), file.display().to_string()),
        ("GIT_CONFIG_NOSYSTEM".to_string(), "1".to_string()),
    ];
    Home { _dir: dir, env }
}

fn id(name: &str, email: &str) -> Identity {
    Identity {
        name: Some(name.to_string()),
        email: Some(email.to_string()),
    }
}

#[test]
fn nothing_is_set_in_a_new_configuration() {
    let h = home();
    assert_eq!(read_with("git", &h.env).unwrap(), Identity::default());
}

#[test]
fn what_is_saved_is_read_back_and_git_uses_it() {
    let h = home();
    write_with("git", &id("Ada Lovelace", "ada@example.com"), &h.env).unwrap();
    assert_eq!(
        read_with("git", &h.env).unwrap(),
        id("Ada Lovelace", "ada@example.com")
    );
    let out = run_git_with("git", None, &["config", "--global", "--list"], None, &h.env).unwrap();
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    assert!(text.contains("user.name=Ada Lovelace") && text.contains("user.email=ada@example.com"));
}

#[test]
fn the_blanks_around_the_fields_are_dropped() {
    let h = home();
    write_with("git", &id("  Ada  ", " ada@example.com "), &h.env).unwrap();
    assert_eq!(
        read_with("git", &h.env).unwrap(),
        id("Ada", "ada@example.com")
    );
}

#[test]
fn an_empty_field_removes_the_setting_and_removing_what_is_not_there_is_fine() {
    let h = home();
    write_with("git", &id("Ada", "ada@example.com"), &h.env).unwrap();
    write_with(
        "git",
        &Identity {
            name: Some("  ".into()),
            email: Some("ada@example.com".into()),
        },
        &h.env,
    )
    .unwrap();
    assert_eq!(
        read_with("git", &h.env).unwrap(),
        Identity {
            name: None,
            email: Some("ada@example.com".into())
        }
    );
    write_with("git", &Identity::default(), &h.env).unwrap();
    write_with("git", &Identity::default(), &h.env).unwrap();
    assert_eq!(read_with("git", &h.env).unwrap(), Identity::default());
}

#[test]
fn a_name_that_looks_like_an_option_is_a_value() {
    let h = home();
    write_with("git", &id("--global", "a@b"), &h.env).unwrap();
    assert_eq!(
        read_with("git", &h.env).unwrap().name.as_deref(),
        Some("--global")
    );
}

#[test]
fn an_email_without_an_at_and_a_name_with_a_new_line_are_refused() {
    let h = home();
    let code = |r: Result<(), GitError>| match r {
        Err(GitError::Refused { code, .. }) => code,
        other => panic!("{other:?}"),
    };
    assert_eq!(
        code(write_with("git", &id("Ada", "ada"), &h.env)),
        "err.identity.email"
    );
    assert_eq!(
        code(write_with("git", &id("Ada\nB", "a@b"), &h.env)),
        "err.identity.lines"
    );
    assert_eq!(
        read_with("git", &h.env).unwrap(),
        Identity::default(),
        "nothing was saved"
    );
}

#[test]
fn a_commit_made_after_saving_the_identity_carries_it() {
    let h = home();
    write_with("git", &id("Ada Lovelace", "ada@example.com"), &h.env).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let run = |args: &[&str]| run_git_with("git", Some(dir.path()), args, None, &h.env).unwrap();
    run(&["init", "-q"]);
    run(&["commit", "-q", "--allow-empty", "-m", "x"]);
    let out = run(&["log", "-1", "--format=%an <%ae>"]);
    assert_eq!(
        String::from_utf8_lossy(&out.stdout).trim(),
        "Ada Lovelace <ada@example.com>"
    );
}

#[test]
fn a_repository_can_have_its_own_identity() {
    let h = home();
    write_with("git", &id("Global Person", "global@example.com"), &h.env).unwrap();
    let r = nurgit_testrepo::TestRepo::empty();
    // Nothing of its own: the global one is what git would use.
    let seen = repo_identity_with("git", r.path(), &h.env).unwrap();
    assert_eq!(seen.local, Identity::default());
    assert_eq!(seen.effective, id("Global Person", "global@example.com"));

    write_at(
        "git",
        Place::Repo(r.path()),
        &id("  Work Person ", "work@example.com"),
        &h.env,
    )
    .unwrap();
    let seen = repo_identity_with("git", r.path(), &h.env).unwrap();
    assert_eq!(seen.local, id("Work Person", "work@example.com"));
    assert_eq!(seen.effective, id("Work Person", "work@example.com"));
    // The global configuration was not touched.
    assert_eq!(
        read_with("git", &h.env).unwrap(),
        id("Global Person", "global@example.com")
    );

    // An empty field gives that part back to the global configuration.
    write_at(
        "git",
        Place::Repo(r.path()),
        &Identity {
            name: None,
            email: Some("work@example.com".to_string()),
        },
        &h.env,
    )
    .unwrap();
    let seen = repo_identity_with("git", r.path(), &h.env).unwrap();
    assert_eq!(seen.local.name, None);
    assert_eq!(seen.effective.name.as_deref(), Some("Global Person"));
    assert_eq!(seen.effective.email.as_deref(), Some("work@example.com"));
}

#[test]
fn the_identity_of_a_repository_is_checked_like_the_global_one() {
    let h = home();
    let r = nurgit_testrepo::TestRepo::empty();
    let bad = write_at(
        "git",
        Place::Repo(r.path()),
        &id("Ada", "not-an-email"),
        &h.env,
    );
    assert!(matches!(
        bad,
        Err(GitError::Refused {
            code: "err.identity.email",
            ..
        })
    ));
}
