# <img src="app-icon.png" alt="" width="40" height="40" align="absmiddle"> NurGit

[![CI](https://github.com/anedda/nurgit/actions/workflows/ci.yml/badge.svg)](https://github.com/anedda/nurgit/actions/workflows/ci.yml)

A light, essential, cross-platform graphical Git client for Linux, macOS and Windows.

Every operation runs the installed `git` as a process, so your Git configuration, hooks and credential helpers apply. Built with [Tauri 2](https://tauri.app), Rust, React and TypeScript.

> **About this project.** NurGit is an experiment in building software with an AI coding assistant.

> **Status: early development (0.1.0).** macOS and Windows are built and tested by the CI, but have had little manual testing.

## Features

- **Changes**: stage and unstage files, hunks and single lines; commit and amend; discard; conflicts resolved block by block.
- **History**: a graph with the same lanes as `git log --graph`, served by windows so a repository of 100 000 commits stays fast; search by message, author, id or content; compare two commits or select a range; blame; the history of a file.
- **Commit detail**: message, people, hash, parents, the branches and tags that contain it, its changes and blame.
- **Branches, tags, stashes, remotes**: a sidebar with groups by prefix; menus on branches and commits (switch, create, rename, delete, merge, rebase, interactive rebase, cherry-pick, revert, reset, copy); reflog.
- **Submodules**: listed in the sidebar with their state; download, update (to the recorded commit or to the latest on the server), add, remove, open in a tab; a change of a submodule shows the commits it brings.
- **Network**: fetch, pull (fast-forward, merge or rebase), push (with `--force-with-lease`), delete on the server, cancel. Passwords and passphrases are asked through a dialog (`GIT_ASKPASS`).
- **Analysis** of the repository, in five pages: overview, code health (hotspots, files that change together, complexity), size (what weighs the most, and since when), process (activity by month, branches, commit habits) and hygiene (merged or gone branches, names that break on other systems, generated or huge files).
- **Tabs**: one repository per tab, a home page with the recent ones, automatic refresh when files change.
- English and Italian, light and dark theme.

## Requirements

- **Git 2.43.0 or newer** installed and on the `PATH` (or chosen in the settings).
- **Linux**: WebKitGTK 4.1 (the AppImage also needs FUSE).
- **Windows**: the WebView2 runtime, already on Windows 10 and 11.
- **macOS**: nothing, it uses the system webview.

## Install

<!-- TODO: link to the releases page once there is a release (AppImage, .deb, .rpm, macOS, Windows). -->

For now, build it from source (below).

## Build from source

Nothing to install except [Podman](https://podman.io) (or Docker):

```bash
./scripts/build-linux.sh    # tests, then AppImage, .deb and .rpm in ./out
```

Without a container you need Rust, Node 20+ and the [Tauri prerequisites](https://tauri.app/start/prerequisites/) for your system:

```bash
npm install
npm run tauri build
```

## Limits

- The interactive rebase offers pick, reword, squash, fixup and drop. It has no `--onto` and no `edit`, and it does not keep merge commits (`--rebase-merges`): they are flattened.
- A file whose side is larger than 2 MB is not compared, and the text preview of a file stops at 1 MB.
- Blame stops at 50 000 lines, the history of a file at 1000 commits and the reflog at 1000 entries.
- The analysis reads up to 200 000 commits.
- A tag that is already on the server on another commit is not moved by a push: delete it on the server first.

## Settings

Everything is kept in `~/.nurgit/` (`%USERPROFILE%\.nurgit` on Windows), as plain JSON files you can read and copy. Set `NURGIT_CONFIG_DIR` to use another folder.

| File | What is in it |
|---|---|
| `programs.json` | The programs used (`git` and the editor). Changing them in the app asks for a confirmation from the system. |
| `settings.json` | Theme, language, diff view and its options, external diff tool. |
| `recents.json` | The repositories opened last, for the start page. |
| `state.json` | The sizes of the sidebar, the list of commits and the lists of files, and the folders of the sidebar opened or closed by hand. |

A file that cannot be read is copied to `<name>.bak` before it is replaced, and one that cannot be copied is left alone (the window says so). What an earlier version kept in the storage of the application window is brought to these files the first time.

## Development

```bash
./scripts/dev.sh check              # fmt, ESLint, tsc, vitest, clippy, Rust tests (same as the CI)
./scripts/dev.sh ui [--only area]   # UI test in Chromium, with fixtures made from real git output
./scripts/dev.sh gui [port]         # the full app on your X11 desktop (dev server on 1430, or the port given)
./scripts/dev.sh shell              # a shell in the container
```

Rust, Node, the webview libraries, Git 2.43.0 and Chromium all live in the container image. Without a container: `cargo test`, `npm install`, `npm test`, `npm run tauri dev`.

### Layout

| Path | What it is |
| --- | --- |
| `crates/git` | runs `git`, parses its output, models and coded errors (no dependency on Tauri or the UI) |
| `crates/diff`, `crates/graph`, `crates/watch`, `crates/askpass` | diff engine, graph lanes, file watching, password helper |
| `src-tauri` | thin Tauri commands over the crates |
| `src` | the React UI (`src/api` is the only place that talks to Rust) |
| `tools` | test repositories, fixtures and the UI test |

## Contributing

Issues and pull requests are welcome. Please run `./scripts/dev.sh check` before sending a change.

## Screenshots

![The NurGit Home](docs/images/home-dark.png)

![History and commit detail](docs/images/history-dark.png)

![Analysis: overview](docs/images/analysis-dark.png)

## License

Copyright © 2026 Valentino Anedda.

GNU General Public License, version 3 or (at your option) any later version: see [LICENSE](LICENSE). The components NurGit uses and their licenses are listed in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
