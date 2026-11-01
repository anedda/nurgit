//! The programs the app runs on the user's behalf: git (when it is not the one in the PATH) and the editor.
//!
//! They live here, not in the window: the commands never take a program from the window, they read it from this state.
//! Changing one goes through `programs_set`, which shows a dialog of the system (the page cannot click it) with what
//! would be run, and tries git before keeping it. The choice is saved in `programs.json`, in the folder of the
//! configuration (`~/.nurgit/`, see `config`).

use crate::config::{keep_copy, write_atomic};
use crate::support::*;
use std::fs;
use std::sync::Mutex;

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Programs {
    /// The path of git; `None` is the one in the PATH.
    pub git: Option<String>,
    /// The editor and its options (`code --reuse-window`); `None` is none.
    pub editor: Option<String>,
}

/// The programs in use, and the file they are kept in (none until the app knows its configuration folder).
#[derive(Default)]
pub struct ProgramsState {
    current: Mutex<Programs>,
    file: Mutex<Option<PathBuf>>,
}

impl ProgramsState {
    /// The git to run: the one chosen, or `git` from the PATH.
    pub fn git(&self) -> String {
        program(self.current().git)
    }

    pub fn editor(&self) -> Option<String> {
        self.current().editor
    }

    fn current(&self) -> Programs {
        self.current.lock().map(|p| p.clone()).unwrap_or_default()
    }

    /// Reads the saved choice. A missing file is no choice; one that cannot be read is no choice too, and is copied to
    /// `programs.json.bak` before the next saving replaces it.
    pub fn load(&self, file: PathBuf) {
        let saved = match fs::read_to_string(&file) {
            Ok(text) => match serde_json::from_str::<Programs>(&text) {
                Ok(p) => normalized(p.git, p.editor),
                Err(_) => {
                    let _ = keep_copy(&file);
                    Programs::default()
                }
            },
            Err(_) => Programs::default(),
        };
        if let Ok(mut current) = self.current.lock() {
            *current = saved;
        }
        if let Ok(mut f) = self.file.lock() {
            *f = Some(file);
        }
    }

    fn keep(&self, next: Programs) -> Result<(), CodedError> {
        let file = self.file.lock().ok().and_then(|f| f.clone());
        if let Some(file) = file {
            let text =
                serde_json::to_string_pretty(&next).map_err(|_| CodedError::new("err.internal"))?;
            write_atomic(&file, &text)
                .map_err(|e| CodedError::new("err.programs.save").with("detail", e.to_string()))?;
        }
        if let Ok(mut current) = self.current.lock() {
            *current = next;
        }
        Ok(())
    }
}

/// The git to run for a choice: the one chosen, or `git` from the PATH.
pub fn program(chosen: Option<String>) -> String {
    chosen.unwrap_or_else(|| "git".to_string())
}

/// Spaces around are dropped and an empty text is no choice.
fn normalized(git: Option<String>, editor: Option<String>) -> Programs {
    let clean = |v: Option<String>| v.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    Programs {
        git: clean(git),
        editor: clean(editor),
    }
}

/// The title, the text and the two buttons of the question, in the language of the window. The programs are written
/// here, from what would be saved: the window chooses only the language, never what the question says.
pub fn question(
    lang: &str,
    before: &Programs,
    after: &Programs,
) -> (String, String, String, String) {
    let it = lang.starts_with("it");
    let show = |v: &Option<String>, none: &str| v.clone().unwrap_or_else(|| none.to_string());
    let mut lines = Vec::new();
    if before.git != after.git {
        let none = if it {
            "git del sistema (PATH)"
        } else {
            "the git of the system (PATH)"
        };
        lines.push(format!("Git: {}", show(&after.git, none)));
    }
    if before.editor != after.editor {
        let none = if it { "nessuno" } else { "none" };
        lines.push(format!("Editor: {}", show(&after.editor, none)));
    }
    if it {
        (
            "Programmi di NurGit".into(),
            format!(
                "NurGit eseguirà questi programmi per te:\n\n{}\n\nConfermi solo se li hai scelti tu nelle impostazioni.",
                lines.join("\n")
            ),
            "Usa questi programmi".into(),
            "Annulla".into(),
        )
    } else {
        (
            "NurGit programs".into(),
            format!(
                "NurGit will run these programs for you:\n\n{}\n\nConfirm only if you chose them yourself in the settings.",
                lines.join("\n")
            ),
            "Use these programs".into(),
            "Cancel".into(),
        )
    }
}

#[tauri::command]
pub fn programs_get(state: State<'_, ProgramsState>) -> Programs {
    state.current()
}

/// Changes git and the editor. Nothing changes without a yes in the dialog of the system; a git that does not answer
/// as git is not kept (the whole window would stop working). Gives back what is in use afterwards.
#[tauri::command]
pub async fn programs_set(
    app: AppHandle,
    state: State<'_, ProgramsState>,
    git: Option<String>,
    editor: Option<String>,
    lang: String,
) -> Result<Programs, CodedError> {
    let before = state.current();
    let after = normalized(git, editor);
    if after == before {
        return Ok(before);
    }
    let (title, text, yes, no) = question(&lang, &before, &after);
    let dialog = app.clone();
    let confirmed = tauri::async_runtime::spawn_blocking(move || {
        use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
        dialog
            .dialog()
            .message(text)
            .title(title)
            .kind(MessageDialogKind::Warning)
            .buttons(MessageDialogButtons::OkCancelCustom(yes, no))
            .blocking_show()
    })
    .await
    .map_err(|_| CodedError::new("err.internal"))?;
    if !confirmed {
        return Err(CodedError::new("err.programs.refused"));
    }
    if after.git != before.git {
        let program = program(after.git.clone());
        blocking(move || nurgit_git::git_version(&program)).await?;
    }
    state.keep(after.clone())?;
    Ok(after)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_git_chosen_or_the_one_in_the_path() {
        assert_eq!(program(None), "git");
        assert_eq!(program(Some("/opt/git/bin/git".into())), "/opt/git/bin/git");
    }

    #[test]
    fn spaces_and_empty_texts_are_no_choice() {
        let p = normalized(Some("  /opt/git  ".into()), Some("   ".into()));
        assert_eq!(p.git.as_deref(), Some("/opt/git"));
        assert_eq!(p.editor, None);
    }

    #[test]
    fn the_question_names_only_what_changes_with_the_values_of_rust() {
        let before = Programs {
            git: None,
            editor: Some("code".into()),
        };
        let after = Programs {
            git: Some("/opt/git/bin/git".into()),
            editor: Some("code".into()),
        };
        let (_, text, yes, _) = question("en", &before, &after);
        assert!(text.contains("Git: /opt/git/bin/git"), "{text}");
        assert!(!text.contains("Editor"), "{text}");
        assert_eq!(yes, "Use these programs");
        let (_, text, _, no) = question("it-IT", &after, &Programs::default());
        assert!(text.contains("git del sistema"), "{text}");
        assert!(text.contains("Editor: nessuno"), "{text}");
        assert_eq!(no, "Annulla");
    }

    #[test]
    fn the_choice_is_saved_and_read_back_and_a_damaged_file_is_no_choice() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("sub").join("programs.json");
        let state = ProgramsState::default();
        state.load(file.clone());
        assert_eq!(state.git(), "git");
        state
            .keep(Programs {
                git: Some("/x/git".into()),
                editor: Some("gedit".into()),
            })
            .unwrap();
        let again = ProgramsState::default();
        again.load(file.clone());
        assert_eq!(again.git(), "/x/git");
        assert_eq!(again.editor().as_deref(), Some("gedit"));
        fs::write(&file, "not json").unwrap();
        let broken = ProgramsState::default();
        broken.load(file.clone());
        assert_eq!(broken.git(), "git");
        assert_eq!(broken.editor(), None);
        let mut backup = file.into_os_string();
        backup.push(".bak");
        assert_eq!(
            fs::read_to_string(backup).unwrap(),
            "not json",
            "what was in it is kept"
        );
    }
}
