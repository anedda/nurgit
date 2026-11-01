//! Who the commits are from: `user.name` and `user.email` of the global configuration of git.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::runner::{run_git_with, GitError};

/// The name and the email git writes in the commits; `None` when they are not set.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Identity {
    pub name: Option<String>,
    pub email: Option<String>,
}

type Env = [(String, String)];

/// Where a setting is read and written: the global configuration, or the one of a repository (`.git/config`).
#[derive(Clone, Copy)]
enum Place<'a> {
    Global,
    Repo(&'a Path),
}

impl<'a> Place<'a> {
    fn flag(self) -> &'static str {
        match self {
            Place::Global => "--global",
            Place::Repo(_) => "--local",
        }
    }
    fn dir(self) -> Option<&'a Path> {
        match self {
            Place::Global => None,
            Place::Repo(p) => Some(p),
        }
    }
}

fn get(program: &str, place: Place, key: &str, env: &Env) -> Result<Option<String>, GitError> {
    match run_git_with(
        program,
        place.dir(),
        &["config", place.flag(), "--get", key],
        None,
        env,
    ) {
        Ok(out) => {
            let text = String::from_utf8_lossy(&out.stdout);
            let value = text.trim_end_matches(['\n', '\r']);
            Ok((!value.is_empty()).then(|| value.to_string()))
        }
        // Exit code 1: the key is not set.
        Err(GitError::Failed { code: Some(1), .. }) => Ok(None),
        Err(e) => Err(e),
    }
}

fn set(
    program: &str,
    place: Place,
    key: &str,
    value: Option<&str>,
    env: &Env,
) -> Result<(), GitError> {
    let result = match value {
        Some(v) => run_git_with(
            program,
            place.dir(),
            &["config", place.flag(), key, v],
            None,
            env,
        ),
        None => run_git_with(
            program,
            place.dir(),
            &["config", place.flag(), "--unset", key],
            None,
            env,
        ),
    };
    match result {
        Ok(_) => Ok(()),
        // Exit code 5: there was nothing to remove.
        Err(GitError::Failed { code: Some(5), .. }) if value.is_none() => Ok(()),
        Err(e) => Err(e),
    }
}

fn refused(code: &'static str) -> GitError {
    GitError::Refused {
        code,
        detail: String::new(),
    }
}

/// A field as it is saved: without the blanks around it, and `None` when nothing is left.
fn clean(field: &Option<String>) -> Option<String> {
    field
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn read_at(program: &str, place: Place, env: &Env) -> Result<Identity, GitError> {
    Ok(Identity {
        name: get(program, place, "user.name", env)?,
        email: get(program, place, "user.email", env)?,
    })
}

fn read_with(program: &str, env: &Env) -> Result<Identity, GitError> {
    read_at(program, Place::Global, env)
}

fn write_with(program: &str, id: &Identity, env: &Env) -> Result<(), GitError> {
    write_at(program, Place::Global, id, env)
}

fn write_at(program: &str, place: Place, id: &Identity, env: &Env) -> Result<(), GitError> {
    let (name, email) = (clean(&id.name), clean(&id.email));
    if [&name, &email]
        .iter()
        .any(|f| f.as_deref().is_some_and(|s| s.contains(['\n', '\r'])))
    {
        return Err(refused("err.identity.lines"));
    }
    if email.as_deref().is_some_and(|e| !e.contains('@')) {
        return Err(refused("err.identity.email"));
    }
    set(program, place, "user.name", name.as_deref(), env)?;
    set(program, place, "user.email", email.as_deref(), env)
}

/// The identity of the global configuration of git.
pub fn read_identity(program: &str) -> Result<Identity, GitError> {
    read_with(program, &[])
}

/// Saves the identity in the global configuration; an empty field removes the setting.
pub fn write_identity(program: &str, id: &Identity) -> Result<(), GitError> {
    write_with(program, id, &[])
}

/// The identity of one repository: what its own configuration says (`local`, empty fields mean "use the global
/// one") and what git would write in a commit made there (`effective`: the local, else the global, else the system's).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct RepoIdentity {
    pub local: Identity,
    pub effective: Identity,
}

fn repo_identity_with(program: &str, repo: &Path, env: &Env) -> Result<RepoIdentity, GitError> {
    let local = read_at(program, Place::Repo(repo), env)?;
    // Without `--local`, `config --get` gives the value git really uses: the repository's, or else the global one.
    let effective = Identity {
        name: get_effective(program, repo, "user.name", env)?,
        email: get_effective(program, repo, "user.email", env)?,
    };
    Ok(RepoIdentity { local, effective })
}

fn get_effective(
    program: &str,
    repo: &Path,
    key: &str,
    env: &Env,
) -> Result<Option<String>, GitError> {
    match run_git_with(program, Some(repo), &["config", "--get", key], None, env) {
        Ok(out) => {
            let text = String::from_utf8_lossy(&out.stdout);
            let value = text.trim_end_matches(['\n', '\r']);
            Ok((!value.is_empty()).then(|| value.to_string()))
        }
        Err(GitError::Failed { code: Some(1), .. }) => Ok(None),
        Err(e) => Err(e),
    }
}

/// The identity the commits of `repo` are made with, and the part of it that the repository sets itself.
pub fn read_repo_identity(program: &str, repo: &Path) -> Result<RepoIdentity, GitError> {
    repo_identity_with(program, repo, &[])
}

/// Saves the name and the email in the configuration of the repository only; an empty field removes the setting
/// there, so the global one applies again.
pub fn write_repo_identity(program: &str, repo: &Path, id: &Identity) -> Result<(), GitError> {
    write_at(program, Place::Repo(repo), id, &[])
}

#[cfg(test)]
mod tests;
