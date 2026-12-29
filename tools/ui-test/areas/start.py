"""UI test, area `start`.

The start page, clone, a new repository, the recent ones, the settings and About.

Every area runs after the previous ones, on the same page: `run(env)` takes what it needs from `env`."""
import json  # noqa: F401
import re  # noqa: F401

from playwright.sync_api import expect  # noqa: F401

from support import _assert_equal, assert_true, calls, check, clipboard_of, last_call_of, menubar_of, open_folders_of  # noqa: F401


def run(env):
    args = env.args
    fixture = env.fixture
    page = env.page
    last_call = last_call_of(page)
    # --- M7: start page, clone, new repository, recent ones, settings, About --------------------
    page.get_by_role("tab", name="Home", exact=True).click()
    check("start page: clone, new, recent list with the repository just opened", lambda: (
        expect(page.get_by_role("button", name="Clone repository…")).to_be_visible(),
        expect(page.get_by_role("button", name="New repository…")).to_be_visible(),
        expect(page.locator(".recent li")).to_have_count(1),
        expect(page.locator(".recentopen b")).to_have_text("nurdiff"),
    ))
    check("start page: the three ways in say what they do and their keys", lambda: (
        expect(page.locator(".homecard kbd")).to_have_text(["Ctrl+O", "Ctrl+Shift+O", "Ctrl+N"]),
        expect(page.locator(".homecard.primary")).to_contain_text("Open repository…"),
        expect(page.locator(".homecard", has_text="Clone repository…")).to_contain_text("HTTPS or SSH"),
    ))
    check("start page: three tips at the bottom, with the keys written for the system", lambda: (
        expect(page.locator(".tipcard")).to_have_count(3),
        expect(page.locator(".tipcard kbd")).to_have_text(["Ctrl+Enter", "Ctrl+click"]),
        expect(page.locator(".tipcard").first).to_contain_text("Write the message"),
    ))
    check("start page: Clear the list is next to the title of the recent repositories, a framed button", lambda: (
        expect(page.locator(".recenthead").get_by_role("button", name="Clear the list")).to_be_visible(),
        expect(page.locator(".recenthead .clearlist")).not_to_have_css("border-top-style", "none"),
    ))
    check("start page: a recent repository says when it was opened", lambda: expect(page.locator(".recent li").first.locator(".recentdate")).to_have_text(re.compile(r"^Today · \d{2}:\d{2}"))
    )
    page.mouse.move(5, 5)
    check("start page: the × to forget a repository shows only on the row under the pointer", lambda: expect(page.locator(".recent li").first.locator(".recentforget")).to_have_css("opacity", "0"))
    page.locator(".recent li").first.hover()
    check("start page: and on it, in the place of the arrow", lambda: (
        expect(page.locator(".recent li").first.locator(".recentforget")).to_have_css("opacity", "1"),
        expect(page.locator(".recent li").first.locator(".chev")).to_have_css("visibility", "hidden"),
    ))
    if args.shots:
        page.screenshot(path=f"{args.shots}/home-recent-hover.png")
    page.mouse.move(5, 5)
    check("start page: the button of the sidebar is at the left, before the tabs, and switched off", lambda: (
        expect(page.locator(".repotabs .sbtoggle")).to_be_disabled(),
        assert_true(page.locator(".repotabs .sbtoggle").bounding_box()["x"] < page.locator(".repotabs .hometab").bounding_box()["x"]),
    ))
    check("start page: a repository that has a tab is marked Open", lambda: expect(page.locator(".recent li").first.locator(".openbadge")).to_have_text("Open"))
    check("start page: git found is a pill at the bottom, with Settings and About", lambda: (
        expect(page.locator(".gitpill.ok")).to_have_text("Git 2.43.0 found"),
        expect(page.locator(".homefoot .homelinks").get_by_role("button")).to_have_text(["Settings", "About NurGit"]),
    ))
    page.keyboard.press("Control+Shift+O")
    check("start page: Ctrl+Shift+O opens the clone dialog", lambda: expect(page.get_by_role("dialog")).to_be_visible())
    page.keyboard.press("Escape")
    check("start page: Escape closes it", lambda: expect(page.get_by_role("dialog")).to_have_count(0))
    page.locator(".recentopen").click()
    page.wait_for_selector(".tabpane:not([hidden]) .workspace")
    check("recent: opening it goes through open_repository with its path", lambda: _assert_equal(last_call("open_repository")["path"], fixture["repo"]["root"]))
    page.get_by_role("tab", name="Home", exact=True).click()

    page.get_by_role("button", name="Clone repository…").click()
    dlg = page.get_by_role("dialog")
    dlg.get_by_label("Address (URL or path)").fill("git@github.com:anedda/nurgit.git")
    dlg.get_by_label("Folder that will contain it").fill("/home/u/src")
    check("clone: the folder name comes from the address", lambda: expect(dlg.get_by_label("Name of the new folder")).to_have_value("nurgit"))
    page.evaluate("() => { window.__cloneFail = true; }")
    dlg.get_by_role("button", name="Clone", exact=True).click()
    check("clone: a refusal is shown in the dialog, which stays open", lambda: (
        expect(dlg).to_contain_text("is not empty"),
        _assert_equal(last_call("clone_repository")["dest"], "/home/u/src/nurgit"),
    ))
    page.evaluate("() => { window.__cloneFail = false; window.__hold = true; }")
    dlg.get_by_role("button", name="Clone", exact=True).click()
    check("clone: while it runs Stop shows", lambda: expect(dlg.get_by_role("button", name="Stop")).to_be_visible())
    # The server asks for a password while the clone runs: its question is above the dialog of the clone, and takes the keys.
    page.evaluate("() => window.__emit('askpass-request', { id: 21, prompt: 'Password for clone: ', secret: true, repo: '/home/u/src/nurgit' })")
    ask = page.get_by_role("dialog", name="Git asks")
    expect(ask).to_be_visible()
    on_top = """e => { const r = e.getBoundingClientRect(); const at = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2); return e.contains(at); }"""
    if args.shots:
        page.screenshot(path=f"{args.shots}/clone-password.png")
    check("clone: a password question is above the dialog of the clone", lambda: (
        assert_true(ask.locator("input").evaluate(on_top)),
        assert_true(ask.get_by_role("button", name="Cancel").evaluate(on_top)),
        expect(ask.locator("input")).to_be_focused(),
    ))
    page.keyboard.type("hunter2")
    page.keyboard.press("Enter")
    check("clone: the password is sent, and the clone is still running under it", lambda: (
        _assert_equal(last_call("askpass_answer"), {"id": 21, "answer": "hunter2"}),
        expect(ask).to_have_count(0),
        expect(dlg.get_by_role("button", name="Stop")).to_be_visible(),
    ))
    dlg.get_by_role("button", name="Stop").click()
    check("clone: stopping ends it with a message and the dialog comes back to life", lambda: (
        expect(dlg).to_contain_text("Cancelled"),
        expect(dlg.get_by_role("button", name="Clone", exact=True)).to_be_enabled(),
    ))
    page.evaluate("() => { window.__hold = false; }")
    dlg.get_by_role("button", name="Clone", exact=True).click()
    page.wait_for_selector(".tabpane:not([hidden]) .workspace")
    check("clone: done, the new repository opens", lambda: expect(page.locator(".repotab.active")).to_have_text("nurgit"))

    page.get_by_role("tab", name="Home", exact=True).click()
    check("recent: the cloned one is first", lambda: expect(page.locator(".recentopen b").first).to_have_text("nurgit"))
    page.get_by_role("button", name="New repository…").click()
    check("new repository: asks before creating", lambda: expect(page.get_by_role("alertdialog")).to_contain_text("Start a new Git repository"))
    page.get_by_role("alertdialog").get_by_role("button", name="Create repository").click()
    page.wait_for_function("() => window.__calls.some(x => x[0] === 'init_repository')")
    page.wait_for_selector(".tabpane:not([hidden]) .workspace")
    check("new repository: the folder chosen is sent and the repository opens", lambda: _assert_equal(last_call("init_repository")["path"], fixture["repo"]["root"]))
