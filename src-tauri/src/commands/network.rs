//! Remotes and the network: fetch, pull, push, the questions of git (passwords) and how to stop an operation.

use crate::support::*;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

/// The tokens of the operations running, by repository (or by folder, for a clone), each with its own number.
type Operations = Arc<Mutex<HashMap<String, Vec<(u64, nurgit_git::CancelToken)>>>>;

/// What the operations that use the network share: the way git asks for passwords, and the way to stop them.
#[derive(Default)]
pub struct Network {
    /// Listens while the app runs; git is told to ask its questions here (see `nurgit-askpass`).
    askpass: Mutex<Option<nurgit_askpass::Server>>,
    /// Questions waiting for the user's answer, by id.
    pending: Arc<Mutex<HashMap<u64, mpsc::Sender<Option<String>>>>>,
    ids: Arc<AtomicU64>,
    /// The operations running on each repository (on each folder, for a clone), to stop them: each one is in here
    /// from `begin` until its `Running` is dropped.
    cancel: Operations,
    /// The number of the next operation, to find its own token again.
    operations: AtomicU64,
}

/// An operation of the network that is running: while it lives, "Cancel" can stop it; when it ends (it is dropped), its
/// token leaves the list and what was started after it is not touched.
pub(crate) struct Running {
    cancel: Operations,
    key: String,
    id: u64,
}

impl Drop for Running {
    fn drop(&mut self) {
        if let Ok(mut all) = self.cancel.lock() {
            if let Some(list) = all.get_mut(&self.key) {
                list.retain(|(id, _)| *id != self.id);
                if list.is_empty() {
                    all.remove(&self.key);
                }
            }
        }
    }
}

#[derive(serde::Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct AskpassRequest {
    id: u64,
    prompt: String,
    /// What is typed must not show (a password).
    secret: bool,
    /// The repository (or the folder of a clone) the question is about; empty if unknown.
    repo: String,
}

impl Network {
    /// The token and the environment for one operation on `key` (the repository, or the folder of a clone), and the
    /// mark that it is running: the token is remembered for `cancel_network` until the mark is dropped (the command keeps
    /// it to the end). `key` goes to the questions of git so that the window can say which repository is asking.
    pub(crate) fn begin(&self, key: &str) -> (nurgit_git::Net, Running) {
        let token = nurgit_git::CancelToken::new();
        let id = self.operations.fetch_add(1, Ordering::SeqCst);
        if let Ok(mut all) = self.cancel.lock() {
            all.entry(key.to_string())
                .or_default()
                .push((id, token.clone()));
        }
        let running = Running {
            cancel: self.cancel.clone(),
            key: key.to_string(),
            id,
        };
        let mut env = match (self.askpass.lock(), std::env::current_exe()) {
            (Ok(server), Ok(exe)) => server.as_ref().map(|s| s.env(&exe)).unwrap_or_default(),
            _ => Vec::new(),
        };
        if !env.is_empty() {
            env.push((nurgit_askpass::ENV_CONTEXT.to_string(), key.to_string()));
        }
        let net = nurgit_git::Net {
            cancel: Some(token),
            env,
        };
        (net, running)
    }
}

impl Network {
    /// Gives the answer of the dialog to the question waiting under `id` (`None`: cancelled). A question that is
    /// not waiting any more (it timed out, or the answer came twice) is ignored.
    pub(crate) fn answer(&self, id: u64, answer: Option<String>) {
        let sender = self.pending.lock().ok().and_then(|mut p| p.remove(&id));
        if let Some(tx) = sender {
            let _ = tx.send(answer);
        }
    }

    /// Stops every operation running on `key`, if there are any.
    pub(crate) fn cancel_operation(&self, key: &str) {
        if let Ok(all) = self.cancel.lock() {
            for (_, token) in all.get(key).into_iter().flatten() {
                token.cancel();
            }
        }
    }

    /// How many operations are running on `key`.
    #[cfg(test)]
    fn running_on(&self, key: &str) -> usize {
        self.cancel
            .lock()
            .map(|all| all.get(key).map_or(0, Vec::len))
            .unwrap_or(0)
    }
}

/// Starts the server that git's password questions go to; each question becomes an event for the window.
pub fn start_askpass(app: &AppHandle) {
    let network = app.state::<Network>();
    let (pending, ids, handle) = (network.pending.clone(), network.ids.clone(), app.clone());
    let handler: nurgit_askpass::Handler = Arc::new(move |question: &str, context: &str| {
        let id = ids.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = mpsc::channel();
        pending.lock().ok()?.insert(id, tx);
        let request = AskpassRequest {
            id,
            prompt: question.to_string(),
            secret: nurgit_askpass::is_secret(question),
            repo: context.to_string(),
        };
        let answer = if handle.emit("askpass-request", &request).is_ok() {
            // The user has ten minutes; after that git gives up as if the question had been cancelled.
            rx.recv_timeout(Duration::from_secs(600)).ok().flatten()
        } else {
            None
        };
        if let Ok(mut p) = pending.lock() {
            p.remove(&id);
        }
        answer
    });
    // If the server cannot start, operations that need a password fail like a refused question: nothing else breaks.
    if let Ok(server) = nurgit_askpass::Server::start(handler) {
        if let Ok(mut slot) = network.askpass.lock() {
            *slot = Some(server);
        }
    }
}

/// The answer of the dialog to a question of git (`None`: cancelled).
#[tauri::command]
pub fn askpass_answer(id: u64, answer: Option<String>, state: State<'_, Network>) {
    state.answer(id, answer);
}

/// Stops the fetch, pull, push or clone that is running on `repo` (the repository, or the folder of a clone).
#[tauri::command]
pub fn cancel_network(state: State<'_, Network>, repo: String) {
    state.cancel_operation(&repo);
}

#[tauri::command]
pub async fn remotes_list(
    repo: String,
    programs: State<'_, ProgramsState>,
) -> Result<Vec<nurgit_git::Remote>, CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::list_remotes(program, &PathBuf::from(repo))
    })
    .await
}

#[tauri::command]
pub async fn remote_add(
    repo: String,
    name: String,
    url: String,
    programs: State<'_, ProgramsState>,
) -> Result<(), CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::add_remote(program, &PathBuf::from(repo), &name, &url)
    })
    .await
}

#[tauri::command]
pub async fn remote_remove(
    repo: String,
    name: String,
    programs: State<'_, ProgramsState>,
) -> Result<(), CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::remove_remote(program, &PathBuf::from(repo), &name)
    })
    .await
}

#[tauri::command]
pub async fn remote_rename(
    repo: String,
    old: String,
    new: String,
    programs: State<'_, ProgramsState>,
) -> Result<(), CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::rename_remote(program, &PathBuf::from(repo), &old, &new)
    })
    .await
}

#[tauri::command]
pub async fn remote_set_url(
    repo: String,
    name: String,
    url: String,
    programs: State<'_, ProgramsState>,
) -> Result<(), CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::set_remote_url(program, &PathBuf::from(repo), &name, &url)
    })
    .await
}

#[tauri::command]
pub async fn remote_fetch(
    repo: String,
    remote: Option<String>,
    programs: State<'_, ProgramsState>,
    state: State<'_, Network>,
) -> Result<(), CodedError> {
    let (net, _running) = state.begin(&repo);
    git(programs.git(), move |program| {
        nurgit_git::fetch(program, &PathBuf::from(repo), remote.as_deref(), &net)
    })
    .await
}

#[tauri::command]
pub async fn remote_pull(
    repo: String,
    mode: nurgit_git::PullMode,
    programs: State<'_, ProgramsState>,
    state: State<'_, Network>,
) -> Result<nurgit_git::Outcome, CodedError> {
    let (net, _running) = state.begin(&repo);
    git(programs.git(), move |program| {
        nurgit_git::pull(program, &PathBuf::from(repo), mode, &net)
    })
    .await
}

#[tauri::command]
pub async fn remote_push(
    repo: String,
    remote: Option<String>,
    force: bool,
    programs: State<'_, ProgramsState>,
    state: State<'_, Network>,
) -> Result<(), CodedError> {
    let (net, _running) = state.begin(&repo);
    git(programs.git(), move |program| {
        nurgit_git::push(
            program,
            &PathBuf::from(repo),
            remote.as_deref(),
            force,
            &net,
        )
    })
    .await
}

/// Pushes a branch to a branch of a remote, both chosen by the user.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn remote_push_to(
    repo: String,
    branch: String,
    remote: String,
    target: String,
    follow: bool,
    programs: State<'_, ProgramsState>,
    state: State<'_, Network>,
) -> Result<(), CodedError> {
    let (net, _running) = state.begin(&repo);
    git(programs.git(), move |program| {
        nurgit_git::push_to(
            program,
            &PathBuf::from(repo),
            &branch,
            &remote,
            &target,
            follow,
            &net,
        )
    })
    .await
}

/// Where a push of the current branch goes, if it is known.
#[tauri::command]
pub async fn remote_push_target(
    repo: String,
    programs: State<'_, ProgramsState>,
) -> Result<Option<String>, CodedError> {
    git(programs.git(), move |program| {
        nurgit_git::push_target(program, &PathBuf::from(repo))
    })
    .await
}

#[tauri::command]
pub async fn remote_delete_branch(
    repo: String,
    remote: String,
    name: String,
    programs: State<'_, ProgramsState>,
    state: State<'_, Network>,
) -> Result<(), CodedError> {
    let (net, _running) = state.begin(&repo);
    git(programs.git(), move |program| {
        nurgit_git::delete_remote_branch(program, &PathBuf::from(repo), &remote, &name, &net)
    })
    .await
}

#[tauri::command]
pub async fn remote_push_tag(
    repo: String,
    remote: String,
    name: String,
    programs: State<'_, ProgramsState>,
    state: State<'_, Network>,
) -> Result<(), CodedError> {
    let (net, _running) = state.begin(&repo);
    git(programs.git(), move |program| {
        nurgit_git::push_tag(program, &PathBuf::from(repo), &remote, &name, &net)
    })
    .await
}

#[tauri::command]
pub async fn remote_delete_tag(
    repo: String,
    remote: String,
    name: String,
    programs: State<'_, ProgramsState>,
    state: State<'_, Network>,
) -> Result<(), CodedError> {
    let (net, _running) = state.begin(&repo);
    git(programs.git(), move |program| {
        nurgit_git::delete_remote_tag(program, &PathBuf::from(repo), &remote, &name, &net)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_operation_can_be_stopped_by_the_name_of_its_repository() {
        let network = Network::default();
        let (a, _ra) = network.begin("/repos/a");
        let (b, _rb) = network.begin("/repos/b");
        assert!(!a.cancel.as_ref().unwrap().is_cancelled());
        network.cancel_operation("/repos/a");
        assert!(a.cancel.as_ref().unwrap().is_cancelled());
        assert!(
            !b.cancel.as_ref().unwrap().is_cancelled(),
            "only the one that was named"
        );
        network.cancel_operation("/repos/unknown"); // nothing running there: nothing happens
    }

    #[test]
    fn every_operation_running_on_a_repository_is_stopped() {
        let network = Network::default();
        let (first, _r1) = network.begin("/r");
        let (second, _r2) = network.begin("/r");
        assert_eq!(network.running_on("/r"), 2);
        network.cancel_operation("/r");
        assert!(first.cancel.as_ref().unwrap().is_cancelled());
        assert!(second.cancel.as_ref().unwrap().is_cancelled());
    }

    #[test]
    fn an_operation_that_ended_leaves_the_list_and_the_others_stay() {
        let network = Network::default();
        let (_first, r1) = network.begin("/r");
        let (second, _r2) = network.begin("/r");
        drop(r1);
        assert_eq!(
            network.running_on("/r"),
            1,
            "only the one that ended is gone"
        );
        network.cancel_operation("/r");
        assert!(second.cancel.as_ref().unwrap().is_cancelled());
    }

    #[test]
    fn nothing_is_kept_of_a_repository_when_its_last_operation_ends() {
        let network = Network::default();
        let (_net, running) = network.begin("/r");
        assert_eq!(network.cancel.lock().unwrap().len(), 1);
        drop(running);
        assert!(
            network.cancel.lock().unwrap().is_empty(),
            "the folder is not in the list any more"
        );
        // Cancelling after it ended does nothing, and a new operation on the same folder starts clean.
        network.cancel_operation("/r");
        let (again, _running) = network.begin("/r");
        assert!(!again.cancel.as_ref().unwrap().is_cancelled());
    }

    #[test]
    fn without_the_password_server_git_gets_no_helper() {
        let network = Network::default();
        assert!(network.begin("/r").0.env.is_empty());
    }

    #[test]
    fn the_answer_of_the_dialog_reaches_the_question_that_waits() {
        let network = Network::default();
        let (tx, rx) = mpsc::channel();
        network.pending.lock().unwrap().insert(7, tx);
        network.answer(7, Some("secret".into()));
        assert_eq!(rx.recv().unwrap(), Some("secret".to_string()));
        assert!(
            network.pending.lock().unwrap().is_empty(),
            "the question is not waiting any more"
        );

        let (tx, rx) = mpsc::channel();
        network.pending.lock().unwrap().insert(8, tx);
        network.answer(8, None);
        assert_eq!(rx.recv().unwrap(), None, "cancelled is an answer too");
    }

    #[test]
    fn an_answer_with_no_question_is_ignored() {
        let network = Network::default();
        network.answer(99, Some("late".into()));
        network.answer(99, None);
    }
}
