//! What the commands share: the `git` to run, and the way to run it without making the window wait.

pub use std::path::PathBuf;

pub use crate::programs::ProgramsState;
pub use nurgit_git::{Coded, CodedError, GitError};
pub use tauri::{AppHandle, Emitter, Manager, State};

/// Git runs in a blocking thread: the window never waits for it.
pub async fn blocking<T, F>(job: F) -> Result<T, CodedError>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, GitError> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(job)
        .await
        .map_err(|_| CodedError::new("err.internal"))?
        .map_err(|e| e.coded())
}

/// Runs `job` with `program` (the git of `ProgramsState`), in a blocking thread.
pub async fn git<T, F>(program: String, job: F) -> Result<T, CodedError>
where
    T: Send + 'static,
    F: FnOnce(&str) -> Result<T, GitError> + Send + 'static,
{
    blocking(move || job(&program)).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_job_runs_with_the_program_it_was_given() {
        let out =
            tauri::async_runtime::block_on(git("/x/git".into(), |program| Ok(program.to_string())));
        assert_eq!(out.unwrap(), "/x/git");
    }

    #[test]
    fn the_error_of_a_job_reaches_the_window_as_a_code() {
        let e = tauri::async_runtime::block_on(blocking::<(), _>(|| {
            Err(GitError::Refused {
                code: "err.test",
                detail: "x".into(),
            })
        }))
        .unwrap_err();
        assert_eq!(e.code, "err.test");
    }

    #[test]
    fn a_job_that_panics_is_an_internal_error_not_a_crash() {
        let e = tauri::async_runtime::block_on(blocking::<(), _>(|| panic!("boom"))).unwrap_err();
        assert_eq!(e.code, "err.internal");
    }
}
