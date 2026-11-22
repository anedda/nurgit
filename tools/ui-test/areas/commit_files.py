"""UI test, area `commit_files`.

The Files tab of a commit: the files as that commit has them, the ones it changed marked, the same folders and file when
another commit is chosen, and the menu of a file.

Every area has a page of its own: `run(env)` takes what it needs from `env`."""
import json  # noqa: F401
import re  # noqa: F401

from playwright.sync_api import expect  # noqa: F401

from support import _assert_equal, assert_true, calls, check, clipboard_of, last_call_of, menubar_of, open_folders_of  # noqa: F401


def run(env):
    args = env.args  # noqa: F841
    fixture = env.fixture
    page = env.page
    last_call = last_call_of(page)  # noqa: F841
    page.get_by_role("tab", name="History").click()
    page.wait_for_selector(".crow[role=row]")
    rows = page.locator(".crow[role=row]")
    rows.nth(1).click()
    page.wait_for_selector(".commitdetail h3")
    second_oid = fixture["history"]["all"]["rows"][1]["oid"]
    third_oid = fixture["history"]["all"]["rows"][2]["oid"]
    detail = fixture["details"][second_oid]
    changed = [f["path"] for f in detail["files"] if f["status"] != "D"]

    files_tab = page.locator(".dtabs").get_by_role("tab", name="Files")
    check("commit files: the panel has a fourth tab, Files, with its key", lambda: (
        expect(page.locator(".dtabs button")).to_have_text([re.compile("Commit"), re.compile(r"Changes\s*\d*"), "Blame", "Files"]),
        expect(page.locator(".dtabs .keys kbd")).to_have_count(4),
    ))
    check("commit files: nothing is read until the tab is shown", lambda: _assert_equal(calls(page, "commit_files"), 0))
    page.keyboard.press("Control+4")
    page.wait_for_selector(".commitdetail .filesview .frow")
    tree = page.locator(".commitdetail .filesview")
    frow = lambda name: tree.locator(".frow", has=tree.page.locator(".fname", has_text=name))
    check("commit files: Ctrl+4 shows the tree of the commit, read for that commit", lambda: (
        expect(files_tab).to_have_attribute("aria-selected", "true"),
        _assert_equal(last_call("commit_files"), {"repo": fixture["repo"]["root"], "oid": second_oid}),
        expect(tree.locator(".frow[aria-expanded]").first).to_be_visible(),
    ))
    check("commit files: a commit has no date for a file, so there is no date column", lambda: (
        expect(tree.locator(".fcol")).to_have_text(["Name", "Size"]),
        expect(tree.locator(".fdate")).to_have_count(0),
    ))
    check("commit files: there is no button for the file manager, the file is not on the disk", lambda: expect(tree.get_by_role("button", name="Show in file manager")).to_have_count(0))

    # The files the commit changed are marked (the folders are not open: the filter shows what is inside).
    first_oid = fixture["history"]["all"]["rows"][0]["oid"]
    tree.get_by_placeholder("Filter files…").fill("docs")
    check("commit files: the files that commit changed have the letter of what it did to them", lambda: (
        expect(frow("history.txt").locator(".st")).to_have_text("R"),
        expect(frow("i18n.md").locator(".st")).to_have_text("M"),
        expect(frow("piano.md").locator(".st")).to_have_count(0),
    ))
    check("commit files: the option to list only the changed files is there", lambda: expect(tree.get_by_label("Only the files this commit changed")).to_be_visible())
    tree.get_by_label("Only the files this commit changed").check()
    check("commit files: with it on, only those are listed", lambda: (
        expect(tree.locator(".fcount")).to_have_text("2 files"),
        expect(frow("piano.md")).to_have_count(0),
    ))
    tree.get_by_label("Only the files this commit changed").uncheck()

    # A file: its text as that commit has it.
    target = "docs/i18n.md"
    tree.get_by_placeholder("Filter files…").fill("i18n.md")
    frow("i18n.md").click()
    page.wait_for_function("() => (window.__commitFileCalls || 0) > 0")
    check("commit files: a file shows its text, read from the commit", lambda: (
        _assert_equal(last_call("commit_file"), {"repo": fixture["repo"]["root"], "oid": second_oid, "path": target}),
        expect(tree.locator(".fpreview .difftitle b")).to_have_text(target),
    ))

    # Another commit: the same file stays chosen, the list is read again for it.
    trees = calls(page, "commit_files")
    rows.nth(2).click()
    page.wait_for_function("(n) => window.__calls.filter(x => x[0] === 'commit_files').length > n", arg=trees)
    check("commit files: another commit is read again, and the file and the filter stay", lambda: (
        _assert_equal(last_call("commit_files")["oid"], third_oid),
        expect(frow("i18n.md")).to_have_class(re.compile("sel")),
        expect(tree.get_by_placeholder("Filter files…")).to_have_value("i18n.md"),
        _assert_equal(last_call("commit_file")["oid"], third_oid),
    ))
    # A file that the other commit does not have: nothing to show, nothing breaks.
    page.evaluate("([oid, path]) => { window.__trees = { [oid]: window.__F.files.filter((f) => f.path !== path).map((f) => ({ path: f.path, size: f.size, modified: null })) }; }", [first_oid, target])
    rows.nth(0).click()
    page.wait_for_function("(o) => window.__calls.some(x => x[0] === 'commit_files' && x[1].oid === o)", arg=first_oid)
    check("commit files: when the next commit does not have the file, it is not listed and the pane asks to choose one", lambda: (
        expect(frow("i18n.md")).to_have_count(0),
        expect(tree.locator(".fpreview .diffmsg")).to_be_visible(),
    ))

    # The menu of a file and of a folder.
    rows.nth(1).click()
    tree.get_by_placeholder("Filter files…").fill("docs")
    frow("i18n.md").click(button="right")
    check("commit files: the menu of a file offers its history, restoring it and copying its path", lambda: (
        expect(page.locator(".ctxmenu").get_by_role("menuitem")).to_have_text(["File history…", "Restore this version…", "Copy path"]),
    ))
    page.locator(".ctxmenu").get_by_role("menuitem", name="Copy path").click()
    check("commit files: Copy path copies it", lambda: _assert_equal(clipboard_of(page), "docs/i18n.md"))
    tree.locator(".frow[aria-expanded]").first.click(button="right")
    check("commit files: the menu of a folder only copies its path", lambda: expect(page.locator(".ctxmenu").get_by_role("menuitem")).to_have_text(["Copy path"]))
    page.keyboard.press("Escape")
    if args.shots:
        page.locator(".commitdetail").screenshot(path=f"{args.shots}/commit-files.png")
