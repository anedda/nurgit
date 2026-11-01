//! The helper with the real git: `git credential fill`, and a request to a web server that asks for a password.

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use nurgit_askpass::{ask, ask_in, Handler, Server, ENV_CONTEXT, ENV_PORT, ENV_TOKEN};

fn helper() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_nurgit-askpass"))
}

fn git(server: &Server, args: &[&str], input: &str) -> (bool, String, String) {
    let mut cmd = Command::new("git");
    cmd.args(["-c", "credential.helper="])
        .args(args)
        .env("LC_ALL", "C")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env(
            "GIT_CONFIG_GLOBAL",
            if cfg!(windows) { "NUL" } else { "/dev/null" },
        )
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (k, v) in server.env(&helper()) {
        cmd.env(k, v);
    }
    let mut child = cmd.spawn().expect("git");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn recording(
    answers: &'static [(&'static str, &'static str)],
) -> (Handler, Arc<Mutex<Vec<String>>>) {
    let asked = Arc::new(Mutex::new(Vec::new()));
    let log = asked.clone();
    let handler: Handler = Arc::new(move |q: &str, _: &str| {
        log.lock().unwrap().push(q.to_string());
        answers
            .iter()
            .find(|(start, _)| q.starts_with(start))
            .map(|(_, a)| a.to_string())
    });
    (handler, asked)
}

#[test]
fn questions_reach_the_handler_and_answers_come_back() {
    let (handler, asked) = recording(&[("Name", "multi\nline\tanswer")]);
    let server = Server::start(handler).unwrap();
    let token = server
        .env(&helper())
        .into_iter()
        .find(|(k, _)| k == ENV_TOKEN)
        .unwrap()
        .1;
    assert_eq!(
        ask(server.port(), &token, "Name? ").unwrap().as_deref(),
        Some("multi\nline\tanswer")
    );
    assert_eq!(
        ask(server.port(), &token, "Other").unwrap(),
        None,
        "the handler said cancel"
    );
    assert_eq!(*asked.lock().unwrap(), ["Name? ", "Other"]);
}

#[test]
fn a_connection_without_the_token_gets_nothing() {
    let (handler, asked) = recording(&[("", "x")]);
    let server = Server::start(handler).unwrap();
    assert!(ask(server.port(), "wrong-token", "Password: ").is_err());
    assert!(
        asked.lock().unwrap().is_empty(),
        "the handler was never called"
    );
}

#[test]
fn the_server_stops_when_dropped() {
    let (handler, _) = recording(&[]);
    let server = Server::start(handler).unwrap();
    let port = server.port();
    drop(server);
    // The tests of this file run side by side: another one may take the freed port for a moment. What matters is that
    // the port is not served by this server any more, so a few tries are allowed.
    let closed = (0..40).any(|_| {
        let refused = TcpStream::connect(("127.0.0.1", port)).is_err();
        if !refused {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        refused
    });
    assert!(
        closed,
        "the port is still answering after the server was dropped"
    );
}

#[test]
fn the_environment_names_the_helper_and_the_server() {
    let (handler, _) = recording(&[]);
    let server = Server::start(handler).unwrap();
    let env = server.env(&helper());
    let get = |k: &str| env.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
    assert_eq!(
        get("GIT_ASKPASS"),
        Some(helper().to_string_lossy().into_owned())
    );
    assert_eq!(get("SSH_ASKPASS"), get("GIT_ASKPASS"));
    assert_eq!(get("SSH_ASKPASS_REQUIRE").as_deref(), Some("force"));
    assert_eq!(get(ENV_PORT), Some(server.port().to_string()));
}

#[test]
fn git_credential_fill_asks_for_the_user_name_and_the_password() {
    let (handler, asked) = recording(&[("Username", "alice"), ("Password", "s3cret")]);
    let server = Server::start(handler).unwrap();
    let (ok, out, err) = git(
        &server,
        &["credential", "fill"],
        "protocol=https\nhost=example.invalid\n\n",
    );
    assert!(ok, "{err}");
    assert!(out.contains("username=alice\n"), "{out}");
    assert!(out.contains("password=s3cret\n"), "{out}");
    let asked = asked.lock().unwrap();
    assert_eq!(asked.len(), 2, "{asked:?}");
    assert!(
        asked[0].starts_with("Username for 'https://example.invalid"),
        "{asked:?}"
    );
    assert!(
        asked[1].starts_with("Password for 'https://alice@example.invalid"),
        "{asked:?}"
    );
}

#[test]
fn cancelling_makes_git_fail_instead_of_hanging() {
    let (handler, _) = recording(&[]);
    let server = Server::start(handler).unwrap();
    let (ok, _, _) = git(
        &server,
        &["credential", "fill"],
        "protocol=https\nhost=example.invalid\n\n",
    );
    assert!(!ok);
}

/// A web server that asks for a password (HTTP Basic) and remembers what came back. Answers 404 after that.
fn password_server() -> (u16, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = seen.clone();
    std::thread::spawn(move || {
        for conn in listener.incoming().flatten() {
            let log = log.clone();
            std::thread::spawn(move || {
                conn.set_read_timeout(Some(Duration::from_secs(10)))
                    .unwrap();
                let mut reader = BufReader::new(conn.try_clone().unwrap());
                let mut conn = conn;
                let mut auth = None;
                let mut first = true;
                loop {
                    let mut line = String::new();
                    if reader.read_line(&mut line).unwrap_or(0) == 0 {
                        return;
                    }
                    if line == "\r\n" {
                        break;
                    }
                    if !first && line.to_lowercase().starts_with("authorization:") {
                        auth = Some(line[14..].trim().to_string());
                    }
                    first = false;
                }
                let reply = match auth {
                    None => "HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Basic realm=\"test\"\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                    Some(a) => {
                        log.lock().unwrap().push(a);
                        "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                    }
                };
                let _ = conn.write_all(reply.as_bytes());
            });
        }
    });
    (port, seen)
}

#[test]
fn a_web_server_asking_for_a_password_gets_what_the_user_typed() {
    let (port, seen) = password_server();
    let (handler, asked) = recording(&[("Username", "alice"), ("Password", "s3cret")]);
    let server = Server::start(handler).unwrap();
    let url = format!("http://127.0.0.1:{port}/repo.git");
    let (ok, _, _) = git(&server, &["ls-remote", &url], "");
    assert!(!ok, "the server has no repository: 404");
    // "alice:s3cret" in base64: what git sent after the user answered.
    assert_eq!(*seen.lock().unwrap(), ["Basic YWxpY2U6czNjcmV0"]);
    assert_eq!(asked.lock().unwrap().len(), 2);
}

#[test]
fn the_context_travels_with_the_question() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = seen.clone();
    let handler: Handler = Arc::new(move |q: &str, ctx: &str| {
        log.lock().unwrap().push((q.to_string(), ctx.to_string()));
        None
    });
    let server = Server::start(handler).unwrap();
    let token = server
        .env(&helper())
        .into_iter()
        .find(|(k, _)| k == ENV_TOKEN)
        .unwrap()
        .1;
    ask_in(server.port(), &token, "Q1", "/home/u/repo\twith tab").unwrap();
    ask(server.port(), &token, "Q2").unwrap();
    assert_eq!(
        *seen.lock().unwrap(),
        [
            ("Q1".to_string(), "/home/u/repo\twith tab".to_string()),
            ("Q2".to_string(), String::new())
        ]
    );
}

#[test]
fn the_helper_started_by_git_sends_the_context_of_its_environment() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = seen.clone();
    let handler: Handler = Arc::new(move |_: &str, ctx: &str| {
        log.lock().unwrap().push(ctx.to_string());
        None
    });
    let server = Server::start(handler).unwrap();
    let mut cmd = Command::new("git");
    cmd.args(["-c", "credential.helper=", "credential", "fill"])
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env(
            "GIT_CONFIG_GLOBAL",
            if cfg!(windows) { "NUL" } else { "/dev/null" },
        )
        .env(ENV_CONTEXT, "/work/project")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (k, v) in server.env(&helper()) {
        cmd.env(k, v);
    }
    let mut child = cmd.spawn().unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"protocol=https\nhost=example.invalid\n\n")
        .unwrap();
    let _ = child.wait_with_output().unwrap();
    assert_eq!(*seen.lock().unwrap(), ["/work/project"]);
}
