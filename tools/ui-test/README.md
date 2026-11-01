# UI test

The real interface in Chromium, with a simulated Tauri bridge. `./scripts/dev.sh ui` runs it in the container.

- `fixgen` (`tools/fixgen`) builds a repository with every kind of change and asks the Rust code for the status and
  the diff of each file: the fixture is what the app would receive from real git output.
- `ui_test.py` starts the browser and the page, then runs the areas; `bridge.py` is the simulated Tauri bridge (it
  answers the app's commands with the fixture); `support.py` has `check` and the helpers; screenshots go to `out/shots`.
- `areas/` has one module for each part of the app, each with `run(env)`: staging, history, blame, sidebar, menus,
  branches, analysis, repo (name and email, tags, stashes), compare, commit_menu, remotes, merge, files, start, tabs.
  Every area gets a page of its own, with the repository open in the Changes view and the bridge in its first state, so
  none depends on what another did; the names of the checks stay the same.
  `./scripts/dev.sh ui --only history` runs one area (and the opening of the repository, which is checked first).

Not covered: the real window, the native "open folder" dialog, Tauri permissions, rendering in WebKitGTK/WebView2/WKWebView.
Those are tried by hand at every milestone. `out/` is not committed.
