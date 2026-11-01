//! `nurgit-testrepo <kind> <dir>`: creates a test repository by hand, to try the app on it.
//! Kinds: `empty`, `linear` (3 commits), `branch` (main with 3 commits plus a `feature` branch).

use std::path::Path;
use std::process::ExitCode;

use nurgit_testrepo::TestRepo;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [kind, dir] = match args.as_slice() {
        [kind, dir] => [kind.as_str(), dir.as_str()],
        _ => {
            eprintln!("Usage: nurgit-testrepo <empty|linear|branch> <dir>");
            return ExitCode::from(2);
        }
    };
    let dir = Path::new(dir);
    if dir.exists()
        && dir
            .read_dir()
            .map(|mut d| d.next().is_some())
            .unwrap_or(true)
    {
        eprintln!("{} exists and is not empty", dir.display());
        return ExitCode::FAILURE;
    }
    match kind {
        "empty" => {
            TestRepo::create_in(dir);
        }
        "linear" | "branch" => {
            // The repository is built in a temporary folder and then copied: the builders above own their folder.
            let built = if kind == "linear" {
                TestRepo::linear(3)
            } else {
                TestRepo::with_branch()
            };
            if let Err(e) = copy_dir(built.path(), dir) {
                eprintln!("copy failed: {e}");
                return ExitCode::FAILURE;
            }
        }
        other => {
            eprintln!("Unknown kind: {other}");
            return ExitCode::from(2);
        }
    }
    println!("{}", dir.display());
    ExitCode::SUCCESS
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}
