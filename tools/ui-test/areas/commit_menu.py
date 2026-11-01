"""UI test, area `commit_menu`.

The menu of a commit: the actions on it, the branches on it, the submenus, reset.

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
    # Actions on a commit, from the history.
    page.get_by_role("tab", name="History").click()
    page.wait_for_selector(".crow[role=row]")
    second = page.locator(".crow[role=row]").nth(1)
    second_oid = fixture["history"]["all"]["rows"][1]["oid"]
    # The references as the bridge has them now (earlier checks switched branch).
    live_refs = page.evaluate("() => window.__refs || null") or fixture["refs"]
    here = [b for b in live_refs["branches"] if b["oid"] == second_oid]
    live_name = live_refs["head"]
    # The branches that can be merged from this commit: the local ones but the one checked out, and the remote ones.
    mergeable = [b["name"] for b in here if b["name"] != live_name] + [r["name"] for r in live_refs["remotes"] if r["oid"] == second_oid]
    second.click(button="right")
    check("commit menu: the actions on a commit", lambda: (
        expect(page.locator(".ctxmenu").get_by_role("menuitem")).to_have_count(10 + len(here) + (1 if mergeable else 0)),
        expect(page.locator(".ctxmenu").get_by_role("menuitem", name="Create branch here…")).to_be_visible(),
        expect(page.locator(".ctxmenu").get_by_role("menuitem", name="Cherry-pick onto the current branch")).to_be_visible(),
    ))
    page.locator(".ctxmenu").get_by_role("menuitem", name="Merge this commit into the current branch…").click()
    check("commit menu: Merge this commit asks how, naming the commit by its short id", lambda: (
        expect(page.get_by_role("dialog")).to_contain_text(f"Merge “{second_oid[:7]}” into the current branch"),
        expect(page.locator(".choiceopt b")).to_have_text(["Merge", "Always a merge commit", "Stage the changes (squash)"]),
    ))
    page.locator(".choiceopt", has=page.locator("b", has_text=re.compile(r"^Merge$"))).click()
    page.wait_for_function("() => window.__calls.some(x => x[0] === 'merge_branch')")
    check("commit menu: the commit itself (its id) is what is merged", lambda: (
        _assert_equal(last_call("merge_branch")["target"], second_oid),
        _assert_equal(last_call("merge_branch")["mode"], "auto"),
    ))
    second.click(button="right")
    page.locator(".ctxmenu").get_by_role("menuitem", name="Copy hash").click()
    check("commit menu: Copy hash puts the whole id on the clipboard", lambda: _assert_equal(clipboard_of(page), second_oid))
    second.click(button="right")
    page.locator(".ctxmenu").get_by_role("menuitem", name="Copy message").click()
    check("commit menu: Copy message puts the message of the commit on the clipboard", lambda: _assert_equal(clipboard_of(page), fixture["details"][second_oid]["message"]))
    # A message with a body: all of it is copied, not only the first line.
    page.evaluate("([oid]) => { window.__messages = { [oid]: 'First line\\n\\nThe body says why.\\nTwo lines.' }; }", [second_oid])
    second.click(button="right")
    page.locator(".ctxmenu").get_by_role("menuitem", name="Copy message").click()
    check("commit menu: with a body, all of it is copied", lambda: _assert_equal(clipboard_of(page), "First line\n\nThe body says why.\nTwo lines."))
    page.evaluate("() => { window.__messages = {}; }")

    second.click(button="right")
    check("commit menu: one entry to delete each local branch on the commit, none for the one checked out", lambda: (
        assert_true(len(here) >= 1),
        *[expect(page.locator(".ctxmenu").get_by_role("menuitem", name=f"Delete branch {b['name']}…")).to_be_disabled() if b["name"] == live_refs["head"]
          else expect(page.locator(".ctxmenu").get_by_role("menuitem", name=f"Delete branch {b['name']}…")).to_be_enabled() for b in here],
    ))
    if args.shots:
        page.screenshot(path=f"{args.shots}/commit-menu-light.png")
    page.locator(".ctxmenu").get_by_role("menuitem", name="Revert this commit").click()
    page.wait_for_function("() => window.__calls.some(x => x[0] === 'revert_commit')")
    check("commit menu: revert sends the id of the right-clicked commit", lambda: (
        _assert_equal(last_call("revert_commit")["oid"], second_oid),
        expect(page.locator(".crow.sel")).to_have_attribute("aria-label", f"Commit {second_oid[:7]}: {fixture['history']['all']['rows'][1]['subject']}"),
    ))
    second.click(button="right")
    page.locator(".ctxmenu").get_by_role("menuitem", name="Create branch here…").click()
    page.get_by_role("dialog").get_by_label("Name", exact=True).fill("from-here")
    page.get_by_label("Switch to the new branch").uncheck()
    page.get_by_role("button", name="Create").click()
    page.wait_for_selector(".sbsec .sbitem:has-text('from-here')")
    check("commit menu: create branch here starts at that commit, without switching", lambda: (
        _assert_equal(last_call("branch_create")["start"], second_oid),
        _assert_equal(last_call("branch_create")["switch"], False),
    ))
    # The commit has two local branches now (the one checked out and `from-here`): they go in a submenu.
    def set_head(name):
        page.evaluate("(n) => { const r = window.__refs; r.branches.forEach((b) => (b.current = b.name === n)); r.head = n; }", name)
        page.locator(".toolbar").get_by_role("button", name="Refresh").click()
        page.wait_for_function("(n) => document.querySelector('.sbsec li.cur .sblabel')?.textContent === n", arg=name)
    # `main` is the branch checked out, as the first of the two on the commit.
    set_head("main")
    # With `main` checked out, `from-here` (and a remote branch of this commit, if there is one) can be merged by its name.
    merge_now = ["from-here"] + [r["name"] for r in live_refs["remotes"] if r["oid"] == second_oid]
    second.click(button="right")
    if len(merge_now) == 1:
        check("commit menu: the one branch that can be merged has its own entry", lambda: expect(page.locator(".ctxmenu").get_by_role("menuitem", name="Merge branch from-here into the current branch…")).to_have_count(1))
        page.locator(".ctxmenu").get_by_role("menuitem", name="Merge branch from-here into the current branch…").click()
    else:
        sub_merge = page.locator(".ctxmenu").get_by_role("menuitem", name="Merge a branch into the current branch")
        sub_merge.click()
        check("commit menu: several branches that can be merged are listed in a submenu", lambda: expect(page.locator(".ctxsub").get_by_role("menuitem")).to_have_text(merge_now))
        page.locator(".ctxsub").get_by_role("menuitem", name="from-here", exact=True).click()
    check("commit menu: the question names the branch", lambda: expect(page.get_by_role("dialog")).to_contain_text("Merge “from-here” into the current branch"))
    page.locator(".choiceopt", has=page.locator("b", has_text=re.compile(r"^Merge$"))).click()
    page.wait_for_function("() => window.__calls.filter(x => x[0] === 'merge_branch').pop()[1].target === 'from-here'")
    check("commit menu: the branch is merged by its name", lambda: _assert_equal(last_call("merge_branch")["target"], "from-here"))
    second.click(button="right")
    parent = page.locator(".ctxmenu").get_by_role("menuitem", name="Delete branch", exact=True)
    check("commit menu: with several branches there is one entry with a submenu, not one for each", lambda: (
        expect(parent).to_have_attribute("aria-haspopup", "menu"),
        expect(parent).to_have_attribute("aria-expanded", "false"),
        expect(page.locator(".ctxmenu").get_by_role("menuitem", name=re.compile(r"^Delete branch .+…$"))).to_have_count(0),
    ))
    parent.click()
    sub = page.locator(".ctxsub")
    check("commit menu: the submenu lists the branches, the checked out one cannot be chosen", lambda: (
        expect(parent).to_have_attribute("aria-expanded", "true"),
        expect(sub.get_by_role("menuitem")).to_have_count(2),
        expect(sub.get_by_role("menuitem", name="from-here", exact=True)).to_be_enabled(),
        expect(sub.get_by_role("menuitem", name="main", exact=True)).to_be_disabled(),
        expect(sub.get_by_role("menuitem", name="from-here", exact=True)).to_have_css("white-space", "nowrap"),
        expect(sub.get_by_role("menuitem", name="from-here", exact=True)).to_have_attribute("title", "from-here"),
    ))
    parent.focus()
    page.keyboard.press("Escape")
    page.keyboard.press("ArrowRight")
    check("commit menu: the right arrow opens the submenu on its first item; Escape closes only the submenu", lambda: (
        expect(sub.get_by_role("menuitem", name="from-here", exact=True)).to_be_focused(),
    ))
    page.keyboard.press("Escape")
    check("commit menu: Escape in the submenu leaves the menu open on the item that opened it", lambda: (
        expect(sub).to_have_count(0),
        expect(page.locator(".ctxmenu")).to_have_count(1),
        expect(parent).to_be_focused(),
    ))
    parent.click()
    sub.get_by_role("menuitem", name="from-here", exact=True).click()
    page.wait_for_function("() => window.__calls.some(x => x[0] === 'branch_delete')")
    check("commit menu: choosing a branch of the submenu deletes that one", lambda: (
        _assert_equal(last_call("branch_delete")["name"], "from-here"),
        expect(page.locator(".ctxmenu")).to_have_count(0),
    ))
    page.wait_for_selector(".sbsec .sbitem:has-text('from-here')", state="detached")
    set_head(live_name)
    second.click(button="right")
    page.locator(".ctxmenu").get_by_role("menuitem", name="Reset current branch here", exact=True).click()
    check("commit menu: the three kinds of reset are in one submenu, with short names", lambda: expect(page.locator(".ctxsub").get_by_role("menuitem")).to_have_text(["Soft (keep index and files)", "Mixed (keep files)", "Hard (discard changes)…"]))
    page.locator(".ctxsub").get_by_role("menuitem", name="Soft (keep index and files)").click()
    check("commit menu: soft reset goes without a question", lambda: (
        _assert_equal(last_call("reset_to")["mode"], "soft"),
        expect(page.get_by_role("alertdialog")).to_have_count(0),
    ))
    second.click(button="right")
    page.locator(".ctxmenu").get_by_role("menuitem", name="Reset current branch here", exact=True).click()
    page.locator(".ctxsub").get_by_role("menuitem", name="Hard (discard changes)…").click()
    check("commit menu: hard reset asks and says what is lost", lambda: (
        expect(page.get_by_role("alertdialog")).to_contain_text("every uncommitted change is lost"),
        _assert_equal(last_call("reset_to")["mode"], "soft"),
    ))
    page.get_by_role("button", name="Reset and discard").click()
    page.wait_for_function("() => window.__calls.filter(x => x[0] === 'reset_to').length === 2")
    check("commit menu: after the answer the hard reset is sent", lambda: _assert_equal(last_call("reset_to")["mode"], "hard"))
