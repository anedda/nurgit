//! The files of the interface in the configuration folder (`~/.nurgit/`): the settings, the repositories opened last and
//! the state of the window (sizes, folders). The window reads them before it draws, and writes them when they change.
//!
//! Rust only keeps the text: what is in them is the business of the window, and nothing Rust runs comes from them (git
//! and the editor are in `programs.json`, which has its own confirmation).

use crate::config::{config_dir, keep_copy, write_atomic};
use crate::support::*;
use std::fs;
use std::io;
use std::path::Path;

/// Which file. The window never gives a name: it can only ask for one of these.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ConfigFile {
    Settings,
    Recents,
    State,
}

impl ConfigFile {
    pub fn name(self) -> &'static str {
        match self {
            ConfigFile::Settings => "settings.json",
            ConfigFile::Recents => "recents.json",
            ConfigFile::State => "state.json",
        }
    }
}

fn path_of(file: ConfigFile) -> Result<PathBuf, CodedError> {
    config_dir()
        .map(|d| d.join(file.name()))
        .ok_or_else(|| CodedError::new("err.config.noFolder"))
}

/// The text of the file, or `None` if it is not there yet.
pub fn read_text(path: &Path) -> io::Result<Option<String>> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

fn failed(file: ConfigFile, e: io::Error) -> CodedError {
    CodedError::new("err.config.io")
        .with("file", file.name())
        .with("detail", e.to_string())
}

async fn job<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, CodedError> + Send + 'static,
) -> Result<T, CodedError> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|_| CodedError::new("err.internal"))?
}

/// The text of a file of the interface, or `None` if it does not exist yet.
#[tauri::command]
pub async fn config_load(file: ConfigFile) -> Result<Option<String>, CodedError> {
    job(move || read_text(&path_of(file)?).map_err(|e| failed(file, e))).await
}

/// Writes a file of the interface (the folder is created if it is missing).
#[tauri::command]
pub async fn config_save(file: ConfigFile, contents: String) -> Result<(), CodedError> {
    job(move || write_atomic(&path_of(file)?, &contents).map_err(|e| failed(file, e))).await
}

/// Keeps a copy of the file as `.bak`: the window asks for it when it cannot read what is in the file.
#[tauri::command]
pub async fn config_backup(file: ConfigFile) -> Result<(), CodedError> {
    job(move || keep_copy(&path_of(file)?).map_err(|e| failed(file, e))).await
}

/// The folder of the configuration, to say where it is.
#[tauri::command]
pub fn config_path() -> Option<String> {
    config_dir().map(|p| p.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_that_is_not_there_is_none_and_a_written_one_comes_back() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sub").join("settings.json");
        assert_eq!(read_text(&path).unwrap(), None);
        write_atomic(&path, "{\"theme\":\"dark\"}").unwrap();
        assert_eq!(
            read_text(&path).unwrap().as_deref(),
            Some("{\"theme\":\"dark\"}")
        );
    }

    #[test]
    fn a_file_that_is_not_text_is_an_error_not_none() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state.json");
        fs::write(&path, [0xff, 0xfe, 0x00]).unwrap();
        assert!(read_text(&path).is_err());
    }

    #[test]
    fn only_the_three_files_exist_and_each_has_its_name() {
        let names: Vec<_> = [ConfigFile::Settings, ConfigFile::Recents, ConfigFile::State]
            .into_iter()
            .map(ConfigFile::name)
            .collect();
        assert_eq!(names, ["settings.json", "recents.json", "state.json"]);
        assert!(serde_json::from_str::<ConfigFile>("\"programs\"").is_err());
        assert!(serde_json::from_str::<ConfigFile>("\"../x\"").is_err());
    }
}
