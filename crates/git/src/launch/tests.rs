use nurgit_testrepo::TestRepo;

use super::*;
use crate::coded::Coded;

#[test]
fn only_what_is_in_the_repository_and_there_can_be_opened() {
    let r = TestRepo::empty();
    r.write("a/b.txt", "x\n");
    assert_eq!(
        existing_path(r.path(), "a/b.txt").unwrap(),
        r.path().join("a/b.txt")
    );
    assert_eq!(existing_path(r.path(), "a/").unwrap(), r.path().join("a"));
    assert_eq!(existing_path(r.path(), "").unwrap(), r.path());
    let gone = existing_path(r.path(), "a/gone.txt").unwrap_err();
    assert_eq!(gone.coded().code, "err.open.gone");
    for bad in ["../x", "/etc/passwd", "a/../../x"] {
        let e = existing_path(r.path(), bad).unwrap_err();
        assert_eq!(e.coded().code, "err.tree.badPath", "{bad}");
    }
}

#[test]
fn a_terminal_starts_in_the_folder_of_a_file_or_in_the_folder_itself() {
    let r = TestRepo::empty();
    r.write("a/b.txt", "x\n");
    r.write("top.txt", "x\n");
    assert_eq!(
        terminal_dir(r.path(), "a/b.txt").unwrap(),
        r.path().join("a")
    );
    assert_eq!(terminal_dir(r.path(), "a").unwrap(), r.path().join("a"));
    assert_eq!(terminal_dir(r.path(), "top.txt").unwrap(), r.path());
    assert_eq!(terminal_dir(r.path(), "").unwrap(), r.path());
}

#[test]
fn every_system_has_terminals_that_start_where_they_are_told() {
    let dir = Path::new("/work/repo");
    for os in ["linux", "macos", "windows", "freebsd"] {
        let list = terminal_candidates(os, dir);
        assert!(!list.is_empty(), "{os}");
        assert!(list.iter().all(|l| l.dir == dir), "{os}");
    }
    let linux = terminal_candidates("linux", dir);
    let gnome = linux
        .iter()
        .find(|l| l.program == "gnome-terminal")
        .unwrap();
    assert_eq!(
        gnome.args,
        [OsString::from("--working-directory=/work/repo")]
    );
    let konsole = linux.iter().find(|l| l.program == "konsole").unwrap();
    assert_eq!(
        konsole.args,
        ["--workdir", "/work/repo"].map(OsString::from)
    );
    let mac = terminal_candidates("macos", dir);
    assert_eq!(mac[0].program, "open");
    assert_eq!(mac[0].args.last().unwrap(), "/work/repo");
}

#[test]
fn the_editor_is_a_program_with_its_options_and_the_path_comes_last() {
    let dir = Path::new("/work/repo");
    let one = editor_command("gedit", Path::new("/work/repo/a.txt"), dir).unwrap();
    assert_eq!(one.program, "gedit");
    assert_eq!(one.args, [OsString::from("/work/repo/a.txt")]);
    let more = editor_command(
        "  code  --reuse-window ",
        Path::new("/work/repo/a.txt"),
        dir,
    )
    .unwrap();
    assert_eq!(more.program, "code");
    assert_eq!(
        more.args,
        ["--reuse-window", "/work/repo/a.txt"].map(OsString::from)
    );
    assert_eq!(more.dir, dir);
    for empty in ["", "   "] {
        let e = editor_command(empty, Path::new("/x"), dir).unwrap_err();
        assert_eq!(e.coded().code, "err.editor.none");
    }
}

fn vars(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

#[test]
fn outside_an_appimage_the_environment_is_left_alone() {
    let env = vars(&[("PATH", "/usr/bin"), ("GTK_PATH", "/home/ada/gtk")]);
    assert!(clean_appimage_env(&env).is_empty());
}

#[test]
fn what_the_appimage_added_is_taken_out_and_the_rest_stays() {
    let env = vars(&[
        ("APPDIR", "/tmp/.mount_x"),
        ("GTK_PATH", "/tmp/.mount_x/usr/lib/gtk-3.0"),
        ("GTK_THEME", ""),
        (
            "GSETTINGS_SCHEMA_DIR",
            "/tmp/.mount_x/usr/share/glib-2.0/schemas",
        ),
        (
            "XDG_DATA_DIRS",
            "/tmp/.mount_x/usr/share:/usr/share:/usr/local/share",
        ),
        ("LD_LIBRARY_PATH", "/tmp/.mount_x/usr/lib"),
        ("PATH", "/tmp/.mount_x/usr/bin:/usr/bin:/bin"),
        ("HOME", "/home/ada"),
    ]);
    let changes = clean_appimage_env(&env);
    let get = |k: &str| {
        changes
            .iter()
            .find(|(key, _)| key == k)
            .map(|(_, v)| v.clone())
    };
    assert_eq!(get("APPDIR"), Some(None));
    assert_eq!(get("GTK_PATH"), Some(None));
    assert_eq!(get("GTK_THEME"), Some(None));
    assert_eq!(get("GSETTINGS_SCHEMA_DIR"), Some(None));
    assert_eq!(
        get("XDG_DATA_DIRS"),
        Some(Some("/usr/share:/usr/local/share".into()))
    );
    assert_eq!(get("LD_LIBRARY_PATH"), Some(None), "nothing else was in it");
    assert_eq!(get("PATH"), Some(Some("/usr/bin:/bin".into())));
    assert_eq!(get("HOME"), None);
}

#[test]
fn a_theme_chosen_by_the_user_stays() {
    let env = vars(&[("APPDIR", "/tmp/.mount_x"), ("GTK_THEME", "Adwaita:dark")]);
    assert!(clean_appimage_env(&env)
        .iter()
        .all(|(k, _)| k != "GTK_THEME"));
}

#[test]
fn a_folder_that_only_starts_with_the_same_letters_stays() {
    let env = vars(&[
        ("APPDIR", "/tmp/.mount_NurGitAbc123"),
        (
            "PATH",
            "/tmp/.mount_NurGitAbc1234/usr/bin:/tmp/.mount_NurGitAbc123/usr/bin:/usr/bin",
        ),
    ]);
    let changes = clean_appimage_env(&env);
    let path = changes.iter().find(|(k, _)| k == "PATH").unwrap().1.clone();
    assert_eq!(
        path,
        Some("/tmp/.mount_NurGitAbc1234/usr/bin:/usr/bin".into()),
        "only what is inside the folder of the AppImage goes"
    );
}

#[test]
fn the_folder_of_the_appimage_itself_and_a_final_slash_are_the_same_folder() {
    let env = vars(&[
        ("APPDIR", "/tmp/.mount_x/"),
        (
            "LD_LIBRARY_PATH",
            "/tmp/.mount_x:/tmp/.mount_x/usr/lib:/opt/lib",
        ),
    ]);
    let changes = clean_appimage_env(&env);
    let value = changes
        .iter()
        .find(|(k, _)| k == "LD_LIBRARY_PATH")
        .unwrap()
        .1
        .clone();
    assert_eq!(value, Some("/opt/lib".into()));
}

#[test]
fn what_the_system_runs_when_it_opens_it_is_known_by_its_extension() {
    let runs = |os: &str, name: &str| runs_code_on(os, Path::new(name));
    for name in [
        "setup.exe",
        "Run.BAT",
        "a.ps1",
        "x.LNK",
        "m.msi",
        "t.jar",
        "evil.exe.",
        "evil.exe ",
        "evil.exe. .",
    ] {
        assert!(runs("windows", name), "{name}");
    }
    for name in [
        "notes.txt",
        "exe",
        "a.exe.txt",
        "readme",
        "photo.png",
        ".gitignore",
    ] {
        assert!(!runs("windows", name), "{name}");
    }
    assert!(runs("macos", "Tool.app") && runs("macos", "x.command") && runs("macos", "i.PKG"));
    assert!(!runs("macos", "notes.md") && !runs("macos", "setup.exe"));
    assert!(runs("linux", "a.desktop") && runs("linux", "x.AppImage") && runs("linux", "go.run"));
    assert!(!runs("linux", "readme.md") && !runs("linux", "setup.exe"));
    // On Linux a dot at the end is part of the name.
    assert!(!runs("linux", "a.desktop."));
}

#[cfg(unix)]
#[test]
fn a_file_with_the_executable_bit_is_a_program_on_linux_and_macos_only() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("deploy.txt");
    std::fs::write(&file, "echo hi\n").unwrap();
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).unwrap();
    assert!(!runs_code_on("linux", &file));
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(runs_code_on("linux", &file));
    assert!(runs_code_on("macos", &file));
    assert!(
        !runs_code_on("windows", &file),
        "Windows goes by the extension"
    );
    // A folder is not run by opening it, whatever its bits are.
    assert!(!runs_code_on("linux", dir.path()));
    // A name that is not there is nothing to run.
    assert!(!runs_code_on("linux", &dir.path().join("missing")));
}
