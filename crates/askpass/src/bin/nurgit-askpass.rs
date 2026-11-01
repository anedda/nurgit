//! The program git runs to ask a question, when it is not the app itself (tests, and a fallback).

fn main() {
    let args: Vec<String> = std::env::args().collect();
    std::process::exit(nurgit_askpass::run_helper_from_env(&args).unwrap_or(2));
}
