"""What the areas share: the list of failures and the way a check is made."""

failures = []


def check(name, fn):
    try:
        fn()
        print(f"ok    {name}")
    except Exception as e:  # noqa: BLE001 - a failed check must not stop the others
        failures.append(name)
        print(f"FAIL  {name}: {(str(e).splitlines() or [repr(e)])[0][:200]}")


def assert_true(cond, detail=None):
    assert cond, detail


def _assert_equal(a, b):
    assert a == b, f"{a} != {b}"


def calls(page, cmd):
    return page.evaluate("(c) => window.__calls.filter(x => x[0] === c).length", cmd)


def clipboard_of(page):
    """What is on the clipboard now (the test page may read it)."""
    return page.evaluate("() => navigator.clipboard.readText()")


def last_call_of(page):
    """`last_call(cmd)`: what the app sent in its last call to the command (`None` if it never did)."""
    return lambda cmd: page.evaluate("(c) => { const l = window.__calls.filter(x => x[0] === c); return l.length ? l[l.length - 1][1] : null; }", cmd)


def open_folders_of(page):
    """`open_folders()`: opens every folder of the sidebar that is closed."""
    def open_folders():
        closed = page.locator(".sbfolder[aria-expanded=false]")
        while closed.count():
            closed.first.click()
    return open_folders


def menubar_of(page):
    """The menu bar and how to use it: `(bar, title, item, repo_menu)`: the title of a menu, an item of the open menu, and a choice in Repository."""
    bar = page.get_by_role("menubar")
    title = lambda name: bar.get_by_role("menuitem", name=name, exact=True)
    item = lambda name: page.locator(".menu-panel").get_by_role("menuitem", name=name)

    def repo_menu(name):
        title("Repository").click()
        item(name).click()
    return bar, title, item, repo_menu


def config_of(page, name):
    """What the app has written to a file of ~/.nurgit/ (`settings`, `recents`, `state`): the parsed JSON, or {} if none."""
    return page.evaluate("(n) => JSON.parse(window.localStorage.getItem('test.config.' + n) || '{}')", name)
