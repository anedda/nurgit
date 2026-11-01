//! How a password gets from git to the user and back, with no terminal.
//!
//! Git (and ssh) run the program named in `GIT_ASKPASS` / `SSH_ASKPASS` with the question as the only argument
//! and read the answer from its output. That program is NurGit itself (or `nurgit-askpass`, the same thing alone):
//! it connects to a server that the app keeps listening on `127.0.0.1`, sends the question, and prints the answer.
//! The server hands the question to the interface (a dialog) through a function the app provides.
//!
//! The server accepts only connections that know the token, which is random and lives in the environment of the
//! git process only, so other programs on the machine cannot make the app show dialogs or read answers.
//!
//! Protocol, one line each way: `token TAB question [TAB context] LF` and `OK TAB answer LF` or `CANCEL LF`,
//! with backslash, tab, carriage return and line feed escaped as `\\`, `\t`, `\r`, `\n`.
//! The context says what the question is about (the repository of the operation): git passes the environment on to
//! the helper, so the app puts it there when it starts the operation.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

/// Set in the environment of git when the server is listening; its presence makes the program act as the helper.
pub const ENV_PORT: &str = "NURGIT_ASKPASS_PORT";
pub const ENV_TOKEN: &str = "NURGIT_ASKPASS_TOKEN";
/// Optional: what the operation is about (the repository), sent along with every question of that git process.
pub const ENV_CONTEXT: &str = "NURGIT_ASKPASS_CONTEXT";

/// Answers a question, given with its context (empty if none): `None` means the user cancelled.
pub type Handler = Arc<dyn Fn(&str, &str) -> Option<String> + Send + Sync>;

const MAX_LINE: u64 = 64 * 1024;

/// How the server defends itself from a connection that does not behave: the helper of git sends its line at once, so
/// one that stays silent is not it. The wait for the answer of the user is not limited here (the app does it).
#[derive(Debug, Clone, Copy)]
struct Limits {
    /// The most that the line of the request (and the writing of the answer) may take.
    io_timeout: Duration,
    /// The most connections served at the same time; the others are closed at once.
    max_connections: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            io_timeout: Duration::from_secs(5),
            max_connections: 16,
        }
    }
}

/// One connection being served: counted while it lives.
struct Active(Arc<AtomicUsize>);

impl Active {
    /// Counts a new connection, unless `max` are being served already.
    fn enter(count: &Arc<AtomicUsize>, max: usize) -> Option<Active> {
        let before = count.fetch_add(1, Ordering::SeqCst);
        if before >= max {
            count.fetch_sub(1, Ordering::SeqCst);
            return None;
        }
        Some(Active(count.clone()))
    }
}

impl Drop for Active {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            '\n' => out.push_str("\\n"),
            c => out.push(c),
        }
    }
    out
}

fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some('n') => out.push('\n'),
            Some('\\') => out.push('\\'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

fn random_token() -> String {
    // 16 bytes from the operating system's random generator.
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).expect("the operating system has no random numbers");
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The question is for a secret (a password, a passphrase) and what is typed must not show.
/// Everything is secret except the ones that are known not to be: a user name, a yes/no about a host key.
pub fn is_secret(prompt: &str) -> bool {
    let p = prompt.trim().to_lowercase();
    !(p.starts_with("username")
        || p.starts_with("user name")
        || p.contains("(yes/no")
        || p.contains("fingerprint")
        || p.contains("continue connecting"))
}

/// The server the app keeps while it works. Dropping it stops it.
pub struct Server {
    port: u16,
    token: String,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Server {
    /// Starts listening on a free port of `127.0.0.1`. Every question is passed to `handler`, one thread per
    /// connection, so a dialog that waits for the user does not block the others.
    pub fn start(handler: Handler) -> io::Result<Server> {
        Self::start_with(handler, Limits::default())
    }

    fn start_with(handler: Handler, limits: Limits) -> io::Result<Server> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let port = listener.local_addr()?.port();
        let token = random_token();
        let stop = Arc::new(AtomicBool::new(false));
        let active = Arc::new(AtomicUsize::new(0));
        let thread = {
            let (token, stop) = (token.clone(), stop.clone());
            thread::spawn(move || {
                for conn in listener.incoming() {
                    if stop.load(Ordering::SeqCst) {
                        break;
                    }
                    let Ok(conn) = conn else { continue };
                    // Over the limit the connection is closed at once, without a thread.
                    let Some(slot) = Active::enter(&active, limits.max_connections) else {
                        continue;
                    };
                    let (handler, token) = (handler.clone(), token.clone());
                    thread::spawn(move || {
                        let _slot = slot;
                        let _ = serve(conn, &token, &handler, limits.io_timeout);
                    });
                }
            })
        };
        Ok(Server {
            port,
            token,
            stop,
            thread: Some(thread),
        })
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    /// What git needs in its environment so that its questions come here. `helper` is the program to run:
    /// the app's own executable (see `run_helper_from_env`).
    pub fn env(&self, helper: &Path) -> Vec<(String, String)> {
        let helper = helper.to_string_lossy().into_owned();
        vec![
            ("GIT_ASKPASS".into(), helper.clone()),
            ("SSH_ASKPASS".into(), helper),
            // Without this, ssh uses the askpass program only when it has no terminal and a DISPLAY.
            ("SSH_ASKPASS_REQUIRE".into(), "force".into()),
            (ENV_PORT.into(), self.port.to_string()),
            (ENV_TOKEN.into(), self.token.clone()),
        ]
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        // `accept` is waiting: a connection wakes it up and it sees the flag.
        let _ = TcpStream::connect(SocketAddr::from((Ipv4Addr::LOCALHOST, self.port)));
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn serve(conn: TcpStream, token: &str, handler: &Handler, io_timeout: Duration) -> io::Result<()> {
    // A connection that sends nothing (or sends it slowly) does not keep a thread for ever.
    conn.set_read_timeout(Some(io_timeout))?;
    conn.set_write_timeout(Some(io_timeout))?;
    let mut line = String::new();
    BufReader::new((&conn).take(MAX_LINE)).read_line(&mut line)?;
    let line = line.trim_end_matches(['\n', '\r']);
    let Some((got, rest)) = line.split_once('\t') else {
        return Ok(());
    };
    if got != token {
        return Ok(()); // no answer, not even an error: it is not our helper
    }
    let (question, context) = rest.split_once('\t').unwrap_or((rest, ""));
    let reply = match handler(&unescape(question), &unescape(context)) {
        Some(answer) => format!("OK\t{}\n", escape(&answer)),
        None => "CANCEL\n".to_string(),
    };
    (&conn).write_all(reply.as_bytes())
}

/// Asks the server a question and waits for the answer (`None`: the user cancelled).
pub fn ask(port: u16, token: &str, question: &str) -> io::Result<Option<String>> {
    ask_in(port, token, question, "")
}

/// Like `ask`, saying what the question is about.
pub fn ask_in(port: u16, token: &str, question: &str, context: &str) -> io::Result<Option<String>> {
    let conn = TcpStream::connect(SocketAddr::from((Ipv4Addr::LOCALHOST, port)))?;
    (&conn)
        .write_all(format!("{token}\t{}\t{}\n", escape(question), escape(context)).as_bytes())?;
    let mut line = String::new();
    BufReader::new((&conn).take(MAX_LINE)).read_line(&mut line)?;
    let line = line.trim_end_matches(['\n', '\r']);
    if line.is_empty() {
        return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "no answer"));
    }
    match line.split_once('\t') {
        Some(("OK", answer)) => Ok(Some(unescape(answer))),
        _ if line == "CANCEL" => Ok(None),
        _ => Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "unexpected answer",
        )),
    }
}

/// For the `main` of the program git runs: if the environment says it was started by git for a question,
/// asks it, prints the answer and returns the exit code (0 answered, 1 cancelled or failed); otherwise `None`
/// and the program starts normally. `args` are the command line arguments, the question being the second.
pub fn run_helper_from_env(args: &[String]) -> Option<i32> {
    let port: u16 = std::env::var(ENV_PORT).ok()?.parse().ok()?;
    let token = std::env::var(ENV_TOKEN).ok()?;
    let question = args.get(1).map(String::as_str).unwrap_or("");
    let context = std::env::var(ENV_CONTEXT).unwrap_or_default();
    Some(match ask_in(port, &token, question, &context) {
        Ok(Some(answer)) => {
            let mut out = io::stdout();
            if writeln!(out, "{answer}").and_then(|_| out.flush()).is_ok() {
                0
            } else {
                1
            }
        }
        Ok(None) => 1,
        Err(e) => {
            eprintln!("nurgit-askpass: {e}");
            1
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escaping_round_trips() {
        for s in [
            "",
            "plain",
            "a\tb",
            "line\nbreak\r\n",
            "back\\slash",
            "\\n is not a newline",
            "ünï ✓",
            "trailing\\",
        ] {
            assert_eq!(unescape(&escape(s)), s, "{s:?}");
            assert!(!escape(s).contains(['\n', '\r', '\t']));
        }
    }

    #[test]
    fn secrets() {
        assert!(is_secret("Password for 'https://alice@host': "));
        assert!(is_secret(
            "Enter passphrase for key '/home/a/.ssh/id_ed25519': "
        ));
        assert!(is_secret("anything else"));
        assert!(!is_secret("Username for 'https://host': "));
        assert!(!is_secret(
            "Are you sure you want to continue connecting (yes/no/[fingerprint])? "
        ));
    }

    fn answering() -> Handler {
        Arc::new(|_question, _context| Some("yes".to_string()))
    }

    /// The server closed the connection: reading gives the end, not a wait.
    fn is_closed_by_server(conn: &mut TcpStream, within: Duration) -> bool {
        conn.set_read_timeout(Some(within)).unwrap();
        let mut byte = [0u8; 1];
        matches!(conn.read(&mut byte), Ok(0))
    }

    #[test]
    fn a_connection_that_sends_nothing_is_closed_after_the_time_allowed() {
        let limits = Limits {
            io_timeout: Duration::from_millis(200),
            max_connections: 16,
        };
        let server = Server::start_with(answering(), limits).unwrap();
        let mut silent = TcpStream::connect((Ipv4Addr::LOCALHOST, server.port())).unwrap();
        let started = std::time::Instant::now();
        assert!(is_closed_by_server(&mut silent, Duration::from_secs(5)));
        assert!(
            started.elapsed() < Duration::from_secs(3),
            "{:?}",
            started.elapsed()
        );
        // The server goes on: a real question is answered.
        let answer = ask(server.port(), &server.token, "Password: ").unwrap();
        assert_eq!(answer.as_deref(), Some("yes"));
    }

    #[test]
    fn over_the_limit_connections_are_closed_at_once_and_the_room_comes_back() {
        let limits = Limits {
            io_timeout: Duration::from_secs(30),
            max_connections: 2,
        };
        let server = Server::start_with(answering(), limits).unwrap();
        let connect = || TcpStream::connect((Ipv4Addr::LOCALHOST, server.port())).unwrap();
        let (first, second) = (connect(), connect());
        let mut third = connect();
        let started = std::time::Instant::now();
        assert!(is_closed_by_server(&mut third, Duration::from_secs(5)));
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "not at once: {:?}",
            started.elapsed()
        );
        // When the two silent ones go away, there is room again.
        drop((first, second));
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        let answer = loop {
            match ask(server.port(), &server.token, "Password: ") {
                Ok(a) => break a,
                Err(_) if std::time::Instant::now() < deadline => {
                    thread::sleep(Duration::from_millis(50))
                }
                Err(e) => panic!("no room after the others left: {e}"),
            }
        };
        assert_eq!(answer.as_deref(), Some("yes"));
    }

    #[test]
    fn the_count_of_connections_goes_down_when_one_ends() {
        let count = Arc::new(AtomicUsize::new(0));
        let a = Active::enter(&count, 2).unwrap();
        let _b = Active::enter(&count, 2).unwrap();
        assert!(Active::enter(&count, 2).is_none());
        assert_eq!(
            count.load(Ordering::SeqCst),
            2,
            "a refused one is not counted"
        );
        drop(a);
        assert!(Active::enter(&count, 2).is_some());
    }

    #[test]
    fn tokens_differ() {
        assert_ne!(random_token(), random_token());
        assert_eq!(random_token().len(), 32);
    }
}
