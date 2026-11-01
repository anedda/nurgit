//! Version of the `git` found on the system, read from `git --version`.

use std::fmt;

use serde::Serialize;

/// Oldest Git the app supports (the one of Ubuntu 24.04). The commands used from M1 on
/// (`status --porcelain=v2`, `switch`, `restore`, `stash push`, `--force-with-lease`) are older than this.
pub const MIN_VERSION: (u32, u32, u32) = (2, 43, 0);

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GitVersion {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
    /// The text printed by git, for example `git version 2.43.0`.
    pub raw: String,
    /// False if the version is older than `MIN_VERSION`.
    pub supported: bool,
}

impl fmt::Display for GitVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// Reads the output of `git --version`. Accepts the variants seen in the wild:
/// `git version 2.43.0`, `git version 2.39.5 (Apple Git-154)`, `git version 2.45.1.windows.1`.
pub fn parse_version(output: &str) -> Option<GitVersion> {
    let raw = output.trim();
    let rest = raw.strip_prefix("git version ")?;
    let number = rest.split_whitespace().next()?;
    let mut parts = number.split('.');
    let major: u32 = parts.next()?.parse().ok()?;
    let minor: u32 = parts.next()?.parse().ok()?;
    // The third part may be missing or followed by text ("1.windows"): a non-number counts as 0.
    let patch: u32 = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
    Some(GitVersion {
        major,
        minor,
        patch,
        raw: raw.to_string(),
        supported: (major, minor, patch) >= MIN_VERSION,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_version() {
        let v = parse_version("git version 2.43.0\n").unwrap();
        assert_eq!((v.major, v.minor, v.patch), (2, 43, 0));
        assert!(v.supported);
        assert_eq!(v.to_string(), "2.43.0");
    }

    #[test]
    fn apple_and_windows_suffixes() {
        let apple = parse_version("git version 2.39.5 (Apple Git-154)").unwrap();
        assert_eq!((apple.major, apple.minor, apple.patch), (2, 39, 5));
        assert!(!apple.supported);
        let win = parse_version("git version 2.45.1.windows.1").unwrap();
        assert_eq!((win.major, win.minor, win.patch), (2, 45, 1));
        assert!(win.supported);
    }

    #[test]
    fn two_part_version_and_release_candidate() {
        assert_eq!(parse_version("git version 3.0").unwrap().patch, 0);
        let rc = parse_version("git version 2.50.0.rc1").unwrap();
        assert_eq!((rc.major, rc.minor, rc.patch), (2, 50, 0));
    }

    #[test]
    fn minimum_is_inclusive() {
        assert!(parse_version("git version 2.43.0").unwrap().supported);
        assert!(!parse_version("git version 2.42.9").unwrap().supported);
        assert!(parse_version("git version 3.0.0").unwrap().supported);
    }

    #[test]
    fn not_git_output() {
        assert!(parse_version("").is_none());
        assert!(parse_version("hello").is_none());
        assert!(parse_version("git version x.y.z").is_none());
    }
}
