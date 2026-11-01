//! The folder of the user's configuration: `~/.nurgit/` (`%USERPROFILE%\.nurgit` on Windows), the same on every system.
//! `NURGIT_CONFIG_DIR` puts it somewhere else (tests, a configuration carried around).
//!
//! A file is written next to itself first and then renamed over the old one: a program that stops in the middle leaves
//! the old content, never half of the new one. A file that cannot be read is copied to `<name>.bak` before it is
//! replaced, so what was in it is not lost.

use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// The folder, from the variable (when set and not empty) or from the home folder; `None` without either.
pub fn dir_from(custom: Option<OsString>, home: Option<OsString>) -> Option<PathBuf> {
    if let Some(dir) = custom.filter(|d| !d.is_empty()) {
        return Some(PathBuf::from(dir));
    }
    home.filter(|h| !h.is_empty())
        .map(|h| PathBuf::from(h).join(".nurgit"))
}

/// The folder of the configuration of this user.
pub fn config_dir() -> Option<PathBuf> {
    let home = if cfg!(windows) {
        std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"))
    } else {
        std::env::var_os("HOME")
    };
    dir_from(std::env::var_os("NURGIT_CONFIG_DIR"), home)
}

/// Writes `text` to `path` through a temporary file in the same folder (created if missing). The temporary name has
/// the number of the process: two copies of the app saving at once do not share it.
pub fn write_atomic(path: &Path, text: &str) -> io::Result<()> {
    let dir = path.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(dir)?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let temp = dir.join(format!(".{name}.{}.tmp", std::process::id()));
    let result = fs::write(&temp, text).and_then(|()| fs::rename(&temp, path));
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

/// Copies `path` to `<path>.bak` (nothing if the file is not there).
pub fn keep_copy(path: &Path) -> io::Result<()> {
    let mut backup = path.as_os_str().to_owned();
    backup.push(".bak");
    match fs::copy(path, PathBuf::from(backup)) {
        Ok(_) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_variable_wins_and_the_home_folder_is_the_default() {
        assert_eq!(
            dir_from(Some("/tmp/conf".into()), Some("/home/ada".into())),
            Some(PathBuf::from("/tmp/conf"))
        );
        assert_eq!(
            dir_from(Some("".into()), Some("/home/ada".into())),
            Some(PathBuf::from("/home/ada/.nurgit"))
        );
        assert_eq!(dir_from(None, Some("".into())), None);
        assert_eq!(dir_from(None, None), None);
    }

    #[test]
    fn a_write_replaces_the_file_and_leaves_no_temporary_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("deep").join("programs.json");
        write_atomic(&path, "one").unwrap();
        write_atomic(&path, "two").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "two");
        let names: Vec<_> = fs::read_dir(path.parent().unwrap())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names, vec![OsString::from("programs.json")]);
    }

    #[test]
    fn a_failed_write_keeps_the_old_content() {
        let dir = tempfile::tempdir().unwrap();
        // A folder where the file should be: the rename fails, the temporary file goes away.
        let path = dir.path().join("programs.json");
        fs::create_dir(&path).unwrap();
        fs::write(path.join("inside"), "x").unwrap();
        assert!(write_atomic(&path, "new").is_err());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn a_copy_is_kept_and_a_missing_file_is_not_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("programs.json");
        keep_copy(&path).unwrap();
        fs::write(&path, "broken").unwrap();
        keep_copy(&path).unwrap();
        assert_eq!(
            fs::read_to_string(dir.path().join("programs.json.bak")).unwrap(),
            "broken"
        );
    }
}
