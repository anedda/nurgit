"""UI test in Chromium: the real interface (built with Vite) with a simulated Tauri bridge.

The commands of the app are answered with a fixture made by `nurgit-fixgen` from a real repository:
the status, the diffs and the errors are what the Rust code produces from real git output.
What this does NOT cover: the real window, the native dialog, the permissions of Tauri (see CLAUDE.md).

Usage: python3 tools/ui-test/ui_test.py --fixture fixture.json --url http://localhost:4173/ [--shots DIR]
"""
import argparse
import json
import os
import re
import sys
import types

from playwright.sync_api import expect, sync_playwright

from areas import analysis, blame, branches, commit_files, commit_menu, compare, config_files, files, gitactivity, history, menus, merge, remotes, repo, sidebar, staging, start, tabs, submodules

AREAS = {name: module for name, module in [("staging", staging), ("history", history), ("blame", blame), ("sidebar", sidebar), ("menus", menus), ("branches", branches), ("analysis", analysis), ("repo", repo), ("compare", compare), ("commit_menu", commit_menu), ("commit_files", commit_files), ("config_files", config_files), ("remotes", remotes), ("gitactivity", gitactivity), ("merge", merge), ("files", files), ("start", start), ("tabs", tabs), ("submodules", submodules)]}
from bridge import BRIDGE
from support import _assert_equal, assert_true, calls, check, failures  # noqa: F401



def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--fixture", required=True)
    ap.add_argument("--url", default="http://localhost:4173/")
    ap.add_argument("--shots")
    ap.add_argument("--only", help="run only this area (%s) after the opening of the repository" % ", ".join(AREAS))
    args = ap.parse_args()
    fixture = json.load(open(args.fixture))
    files_paths = [f["path"] for f in fixture["files"]]
    # A long file with one change in the middle: the unchanged stretches around it are folded.
    def cell(n, text):
        return {"number": n, "text": text}
    long_rows = [{"kind": "equal", "left": cell(n, f"line {n}"), "right": cell(n, f"line {n}")} for n in range(1, 16)]
    long_rows.append({"kind": "changed", "left": cell(16, "old"), "right": cell(16, "new")})
    long_rows += [{"kind": "equal", "left": cell(n, f"line {n}"), "right": cell(n, f"line {n}")} for n in range(17, 32)]
    long_diff = dict(fixture["diffs"]["unstaged:src/App.tsx"])
    long_diff.update(rows=long_rows, hunks=[{"kind": "changed", "start": 15, "end": 16, "leftAt": 15, "rightAt": 15}], token="longtoken", stats={"changed": 1, "equal": 30, "leftOnly": 0, "rightOnly": 0})
    bridge = BRIDGE % json.dumps(fixture)
    # The window of the app has the policy of `tauri.conf.json`: the page is served with it here, and any violation fails the test.
    csp = json.load(open(os.path.join(os.path.dirname(__file__), "..", "..", "src-tauri", "tauri.conf.json")))["app"]["security"]["csp"]
    csp_served = []
    # The script errors of every page of every area: one check at the end looks at them all.
    errors = []
    watch_csp = "document.addEventListener('securitypolicyviolation', (e) => { (window.__csp = window.__csp || []).push(e.violatedDirective + ' ' + e.blockedURI); });"

    with sync_playwright() as p:
        browser = p.chromium.launch()

        def new_page(locale="en-US", scheme="light"):
            ctx = browser.new_context(viewport={"width": 1280, "height": 760}, locale=locale, color_scheme=scheme, timezone_id="Europe/Rome", permissions=["clipboard-read", "clipboard-write"])
            def with_csp(route, request=None):
                response = route.fetch()
                csp_served.append(request.url if request else "")
                route.fulfill(response=response, headers={**response.headers, "content-security-policy": csp})
            ctx.route(re.compile(r"^" + re.escape(args.url) + r"(index\.html)?$"), with_csp)
            page = ctx.new_page()
            page.add_init_script(watch_csp)
            page.on("pageerror", lambda e: errors.append(str(e)))
            page.add_init_script(bridge)
            return ctx, page

        ctx, page = new_page()
        page.goto(args.url)
        check("home: shows the git version and the open button", lambda: (
            expect(page.get_by_text("Git 2.43.0 found")).to_be_visible(),
            expect(page.get_by_role("button", name="Open repository…")).to_be_visible(),
        ))
        page.get_by_role("button", name="Open repository…").click()
        page.wait_for_selector(".tabpane:not([hidden]) .workspace")
        check("a repository opens on History, the first tab", lambda: (
            expect(page.locator(".viewtabs:not(.dtabs) button").first).to_have_text("History"),
            expect(page.locator(".viewtabs:not(.dtabs) button.active")).to_have_text("History"),
        ))
        check("changes: the tab says how many files changed (a file staged and changed again counts once)", lambda: (
            expect(page.locator(".viewtabs:not(.dtabs) button", has_text="Changes").locator(".count")).to_have_text(str(len({e["path"] for e in fixture["status"]["entries"]}))),
        ))
        page.locator(".viewtabs:not(.dtabs)").get_by_role("tab", name="Changes").click()

        check("toolbar: repository tab and branch", lambda: (
            expect(page.locator(".repotab.active")).to_have_text("nurdiff"),
            expect(page.locator(".repotab.hometab")).to_have_text("Home"),
            expect(page.locator(".repotab.hometab .x")).to_have_count(0),
            expect(page.locator(".branchchip")).to_contain_text("main"),
        ))
        check("toolbar: fetch, pull and push in one group; stash and branch in another", lambda: (
            expect(page.locator(".toolgroup")).to_have_count(2),
            expect(page.locator(".toolgroup").first.locator(".tool")).to_have_text(["Fetch", "Pull", "Push", ""]),
            expect(page.locator(".toolgroup").first.locator(".tool.splitarrow")).to_have_accessible_name("More ways to push"),
            expect(page.locator(".toolgroup").last.locator(".tool")).to_have_text(["Stash", "Branch"]),
            expect(page.locator(".tool.alone")).to_have_text(["Git log", "Terminal", "Refresh"]),
        ))
        page.locator(".toolbar").get_by_role("button", name="Terminal").click()
        check("toolbar: Terminal opens a terminal in the root of the repository", lambda: (
            _assert_equal(page.evaluate("() => (window.__calls.filter(x => x[0] === 'open_terminal').pop() || [])[1]"), {"repo": fixture["repo"]["root"], "path": ""}),
        ))
        check("lists: staged, changes and untracked with their counts", lambda: (
            expect(page.locator(".fgroup h3")).to_have_text(["Staged 4", "Changes 4", "Untracked 5"]),
        ))
        check("the first file is selected and its diff is shown", lambda: (
            expect(page.locator(".fgroup li.sel")).to_have_count(1),
            expect(page.locator(".difftitle .fpath")).to_have_text("README.md"),
            expect(page.locator(".sl")).to_have_count(5),
            expect(page.locator(".sl.changed")).to_have_count(1),
            expect(page.locator(".sl.rightOnly")).to_have_count(2),
        ))
        if args.shots:
            page.screenshot(path=f"{args.shots}/workspace-readme-light.png")

        def pick(name, group=None):
            scope = page.locator(".fgroup")
            if group:
                scope = scope.filter(has=page.locator("h3", has_text=group))
            scope.get_by_role("button", name=name).first.click()

        pick("App.tsx")
        check("modified file: changed rows with the changed words marked on both sides", lambda: (
            expect(page.locator(".difftitle .fpath")).to_have_text("src/App.tsx"),
            expect(page.locator(".sl.changed")).to_have_count(2),
            expect(page.locator(".sl.changed").first.locator("code").nth(0).locator("mark")).not_to_have_count(0),
            expect(page.locator(".sl.changed").first.locator("code").nth(1).locator("mark")).not_to_have_count(0),
        ))
        if args.shots:
            page.screenshot(path=f"{args.shots}/workspace-app-tsx-light.png")

        pick("piano.md")
        check("staged new file: every line is added, in one column", lambda: (
            expect(page.locator(".ul.add")).to_have_count(4),
            expect(page.locator(".ul:not(.add), .sl")).to_have_count(0),
        ))
        pick("old.txt")
        check("deleted file: every line is removed, in one column", lambda: (
            expect(page.locator(".ul.del")).to_have_count(2),
            expect(page.locator(".ul:not(.del), .sl")).to_have_count(0),
        ))
        pick("renamed.txt")
        check("renamed file: tooltip with the old name, compared with it", lambda: (
            expect(page.locator(".fgroup li.sel")).to_have_attribute("title", "rename-me.txt → renamed.txt"),
            expect(page.locator(".sl")).to_have_count(5),
            expect(page.locator(".sl.changed")).to_have_count(1),
        ))
        pick("both.txt", "Staged")
        check("both.txt staged: HEAD against the index", lambda: expect(page.locator(".sl")).to_have_count(3))
        pick("both.txt", "Changes")
        check("both.txt not staged: the index against the working tree", lambda: (
            expect(page.locator(".sl")).to_have_count(4),
            expect(page.locator(".sl.rightOnly")).to_have_count(1),
        ))
        pick("logo.bin")
        check("binary file is not compared", lambda: expect(page.locator(".changes .diffmsg")).to_contain_text("Binary file"))
        pick("huge.log")
        check("huge file is not compared", lambda: expect(page.locator(".changes .diffmsg")).to_contain_text("too large"))
        pick("crlf.txt")
        check("line endings only: says so", lambda: expect(page.locator(".changes .diffmsg")).to_contain_text("LF → CRLF"))
        pick("ünï cödé.txt")
        check("unicode name with spaces in a folder", lambda: expect(page.locator(".ul.add")).to_have_count(1))

        pick("caf")
        check("name that is not UTF-8: shown with replacement characters, sent back as it came", lambda: (
            expect(page.locator(".difftitle .fpath")).to_have_text("caf\ufffd \ufffd.txt"),
            expect(page.locator(".ul.add")).to_have_count(2),
            _assert_equal(page.evaluate("() => window.__calls.filter(x => x[0] === 'file_diff').pop()[1].path"), "caf\U0010f7e9 \U0010f7ff.txt"),
        ))

        pick("ünï cödé.txt")

        env = types.SimpleNamespace(args=args, browser=browser, csp_served=csp_served, ctx=ctx, errors=errors, files_paths=files_paths, fixture=fixture, long_diff=long_diff, new_page=new_page, page=page, pick=pick)
        ctx.close()
        # Every area has a page of its own, with the repository open and nothing else: it does not depend on the others.
        # (`pick` reads `page` of this function, so it follows the page of the area.)
        for name, area in AREAS.items():
            if args.only not in (None, name):
                continue
            ctx, page = new_page()
            page.goto(args.url)
            page.get_by_role("button", name="Open repository…").click()
            page.wait_for_selector(".tabpane:not([hidden]) .workspace")
            page.locator(".viewtabs:not(.dtabs)").get_by_role("tab", name="Changes").click()
            env.ctx, env.page = ctx, page
            area.run(env)
            try:
                ctx.close()
            except Exception:  # noqa: BLE001 - an area may have closed it already
                pass
        browser.close()

    print(f"\n{len(failures)} failed" if failures else "\nall checks passed")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
