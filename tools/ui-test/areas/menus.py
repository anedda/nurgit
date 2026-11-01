"""UI test, area `menus`.

The menu bar: File, View, Repository and Help.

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
    stored = lambda: page.evaluate("() => JSON.parse(window.localStorage.getItem('nurgit.sidebar') || 'null')")
    side = page.locator(".sidebar")
    # The menu bar: File, View, Repository, Help; the items follow what the tab in front can do.
    bar, title, item, repo_menu = menubar_of(page)
    check("menus: File, View, Repository and Help", lambda: expect(bar.locator(".menu-title")).to_have_text(["File", "View", "Repository", "Help"]))
    title("View").click()
    check("menus: View marks the sidebar as shown", lambda: expect(item("Sidebar").locator(".check")).to_have_text("✓"))
    item("Sidebar").click()
    check("menus: choosing Sidebar hides it and closes the menu", lambda: (
        expect(side).to_have_count(0),
        expect(page.locator(".menu-panel")).to_have_count(0),
        assert_true(stored()["open"] is False),
    ))
    title("View").click()
    check("menus: the mark is gone while it is hidden", lambda: expect(item("Sidebar").locator(".check")).to_have_text(""))
    item("Sidebar").click()
    check("menus: choosing it again shows the sidebar", lambda: expect(side).to_have_count(1))
    title("View").click()
    item("Theme").hover()
    item("Dark").click()
    check("menus: the theme submenu applies the theme at once", lambda: expect(page.locator("html")).to_have_attribute("data-theme", "dark"))
    title("View").click()
    item("Theme").hover()
    item("Like the system").click()
    check("menus: and goes back to the system one", lambda: expect(page.locator("html")).not_to_have_attribute("data-theme", "dark"))
    title("Repository").click()
    check("menus: Repository lists fetch, pull, push, branch and stash", lambda: (
        expect(page.locator(".menu-panel > .menu-item button")).to_have_text(["Fetch", "Pull", "Push", "New branch…", "New tag…", "Stash changes…", "Add remote…", "Open terminal in the repository", "Open the repository in the editor", "Reflog of HEAD…", "Name and email for this repository…"]),
        expect(item("New branch…")).to_be_enabled(),
    ))
    page.keyboard.press("ArrowRight")
    check("menus: the right arrow moves to the next menu", lambda: expect(title("Help")).to_have_attribute("aria-expanded", "true"))
    page.keyboard.press("Escape")
    check("menus: Escape closes it", lambda: expect(page.locator(".menu-panel")).to_have_count(0))
