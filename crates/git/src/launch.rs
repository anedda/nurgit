//! Opening a file, a folder or a terminal from the working tree: which path, and the command lines that start
//! the programs (starting them is for the application, which has the operating system at hand).

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use crate::runner::GitError;
use crate::tree::inside;

/// A program to start: its arguments and the folder it starts in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Launch {
    pub program: OsString,
    pub args: Vec<OsString>,
    pub dir: PathBuf,
}

fn refused(code: &'static str, detail: impl Into<String>) -> GitError {
    GitError::Refused {
        code,
        detail: detail.into(),
    }
}

/// The path of a file or folder of the repository, for opening it (`""` is the repository itself). It has to be there.
pub fn existing_path(repo: &Path, rel: &str) -> Result<PathBuf, GitError> {
    let rel = rel.trim_end_matches('/');
    let path = if rel.is_empty() {
        repo.to_path_buf()
    } else {
        inside(repo, rel)?
    };
    if fs::symlink_metadata(&path).is_err() {
        return Err(refused("err.open.gone", rel));
    }
    Ok(path)
}

/// The folder a terminal starts in for a path of the repository: the folder itself, or the one a file is in.
pub fn terminal_dir(repo: &Path, rel: &str) -> Result<PathBuf, GitError> {
    let path = existing_path(repo, rel)?;
    if path.is_dir() {
        Ok(path)
    } else {
        Ok(path.parent().unwrap_or(repo).to_path_buf())
    }
}

/// The terminals to try, in order, on an operating system (`std::env::consts::OS`): the first that starts is the one.
/// Each starts in `dir` (and the ones that have an option for it get it too).
pub fn terminal_candidates(os: &str, dir: &Path) -> Vec<Launch> {
    let launch = |program: &str, args: &[&str]| Launch {
        program: program.into(),
        args: args.iter().map(OsString::from).collect(),
        dir: dir.to_path_buf(),
    };
    let with_dir = |program: &str, flag: &str, joined: bool| {
        let mut l = launch(program, &[]);
        if joined {
            let mut a = OsString::from(format!("{flag}="));
            a.push(dir);
            l.args.push(a);
        } else {
            l.args.push(flag.into());
            l.args.push(dir.into());
        }
        l
    };
    match os {
        "macos" => vec![{
            let mut l = launch("open", &["-a", "Terminal"]);
            l.args.push(dir.into());
            l
        }],
        "windows" => vec![
            with_dir("wt", "-d", false),
            launch("cmd", &["/C", "start", "", "cmd.exe"]),
        ],
        _ => vec![
            launch("x-terminal-emulator", &[]),
            with_dir("gnome-terminal", "--working-directory", true),
            with_dir("konsole", "--workdir", false),
            with_dir("xfce4-terminal", "--working-directory", true),
            with_dir("alacritty", "--working-directory", false),
            with_dir("kitty", "--directory", false),
            launch("xterm", &[]),
        ],
    }
}

/// The command that opens `target` in the editor of the settings: `code`, `gedit`, `code --reuse-window`… The words are
/// separated by spaces (there are no quotes); the first is the program, the path comes last, the program starts in `dir`.
pub fn editor_command(editor: &str, rel_target: &Path, dir: &Path) -> Result<Launch, GitError> {
    let mut words = editor.split_whitespace();
    let Some(program) = words.next() else {
        return Err(refused("err.editor.none", ""));
    };
    let mut args: Vec<OsString> = words.map(OsString::from).collect();
    args.push(rel_target.as_os_str().to_os_string());
    Ok(Launch {
        program: program.into(),
        args,
        dir: dir.to_path_buf(),
    })
}

/// Extensions of the files that the system runs when it opens them (a double click does it), by operating system.
const PROGRAMS_WINDOWS: &[&str] = &[
    "exe",
    "com",
    "bat",
    "cmd",
    "ps1",
    "psm1",
    "vbs",
    "vbe",
    "js",
    "jse",
    "wsf",
    "wsh",
    "msi",
    "msp",
    "scr",
    "lnk",
    "url",
    "hta",
    "cpl",
    "reg",
    "jar",
    "pif",
    "inf",
    "msix",
    "appx",
    "application",
    "gadget",
];
const PROGRAMS_MACOS: &[&str] = &[
    "app", "command", "tool", "pkg", "jar", "scpt", "workflow", "action", "terminal",
];
const PROGRAMS_LINUX: &[&str] = &["desktop", "appimage", "run", "jar"];

/// Opening this file with the program of the system may run it, not only show it: it is a program of the system in use
/// (by its extension; on Windows a name ends in dots or spaces that the system ignores), a bundle `.app` on macOS, or,
/// on Linux and macOS, a file with the executable bit.
pub fn runs_code(path: &Path) -> bool {
    runs_code_on(std::env::consts::OS, path)
}

/// `runs_code` for the system `os` (`std::env::consts::OS`), so that all of them can be tried on one.
pub fn runs_code_on(os: &str, path: &Path) -> bool {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    // Windows drops the dots and the spaces at the end of a name: `evil.exe.` is `evil.exe`.
    let name = if os == "windows" {
        name.trim_end_matches(['.', ' ']).to_string()
    } else {
        name
    };
    let extension = name
        .rsplit_once('.')
        .map(|(_, e)| e.to_lowercase())
        .unwrap_or_default();
    let known = match os {
        "windows" => PROGRAMS_WINDOWS,
        "macos" => PROGRAMS_MACOS,
        _ => PROGRAMS_LINUX,
    };
    if !extension.is_empty() && known.contains(&extension.as_str()) {
        return true;
    }
    (os == "linux" || os == "macos") && has_executable_bit(path)
}

#[cfg(unix)]
fn has_executable_bit(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn has_executable_bit(_path: &Path) -> bool {
    false
}

/// The variables the AppImage sets for the libraries it carries (GTK 3 and its modules, the schemas of GLib): a program
/// started from the app (a terminal built on another GTK, an editor) would load them and fail, often by closing at once.
const APPIMAGE_VARS: [&str; 10] = [
    "APPDIR",
    "APPIMAGE",
    "ARGV0",
    "GTK_DATA_PREFIX",
    "GTK_EXE_PREFIX",
    "GTK_PATH",
    "GTK_IM_MODULE_FILE",
    "GIO_MODULE_DIR",
    "GSETTINGS_SCHEMA_DIR",
    "GI_TYPELIB_PATH",
];
/// Lists of folders the AppImage puts its own in front of: only the entries inside it go.
const APPIMAGE_LISTS: [&str; 4] = [
    "PATH",
    "LD_LIBRARY_PATH",
    "XDG_DATA_DIRS",
    "GDK_PIXBUF_MODULE_FILE",
];

/// What to change in the environment of a program started from the app, given the variables of the app: `None` removes
/// the variable, `Some` gives its new value. Nothing changes when the app is not an AppImage (`APPDIR` is not set).
pub fn clean_appimage_env(vars: &[(String, String)]) -> Vec<(String, Option<String>)> {
    let Some(appdir) = vars
        .iter()
        .find(|(k, _)| k == "APPDIR")
        .map(|(_, v)| v.as_str())
    else {
        return Vec::new();
    };
    let mut changes: Vec<(String, Option<String>)> = Vec::new();
    for (key, value) in vars {
        if APPIMAGE_VARS.contains(&key.as_str()) {
            changes.push((key.clone(), None));
        } else if key == "GTK_THEME" && value.is_empty() {
            // The AppImage sets it from a variable of its own that is usually not there.
            changes.push((key.clone(), None));
        } else if APPIMAGE_LISTS.contains(&key.as_str()) {
            let kept: Vec<&str> = value
                .split(':')
                // By folders, not by letters: `/tmp/.mount_x` is not the folder of `/tmp/.mount_xy/usr/lib`.
                .filter(|part| !part.is_empty() && !Path::new(part).starts_with(appdir))
                .collect();
            if kept.len() != value.split(':').filter(|p| !p.is_empty()).count() {
                changes.push((key.clone(), (!kept.is_empty()).then(|| kept.join(":"))));
            }
        }
    }
    changes
}

/// Starts from the environment of the app without what the AppImage added (see `clean_appimage_env`).
pub fn without_appimage_env(command: &mut std::process::Command) -> &mut std::process::Command {
    let vars: Vec<(String, String)> = std::env::vars().collect();
    for (key, value) in clean_appimage_env(&vars) {
        match value {
            Some(v) => command.env(key, v),
            None => command.env_remove(key),
        };
    }
    command
}

#[cfg(test)]
mod tests;
