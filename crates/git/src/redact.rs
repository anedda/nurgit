//! Keeping secrets out of what is shown: a password or a token written in the address of a remote
//! (`https://user:password@host/…`, `https://ghp_token@github.com/…`) is hidden in the lists and in the messages
//! of errors, which git often fills with the address.

/// The text with the secret of every address in it replaced by `***`.
///
/// - `http`, `https`, `ftp` and `ftps`: a password after a colon becomes `***`; with no colon the whole user is
///   taken for a token and becomes `***`.
/// - Any other scheme (`ssh://git@host`, `git://…`): the user name stays (it is not a secret); only a password
///   after a colon is hidden.
/// - The addresses without a scheme (`git@github.com:user/repo`) have nothing to hide and are left alone.
pub fn mask_credentials(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("://") {
        let (before, after) = rest.split_at(at + 3);
        out.push_str(before);
        let scheme: String = before[..before.len() - 3]
            .chars()
            .rev()
            .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<String>()
            .to_ascii_lowercase();
        let end = after
            .find(|c: char| {
                c == '/'
                    || c == '?'
                    || c == '#'
                    || c.is_whitespace()
                    || matches!(c, '\'' | '"' | '<' | '>' | ')')
            })
            .unwrap_or(after.len());
        let (authority, tail) = after.split_at(end);
        match authority.rfind('@') {
            Some(i) => {
                let (userinfo, host) = (&authority[..i], &authority[i + 1..]);
                let web = matches!(scheme.as_str(), "http" | "https" | "ftp" | "ftps");
                match userinfo.split_once(':') {
                    Some((user, _)) => {
                        out.push_str(user);
                        out.push_str(":***@");
                    }
                    None if web => out.push_str("***@"),
                    None => {
                        out.push_str(userinfo);
                        out.push('@');
                    }
                }
                out.push_str(host);
            }
            None => out.push_str(authority),
        }
        rest = tail;
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::mask_credentials as m;

    #[test]
    fn a_password_is_hidden() {
        assert_eq!(
            m("https://ada:s3cret@example.com/x.git"),
            "https://ada:***@example.com/x.git"
        );
        assert_eq!(m("ssh://git:pw@host:22/repo"), "ssh://git:***@host:22/repo");
    }

    #[test]
    fn a_token_used_as_the_user_is_hidden_on_the_web_only() {
        assert_eq!(
            m("https://ghp_abc123@github.com/o/r.git"),
            "https://***@github.com/o/r.git"
        );
        assert_eq!(
            m("ssh://git@github.com/o/r.git"),
            "ssh://git@github.com/o/r.git"
        );
        assert_eq!(m("git://host/repo"), "git://host/repo");
    }

    #[test]
    fn what_has_nothing_to_hide_is_left_as_it_is() {
        for s in [
            "git@github.com:user/repo.git",
            "https://example.com/a@b",
            "/home/ada/repo",
            "no address here",
            "",
            "://",
        ] {
            assert_eq!(m(s), s, "{s:?}");
        }
    }

    #[test]
    fn an_address_inside_a_message_and_several_of_them() {
        assert_eq!(
            m("fatal: unable to access 'https://ada:pw@host/r.git/': The requested URL returned error: 403"),
            "fatal: unable to access 'https://ada:***@host/r.git/': The requested URL returned error: 403"
        );
        assert_eq!(
            m("a https://u:p@h1/x and https://tok@h2/y."),
            "a https://u:***@h1/x and https://***@h2/y."
        );
        // The password may hold an @ of its own: the last one ends the user information.
        assert_eq!(m("https://u:p@ss@host/r"), "https://u:***@host/r");
    }

    #[test]
    fn the_scheme_is_read_in_any_case() {
        assert_eq!(m("HTTPS://tok@host/r"), "HTTPS://***@host/r");
    }
}
