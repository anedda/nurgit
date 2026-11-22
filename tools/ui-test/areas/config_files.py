"""UI test, area `config_files`.

The files of `~/.nurgit/` (settings, recents, state): what the window kept in its browser storage before is brought to them
once, they are written when something changes, and a file that cannot be written is said.

Every area has a page of its own: `run(env)` takes what it needs from `env`."""
import json  # noqa: F401
import re  # noqa: F401

from playwright.sync_api import expect  # noqa: F401

from support import _assert_equal, assert_true, check, config_of  # noqa: F401


def run(env):
    args = env.args
    new_page = env.new_page

    # The window kept the settings, the recent repositories and the sizes in its browser storage: they go to the files.
    ctx, page = new_page()
    page.add_init_script(
        "if (!window.localStorage.getItem('test.seeded')) {"
        "  window.localStorage.setItem('test.seeded', '1');"
        "  window.localStorage.setItem('nurgit.settings', JSON.stringify({ theme: 'dark', diffView: 'unified', recent: ['/home/ada/one'], recentAt: { '/home/ada/one': 1700000000000 } }));"
        "  window.localStorage.setItem('nurgit.sidebar', JSON.stringify({ open: true, width: 300, collapsed: [] }));"
        "  window.localStorage.setItem('nurgit.filesPane', '410');"
        "}"
    )
    page.goto(args.url)
    page.wait_for_selector(".tabpane, .home, .workspace", state="attached")
    page.wait_for_function("() => window.localStorage.getItem('test.config.state') !== null")
    keys = lambda: page.evaluate("() => Object.keys(window.localStorage).filter(k => k.startsWith('nurgit.'))")
    check("config: the old settings go to settings.json and the recent repositories to recents.json", lambda: (
        _assert_equal(config_of(page, "settings")["theme"], "dark"),
        _assert_equal(config_of(page, "settings")["diffView"], "unified"),
        assert_true("recent" not in config_of(page, "settings")),
        _assert_equal(config_of(page, "recents")["recent"], ["/home/ada/one"]),
        _assert_equal(config_of(page, "recents")["recentAt"], {"/home/ada/one": 1700000000000}),
    ))
    check("config: the old sizes go to state.json, and the old copy of the browser storage is gone", lambda: (
        _assert_equal(config_of(page, "state")["sidebar"]["width"], 300),
        _assert_equal(config_of(page, "state")["panes"], {"files": 410}),
        _assert_equal(keys(), []),
    ))
    check("config: the window starts with what was brought, from the first frame", lambda: (
        expect(page.locator("html")).to_have_attribute("data-theme", "dark"),
        expect(page.locator(".home .recent, .home li", has_text="one").first).to_be_visible(),
    ))
    # Restarting finds the files, not the old copy.
    page.reload()
    page.wait_for_selector(".home, .workspace", state="attached")
    check("config: after a restart the files are read, and nothing is brought again", lambda: (
        expect(page.locator("html")).to_have_attribute("data-theme", "dark"),
        _assert_equal(keys(), []),
    ))
    ctx.close()

    # A file that cannot be written is said, and the choice holds until the window closes.
    ctx, page = new_page()
    page.add_init_script("window.__failConfig = true")
    page.goto(args.url)
    page.wait_for_selector(".home, .workspace", state="attached")
    page.locator(".homelinks").get_by_role("button", name="Settings").click()
    dlg = page.get_by_role("dialog", name="Settings")
    dlg.get_by_label("Theme").select_option("dark")
    dlg.get_by_role("button", name="Save").click()
    check("config: a file that cannot be written is said in a bar, with the file and the reason", lambda: (
        expect(page.locator(".banner.error")).to_contain_text("disk full"),
    ))
    ctx.close()
