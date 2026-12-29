"""UI test, area `submodules`.

Submodules: the section of the sidebar, downloading, updating, adding, removing, opening, and the change of one.

Every area has a page of its own: `run(env)` takes what it needs from `env`."""
import json

from playwright.sync_api import expect

from support import _assert_equal, assert_true, calls, check, last_call_of, menubar_of


def run(env):
    args = env.args
    fixture = env.fixture
    page = env.page
    last_call = last_call_of(page)
    root = fixture["repo"]["root"]
    sec = page.locator(".sbsec", has=page.locator("h3", has_text="Submodules"))
    item = lambda path: sec.get_by_role("button", name=path, exact=True)
    menu = page.locator(".ctxmenu")
    choose = lambda path, name: (item(path).click(button="right"), menu.get_by_role("menuitem", name=name).click())
    check("submodules: a repository without them has no section", lambda: expect(sec).to_have_count(0))

    a, b, c = "a" * 40, "b" * 40, "c" * 40
    module = lambda path, state, head: {"name": path, "path": path, "url": f"https://example.invalid/{path}.git", "branch": None, "recorded": a, "head": head, "state": state}
    status = json.loads(json.dumps(fixture["status"]))
    status["entries"].append({"path": "libs/moved", "origPath": None, "index": None, "worktree": "modified", "conflict": None, "untracked": False, "submodule": True})
    status["entries"].append({"path": "libs/dirty", "origPath": None, "index": None, "worktree": "modified", "conflict": None, "untracked": False, "submodule": True})
    change = {"kind": "submodule", "from": a, "to": b, "more": False, "listed": True, "dirty": True, "commits": [
        {"oid": b, "subject": "Faster parser", "added": True}, {"oid": c, "subject": "Old way", "added": False}]}
    page.evaluate("""([mods, status, change]) => { window.__submodules = mods; window.__status = status;
        window.__F.diffs['unstaged:libs/moved'] = change;
        window.__F.diffs['unstaged:libs/dirty'] = { ...change, to: change.from, commits: [] }; }""",
        [[module("libs/dirty", "current", a), module("libs/moved", "moved", b), module("libs/new", "missing", None)], status, change])
    page.keyboard.press("F5")
    check("submodules: the sidebar lists them, with a sign for what is not usual", lambda: (
        expect(sec.locator(".sbitem")).to_have_count(3),
        expect(item("libs/dirty").locator(".sbbadge")).to_have_text("●"),
        expect(item("libs/moved").locator(".sbbadge")).to_have_text("≠"),
        expect(item("libs/new").locator(".sbbadge")).to_have_text("↓"),
        expect(item("libs/new").locator("xpath=..")).to_have_attribute("title", "libs/new — not downloaded yet\nhttps://example.invalid/libs/new.git"),
    ))
    note = page.locator(".banner.info", has_text="not downloaded yet")
    check("submodules: nothing is downloaded by itself, a note offers it", lambda: (
        expect(note).to_contain_text("1 submodule is not downloaded yet."),
        _assert_equal(calls(page, "submodule_update"), 0),
    ))

    page.get_by_role("tab", name="Changes").first.click()
    changes = page.locator('.fgroup[data-group="unstaged"]')
    changes.get_by_role("button", name="libs/moved").first.click()
    pane = page.locator(".submodulediff")
    check("submodules: the change of one says from which commit to which, and the commits between", lambda: (
        expect(pane.locator(".smrange")).to_contain_text("aaaaaaa"),
        expect(pane.locator(".smrange")).to_contain_text("bbbbbbb"),
        expect(pane.locator("li.add")).to_contain_text("Faster parser"),
        expect(pane.locator("li.del")).to_contain_text("Old way"),
        expect(pane).to_contain_text("not committed"),
    ))
    if args.shots:
        page.screenshot(path=f"{args.shots}/submodules.png")
    discard = lambda path: (changes.locator("li", has_text=path).hover(), changes.get_by_role("button", name=f"Discard changes: {path}").click())
    n = calls(page, "discard_files")
    discard("libs/dirty")
    check("submodules: what changed inside one is discarded from its own tab, and it is said", lambda: (
        expect(page.locator(".banner.error")).to_contain_text("discarded from its own tab"),
        _assert_equal(calls(page, "discard_files"), n),
    ))
    discard("libs/moved")
    ask = page.get_by_role("alertdialog")
    check("submodules: discarding one at another commit asks before it is taken back", lambda: (
        expect(ask).to_contain_text("is at bbbbbbb"),
        _assert_equal(calls(page, "submodule_update"), 0),
    ))
    ask.get_by_role("button", name="Update").click()
    check("submodules: and then takes back that one only", lambda: (
        expect(item("libs/moved").locator(".sbbadge")).to_have_count(0),
        _assert_equal(last_call("submodule_update"), {"repo": root, "path": "libs/moved"}),
        _assert_equal(calls(page, "discard_files"), n),
    ))

    note.get_by_role("button", name="Download").click()
    check("submodules: Download in the note takes the missing ones, and the note goes", lambda: (
        expect(note).to_have_count(0),
        _assert_equal(last_call("submodule_update"), {"repo": root, "path": "libs/new"}),
        _assert_equal(calls(page, "submodule_update"), 2),
    ))
    choose("libs/new", "Update to the latest on the server")
    check("submodules: the latest of the server is another commit, to be staged", lambda: (
        expect(page.locator(".banner.info")).to_contain_text("stage it to record it"),
        _assert_equal(last_call("submodule_advance"), {"repo": root, "path": "libs/new"}),
        expect(item("libs/new").locator(".sbbadge")).to_have_text("≠"),
    ))
    repo_menu = menubar_of(page)[3]
    repo_menu("Update submodules")
    check("submodules: updating all of them names those that would leave their commit", lambda: expect(ask).to_contain_text("records: libs/new."))
    ask.get_by_role("button", name="Update").click()
    check("submodules: then all are updated in one go", lambda: (
        expect(item("libs/new").locator(".sbbadge")).to_have_count(0),
        _assert_equal(last_call("submodule_update"), {"repo": root, "path": None}),
    ))

    repo_menu("Add submodule…")
    dlg = page.get_by_role("dialog")
    dlg.get_by_label("Address (URL or path)").fill("https://example.invalid/tools.git")
    dlg.get_by_role("button", name="Add").click()
    check("submodules: a new one without a folder takes the name in the address", lambda: (
        expect(page.locator(".banner.info")).to_contain_text("added and staged"),
        _assert_equal(last_call("submodule_add"), {"repo": root, "url": "https://example.invalid/tools.git", "path": "tools"}),
    ))
    choose("libs/dirty", "Remove…")
    expect(ask).to_contain_text("Its folder is deleted")
    ask.get_by_role("button", name="Remove").click()
    check("submodules: removing asks first, then takes it off the list", lambda: (
        expect(sec.locator(".sbitem")).to_have_count(2),
        _assert_equal(last_call("submodule_remove"), {"repo": root, "path": "libs/dirty"}),
    ))
    item("libs/moved").dblclick()
    check("submodules: a double click opens it in a tab of its own", lambda: (
        page.wait_for_function("(p) => window.__calls.some(x => x[0] === 'open_repository' && x[1].path === p)", arg=f"{root}/libs/moved"),
        assert_true(calls(page, "open_repository") >= 2),
    ))
