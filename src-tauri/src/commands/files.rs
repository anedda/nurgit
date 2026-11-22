//! Files of the working tree: listing and preview, opening them in other programs, `.gitignore`, and the watcher that tells the window when they change.

use crate::support::*;
use nurgit_watch::RepoWatcher;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

/// Shows a file (selected) or a folder of the repository in the file manager of the system.
#[tauri::command]
pub async fn show_in_file_manager(repo: String, path: String) -> Result<(), CodedError> {
    let (target, _) =
        blocking(move || nurgit_git::reveal_target(&PathBuf::from(repo), &path)).await?;
    tauri_plugin_opener::reveal_item_in_dir(&target)
        .map_err(|e| CodedError::new("err.fileManager").with("detail", e.to_string()))
}

/// Starts a program that the app does not wait for: the process is collected when it ends (not left as a zombie).
fn spawn_detached(command: &mut std::process::Command) -> std::io::Result<()> {
    let mut child = command.spawn()?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

/// Opens a file or a folder with the program the system uses for it. On Linux `xdg-open` is started here, without the
/// variables of the libraries of the AppImage (a program of another toolkit would fail with them); if it is not there
/// the plugin tries the other ways.
fn open_with_the_system(target: &std::path::Path) -> Result<(), CodedError> {
    #[cfg(target_os = "linux")]
    {
        let mut command = std::process::Command::new("xdg-open");
        command
            .arg(target)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        if spawn_detached(nurgit_git::without_appimage_env(&mut command)).is_ok() {
            return Ok(());
        }
    }
    tauri_plugin_opener::open_path(target, None::<&str>)
        .map_err(|e| CodedError::new("err.open.failed").with("detail", e.to_string()))
}

/// Opens a file or a folder of the repository with the program the system uses for it. A file that the system would
/// run (a program, a script with the executable bit, a shortcut...) is not opened unless `allow_program` says the user
/// was asked: the answer is `err.open.program`, with the name of the file.
#[tauri::command]
pub async fn open_path(
    repo: String,
    path: String,
    allow_program: Option<bool>,
) -> Result<(), CodedError> {
    let (target, program) = blocking(move || {
        let target = nurgit_git::existing_path(&PathBuf::from(repo), &path)?;
        let program = nurgit_git::runs_code(&target);
        Ok((target, program))
    })
    .await?;
    if program && !allow_program.unwrap_or(false) {
        let name = target.file_name().map(|n| n.to_string_lossy().into_owned());
        return Err(CodedError::new("err.open.program").with("name", name.unwrap_or_default()));
    }
    open_with_the_system(&target)
}

/// Starts the first of the programs that can be started; false if none can.
fn start_first(launches: &[nurgit_git::Launch]) -> bool {
    launches.iter().any(|launch| {
        let mut command = std::process::Command::new(&launch.program);
        command.args(&launch.args).current_dir(&launch.dir);
        spawn_detached(nurgit_git::without_appimage_env(&mut command)).is_ok()
    })
}

/// Starts a terminal in the folder of a path of the repository (or in the folder itself).
#[tauri::command]
pub async fn open_terminal(repo: String, path: String) -> Result<(), CodedError> {
    let dir = blocking(move || nurgit_git::terminal_dir(&PathBuf::from(repo), &path)).await?;
    if start_first(&nurgit_git::terminal_candidates(std::env::consts::OS, &dir)) {
        Ok(())
    } else {
        Err(CodedError::new("err.terminal.none"))
    }
}

/// Opens a file or a folder of the repository in the editor of the settings.
#[tauri::command]
pub async fn open_editor(
    programs: State<'_, ProgramsState>,
    repo: String,
    path: String,
) -> Result<(), CodedError> {
    let editor = programs.editor().unwrap_or_default();
    let launch = blocking(move || {
        let root = PathBuf::from(repo);
        let target = nurgit_git::existing_path(&root, &path)?;
        nurgit_git::editor_command(&editor, &target, &root)
    })
    .await?;
    let mut command = std::process::Command::new(&launch.program);
    command.args(&launch.args).current_dir(&launch.dir);
    spawn_detached(nurgit_git::without_appimage_env(&mut command)).map_err(|e| {
        CodedError::new("err.editor.failed")
            .with("program", launch.program.to_string_lossy())
            .with("detail", e.to_string())
    })
}

/// Adds a line to the `.gitignore` of the repository.
#[tauri::command]
pub async fn ignore_add(
    repo: String,
    path: String,
    scope: nurgit_git::IgnoreScope,
) -> Result<nurgit_git::IgnoreAdded, CodedError> {
    blocking(move || nurgit_git::ignore_add(&PathBuf::from(repo), &path, scope)).await
}

/// Every file of the working tree that is tracked or new and not ignored.
#[tauri::command]
pub async fn repo_files(
    repo: String,
    programs: State<'_, ProgramsState>,
) -> Result<Vec<nurgit_git::FileEntry>, CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::list_files(program, &PathBuf::from(repo))
    })
    .await
}

/// The text of a file of the working tree, for the preview.
#[tauri::command]
pub async fn repo_file(repo: String, path: String) -> Result<nurgit_git::FileContent, CodedError> {
    blocking(move || nurgit_git::read_file(&PathBuf::from(repo), &path)).await
}

/// The watchers of the open repositories, one per tab, by the root of the repository.
#[derive(Default)]
pub struct Watching(Mutex<HashMap<String, RepoWatcher>>);

/// How long the working tree must stay still before the UI is told to look again.
pub const QUIET: Duration = Duration::from_millis(400);

#[tauri::command]
pub async fn watch_repository(
    app: AppHandle,
    state: State<'_, Watching>,
    repo: String,
) -> Result<(), CodedError> {
    let root = repo.clone();
    let watcher = RepoWatcher::start(&PathBuf::from(&repo), QUIET, move || {
        // The payload says which repository changed: the UI ignores events of one it already left.
        let _ = app.emit("repo-changed", &root);
    })
    .map_err(|e| CodedError::new("err.watch").with("detail", e.to_string()))?;
    // The old watcher of the same repository (if any) stops when it is dropped, here, after the lock is released.
    let old = state
        .0
        .lock()
        .map_err(|_| CodedError::new("err.internal"))?
        .insert(repo, watcher);
    drop(old);
    Ok(())
}

#[tauri::command]
pub fn unwatch_repository(state: State<'_, Watching>, repo: String) {
    let old = state.0.lock().ok().and_then(|mut w| w.remove(&repo));
    drop(old);
}

#[cfg(test)]
mod tests {
    use super::*;
    use nurgit_git::Launch;

    fn launch(program: &str) -> Launch {
        Launch {
            program: program.into(),
            args: Vec::new(),
            dir: std::env::temp_dir(),
        }
    }

    #[test]
    fn a_program_of_the_repository_is_not_opened_without_the_ok_of_the_user() {
        // A program of the system the test runs on: the extensions are not the same on every one.
        let name = if cfg!(windows) {
            "setup.exe"
        } else if cfg!(target_os = "macos") {
            "setup.command"
        } else {
            "setup.desktop"
        };
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(name), "[Desktop Entry]\n").unwrap();
        let root = dir.path().display().to_string();
        let e =
            tauri::async_runtime::block_on(open_path(root.clone(), name.into(), None)).unwrap_err();
        assert_eq!(e.code, "err.open.program");
        assert_eq!(e.params["name"], name);
        let e =
            tauri::async_runtime::block_on(open_path(root, name.into(), Some(false))).unwrap_err();
        assert_eq!(e.code, "err.open.program", "a no is a no");
    }

    #[cfg(unix)]
    #[test]
    fn a_script_with_the_executable_bit_is_a_program_too() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("notes.txt");
        std::fs::write(&file, "echo hi\n").unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
        let e = tauri::async_runtime::block_on(open_path(
            dir.path().display().to_string(),
            "notes.txt".into(),
            None,
        ))
        .unwrap_err();
        assert_eq!(e.code, "err.open.program");
    }

    #[test]
    fn a_path_outside_the_repository_is_still_refused_before_anything_else() {
        let dir = tempfile::tempdir().unwrap();
        let e = tauri::async_runtime::block_on(open_path(
            dir.path().display().to_string(),
            "../x".into(),
            Some(true),
        ))
        .unwrap_err();
        assert_eq!(e.code, "err.tree.badPath");
    }

    #[cfg(unix)]
    #[test]
    fn a_program_started_and_not_waited_for_is_collected_and_a_missing_one_is_an_error() {
        assert!(spawn_detached(&mut std::process::Command::new("true")).is_ok());
        assert!(spawn_detached(&mut std::process::Command::new("nurgit-no-such-program")).is_err());
    }

    #[test]
    fn none_to_start_is_told() {
        assert!(!start_first(&[]));
        assert!(!start_first(&[
            launch("nurgit-no-such-terminal-1"),
            launch("nurgit-no-such-terminal-2")
        ]));
    }

    #[cfg(unix)]
    #[test]
    fn the_first_that_starts_is_the_one_and_a_missing_one_is_skipped() {
        assert!(start_first(&[launch("true")]));
        assert!(start_first(&[
            launch("nurgit-no-such-terminal"),
            launch("true")
        ]));
    }
}
