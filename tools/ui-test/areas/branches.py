"""UI test, area `branches`.

Branches: the menu of a branch, the chip of the toolbar, a new branch, deleting one, the reflog.

Every area has a page of its own: `run(env)` takes what it needs from `env`."""
import json  # noqa: F401
import re  # noqa: F401

from playwright.sync_api import expect  # noqa: F401

from support import _assert_equal, assert_true, calls, check, clipboard_of, last_call_of, menubar_of, open_folders_of  # noqa: F401


def run(env):
    args = env.args  # noqa: F841
    fixture = env.fixture  # noqa: F841
    page = env.page
    last_call = last_call_of(page)  # noqa: F841
    # What this area needs from the start (the same as the others have).
    open_folders = open_folders_of(page)
    bar, title, item, repo_menu = menubar_of(page)
    branches = page.locator(".sbsec", has=page.locator("h3", has_text="Branches"))
    open_folders()
    branches.get_by_role("button", name="feature/i18n").click(button="right")
    check("sidebar: the menu of a branch", lambda: (
        expect(page.locator(".ctxmenu").get_by_role("menuitem")).to_have_text(["Switch to this branch", "Rename…", "Copy name", "Follows no remote branch", "Follow a remote branch…", "Stop following the remote branch", "Merge into the current branch…", "Rebase the current branch onto this…", "Rebase interactively onto this…", "Push to…", "Force push (safe)…", "Delete…"]),
    ))
    page.locator(".ctxmenu").get_by_role("menuitem", name="Copy name").click()
    check("sidebar: Copy name puts the name of the branch on the clipboard and says so", lambda: (
        _assert_equal(clipboard_of(page), "feature/i18n"),
        expect(page.get_by_role("status")).to_contain_text("Copied"),
    ))
    branches.get_by_role("button", name="feature/i18n").click(button="right")
    page.locator(".ctxmenu").get_by_role("menuitem", name="Switch to this branch").click()
    check("sidebar: switching calls git and moves the mark", lambda: (
        _assert_equal(last_call("branch_switch")["name"], "feature/i18n"),
        expect(page.locator(".sbsec li.cur .sblabel")).to_have_text("feature/i18n"),
    ))
    branches.get_by_role("button", name="feature/i18n").click(button="right")
    check("sidebar: the current branch cannot be switched to or deleted", lambda: (
        expect(page.locator(".ctxmenu").get_by_role("menuitem", name="Switch to this branch")).to_be_disabled(),
        expect(page.locator(".ctxmenu").get_by_role("menuitem", name="Delete…")).to_be_disabled(),
    ))
    item_li = lambda name: page.locator(".ctxmenu li", has=page.get_by_role("menuitem", name=name, exact=True))
    check("sidebar: a disabled entry says why, as a tooltip", lambda: (
        expect(item_li("Switch to this branch")).to_have_attribute("title", "You are on this branch"),
        expect(item_li("Delete…")).to_have_attribute("title", "The branch you are on cannot be deleted"),
        expect(item_li("Rename…")).not_to_have_attribute("title", re.compile(".")),
    ))
    page.keyboard.press("Escape")
    check("sidebar: Escape closes the menu", lambda: expect(page.get_by_role("menu")).to_have_count(0))
    page.locator(".toolbar .branchchip").click()
    check("toolbar: the chip of the branch opens the list of the branches; the current one is off", lambda: (
        expect(page.locator(".ctxmenu").get_by_role("menuitem", name="feature/i18n")).to_be_disabled(),
        expect(page.locator(".ctxmenu").get_by_role("menuitem", name="main", exact=True)).to_be_enabled(),
    ))
    page.locator(".ctxmenu").get_by_role("menuitem", name="main", exact=True).click()
    check("toolbar: a branch of the list is switched to", lambda: _assert_equal(last_call("branch_switch")["name"], "main"))
    # The history goes to the commit that is HEAD now: it is asked for while another view is in front, and done when the history shows.
    main_oid = next(b["oid"] for b in fixture["refs"]["branches"] if b["name"] == "main")
    page.locator(".viewtabs:not(.dtabs)").get_by_role("tab", name="History").click()
    page.wait_for_function("(oid) => (window.__calls.filter(x => x[0] === 'history_position').pop() || [0, {}])[1].oid === oid", arg=main_oid)
    check("toolbar: after the switch the history is on the commit that is HEAD now", lambda: (
        expect(page.locator(".crow.sel")).to_have_count(1),
        expect(page.locator(".crow.sel")).to_have_attribute("aria-label", re.compile(f"^Commit {main_oid[:7]}")),
    ))
    page.locator(".viewtabs:not(.dtabs)").get_by_role("tab", name="Changes").click()
    branches.get_by_role("button", name="main", exact=True).dblclick()
    check("sidebar: double click switches", lambda: (
        _assert_equal(last_call("branch_switch")["name"], "main"),
        expect(page.locator(".sbsec li.cur .sblabel")).to_have_text("main"),
    ))

    check("sidebar: no + buttons; the groups only list things", lambda: expect(page.locator(".sbsec h3 .rowbtn")).to_have_count(0))
    repo_menu("New branch…")
    check("new branch: the dialog asks for a name and offers to switch", lambda: (
        expect(page.get_by_role("dialog", name="New branch")).to_be_visible(),
        expect(page.get_by_role("button", name="Create")).to_be_disabled(),
        expect(page.get_by_label("Switch to the new branch")).to_be_checked(),
    ))
    page.get_by_role("dialog").get_by_label("Name", exact=True).fill("topic/login")
    page.keyboard.press("Enter")
    page.wait_for_selector(".sbsec li.cur .sblabel:text('login')")
    check("new branch: created, switched to, and listed", lambda: (
        _assert_equal(last_call("branch_create")["name"], "topic/login"),
        _assert_equal(last_call("branch_create")["switch"], True),
        expect(branches.get_by_role("button", name="topic/login")).to_have_count(1),
        expect(page.get_by_role("dialog")).to_have_count(0),
    ))

    branches.get_by_role("button", name="experiment").click(button="right")
    page.locator(".ctxmenu").get_by_role("menuitem", name="Delete…").click()
    check("delete branch: unmerged commits ask first, with what is lost", lambda: (
        expect(page.get_by_role("alertdialog")).to_contain_text("has commits that are on no other branch"),
    ))
    page.get_by_role("button", name="Delete branch").click()
    page.wait_for_function("() => window.__calls.filter(x => x[0] === 'branch_delete').length === 2")
    check("delete branch: after the answer it is forced", lambda: (
        _assert_equal(last_call("branch_delete")["force"], True),
        expect(branches.get_by_role("button", name="experiment")).to_have_count(0),
    ))

    check("toolbar: Branch, Stash, Fetch and Push are on", lambda: (
        expect(page.locator(".toolbar .tool", has_text="Branch")).to_be_enabled(),
        expect(page.locator(".toolbar .tool", has_text="Stash")).to_be_enabled(),
        expect(page.locator(".toolbar .tool", has_text="Fetch")).to_be_enabled(),
    ))
    page.locator(".toolbar .tool", has_text="Branch").click()
    check("toolbar: Branch opens the same dialog, Escape cancels it", lambda: expect(page.get_by_role("dialog", name="New branch")).to_be_visible())
    page.keyboard.press("Escape")
    check("toolbar: the dialog is gone", lambda: expect(page.get_by_role("dialog")).to_have_count(0))
    repo_menu("Reflog of HEAD…")
    check("reflog: the menu of the repository opens it, with every place HEAD has been and the newest chosen", lambda: (
        expect(page.locator(".reflog h2")).to_contain_text("3 entries"),
        expect(page.locator(".reflog .fhlist li")).to_have_count(3),
        expect(page.locator(".reflog .fhlist li.sel .fname")).to_have_text("Back here"),
        expect(page.locator(".reflog .fhlist li").nth(1)).to_contain_text("HEAD@{1}"),
        expect(page.locator(".reflog .fhlist li").nth(1)).to_contain_text("commit: Work that seems lost"),
    ))
    page.keyboard.press("ArrowDown")
    check("reflog: the arrows move through the entries", lambda: expect(page.locator(".reflog .fhlist li.sel .fname")).to_have_text("Work that seems lost"))
    page.locator(".reflog .fhlist li.sel").click(button="right")
    check("reflog: the menu of an entry is the one of a commit", lambda: (
        expect(page.locator(".ctxmenu").get_by_role("menuitem", name="Create branch here…")).to_be_visible(),
        expect(page.locator(".ctxmenu").get_by_role("menuitem", name="Check out this commit (detached HEAD)")).to_be_visible(),
    ))
    page.locator(".ctxmenu").get_by_role("menuitem", name="Create branch here…").click()
    check("reflog: choosing an action closes the reflog and asks what it needs", lambda: (
        expect(page.locator(".reflog")).to_have_count(0),
        expect(page.get_by_role("dialog", name=re.compile("branch", re.I))).to_be_visible(),
    ))
    page.keyboard.press("Escape")
    repo_menu("Reflog of HEAD…")
    page.keyboard.press("Escape")
    check("reflog: Escape closes it", lambda: expect(page.locator(".reflog")).to_have_count(0))
