"""UI test, area `tabs`.

Several repositories at once (one tab each), the editor of the settings and the language.

Every area runs after the previous ones, on the same page: `run(env)` takes what it needs from `env`."""
import json  # noqa: F401
import re  # noqa: F401

from playwright.sync_api import expect  # noqa: F401

from support import _assert_equal, assert_true, calls, check, clipboard_of, last_call_of, menubar_of, open_folders_of  # noqa: F401


def run(env):
    args = env.args
    csp_served = env.csp_served
    ctx = env.ctx
    errors = env.errors
    fixture = env.fixture
    new_page = env.new_page
    page = env.page
    last_call = last_call_of(page)
    # --- Several repositories: one tab each ---------------------------------------------------
    # Its own start: the repository opened again from the recent ones is still one tab, and a clone is another.
    page.get_by_role("tab", name="Home", exact=True).click()
    page.locator(".recentopen").first.click()
    page.wait_for_selector(".tabpane:not([hidden]) .workspace")
    page.get_by_role("tab", name="Home", exact=True).click()
    page.get_by_role("button", name="Clone repository…").click()
    clone = page.get_by_role("dialog")
    clone.get_by_label("Address (URL or path)").fill("git@github.com:anedda/nurgit.git")
    clone.get_by_label("Folder that will contain it").fill("/home/u/src")
    clone.get_by_role("button", name="Clone", exact=True).click()
    page.wait_for_selector(".tabpane:not([hidden]) .workspace")
    page.locator(".repotab", has_text="nurdiff").click()
    check("tabs: the repository opened twice is one tab; the cloned one is another", lambda: (
        expect(page.locator(".repotabs .repotab:not(.add):not(.hometab)")).to_have_count(2),
        expect(page.locator(".repotab.active")).to_have_text("nurdiff"),
        expect(page.locator(".tabpane[hidden]")).to_have_count(1),
    ))
    check("tabs: every tab has its own watcher", lambda: _assert_equal(
        sorted(set(page.evaluate("() => window.__calls.filter(x => x[0] === 'watch_repository').map(x => x[1].repo)"))),
        sorted([fixture["repo"]["root"], "/home/u/src/nurgit"])))
    page.locator(".repotab", has_text="nurgit").click()
    check("tabs: clicking a tab brings it to the front", lambda: (
        expect(page.locator(".repotab.active")).to_have_text("nurgit"),
        expect(page.locator(".tabpane:not([hidden]) .branchchip")).to_be_visible(),
    ))
    # The look of the tabs: bordered, the one in front with the accent line, a tab behind lights up under the pointer.
    tab = lambda name: page.locator(".repotab:not(.add):not(.hometab)", has_text=name)
    opacity = lambda name: float(tab(name).evaluate("e => getComputedStyle(e).opacity"))
    page.mouse.move(5, 400)
    calm = opacity("nurdiff")
    tab("nurdiff").hover()
    check("tabs: a tab behind is dimmer and lights up under the pointer", lambda: (
        assert_true(calm < 1),
        assert_true(opacity("nurdiff") == 1),
        assert_true(tab("nurdiff").evaluate("e => getComputedStyle(e).borderTopWidth") == "1px"),
    ))
    check("tabs: the one in front has the accent line", lambda: assert_true("inset" in tab("nurgit").evaluate("e => getComputedStyle(e).boxShadow")))
    order = lambda *n: expect(page.locator(".repotabs .repotab:not(.add):not(.hometab)")).to_have_text(list(n))
    # Dragging: the second tab goes before the first; the one in front is still the same one.
    def drag(name, to_name, *, left=True, release=True, steps=8):
        a, b = tab(name).bounding_box(), tab(to_name).bounding_box()
        page.mouse.move(a["x"] + a["width"] / 2, a["y"] + a["height"] / 2)
        page.mouse.down()
        page.mouse.move(b["x"] + (4 if left else b["width"] - 4), b["y"] + b["height"] / 2, steps=steps)
        if release:
            page.mouse.up()
    drag("nurgit", "nurdiff", release=False)
    check("tabs: while dragging, the tab follows and a mark shows where it lands", lambda: (
        expect(page.locator(".repotab.dragging")).to_have_text("nurgit"),
        expect(page.locator(".tabmark")).to_have_count(1),
        order("nurdiff", "nurgit"),
    ))
    page.keyboard.press("Escape")
    page.mouse.up()
    check("tabs: Escape cancels the drag and nothing moves", lambda: (
        expect(page.locator(".repotab.dragging")).to_have_count(0),
        expect(page.locator(".tabmark")).to_have_count(0),
        order("nurdiff", "nurgit"),
    ))
    drag("nurgit", "nurdiff")
    check("tabs: dropping it before the first changes the order", lambda: order("nurgit", "nurdiff"))
    check("tabs: the same tab stays in front", lambda: expect(page.locator(".repotab.active")).to_have_text("nurgit"))
    check("tabs: the mark goes away on release", lambda: expect(page.locator(".tabmark")).to_have_count(0))
    check("tabs: its repository is still shown", lambda: expect(page.locator(".tabpane:not([hidden]) .branchchip")).to_be_visible())
    tab("nurdiff").click()
    check("tabs: a plain click after moving still selects", lambda: expect(page.locator(".repotab.active")).to_have_text("nurdiff"))
    drag("nurgit", "nurdiff", left=False)
    tab("nurgit").click()
    check("tabs: and it can go back to the end", lambda: order("nurdiff", "nurgit"))
    page.evaluate("() => window.__emit('askpass-request', { id: 7, prompt: 'Password for https://h: ', secret: true, repo: '/home/u/src/nurgit' })")
    check("tabs: a password question says which repository it is for", lambda: expect(page.get_by_role("dialog")).to_contain_text("For the repository nurgit"))
    # The key is pressed once the dialog has set itself up (the focus goes to its field when it does).
    expect(page.get_by_role("dialog").locator("input")).to_be_focused()
    page.keyboard.press("Escape")
    expect(page.get_by_role("dialog")).to_have_count(0)
    page.get_by_role("button", name="Close nurgit").click()
    check("tabs: closing a tab stops what it was doing and the neighbour comes to the front", lambda: (
        expect(page.locator(".repotabs .repotab:not(.add):not(.hometab)")).to_have_count(1),
        expect(page.locator(".repotab.active")).to_have_text("nurdiff"),
        _assert_equal(last_call("cancel_network")["repo"], "/home/u/src/nurgit"),
        _assert_equal(last_call("unwatch_repository")["repo"], "/home/u/src/nurgit"),
    ))

    page.get_by_role("tab", name="Home", exact=True).click()
    page.get_by_role("button", name="Remove nurgit from the list").click()
    check("recent: forgetting one only removes it from the list", lambda: expect(page.locator(".recent li")).to_have_count(1))
    page.get_by_role("button", name="Clear the list").click()
    check("recent: Clear the list empties it and the section goes away", lambda: (
        expect(page.locator(".recent")).to_have_count(0),
        expect(page.locator(".tipcard")).to_have_count(3),
    ))

    page.locator(".homelinks").get_by_role("button", name="Settings").click()
    dlg = page.get_by_role("dialog", name="Settings")
    dlg.get_by_label("Git program").fill("/opt/git/bin/git")
    dlg.get_by_label("Theme").select_option("dark")
    dlg.get_by_label("External diff tool").fill("meld")
    dlg.get_by_role("button", name="Save").click()
    check("settings: saved; the theme applies at once and git goes to Rust, which asks the system", lambda: (
        expect(page.locator("html")).to_have_attribute("data-theme", "dark"),
        _assert_equal(last_call("programs_set"), {"git": "/opt/git/bin/git", "editor": None, "lang": "en"}),
    ))
    check("settings: no call to Rust carries a program any more", lambda: assert_true(
        not page.evaluate("() => window.__calls.some(x => x[1] && ('programPath' in x[1] || 'editor' in x[1] && x[0] !== 'programs_set'))")))
    page.evaluate("() => { window.__refusePrograms = true; }")
    page.locator(".homelinks").get_by_role("button", name="Settings").click()
    dlg = page.get_by_role("dialog", name="Settings")
    dlg.get_by_label("Git program").fill("/tmp/other-git")
    dlg.get_by_role("button", name="Save").click()
    check("settings: a change not confirmed in the dialog of the system is not kept, and the dialog says so", lambda: (
        expect(dlg.get_by_role("status")).to_contain_text("not confirmed"),
        expect(dlg).to_be_visible(),
        _assert_equal(page.evaluate("() => JSON.parse(localStorage.getItem('test.programs')).git"), "/opt/git/bin/git"),
    ))
    page.evaluate("() => { window.__refusePrograms = false; }")
    dlg.get_by_role("button", name="Cancel").click()
    page.locator(".homelinks").get_by_role("button", name="Settings").click()
    dlg = page.get_by_role("dialog", name="Settings")
    check("settings: the identity of git is shown", lambda: (
        expect(dlg.get_by_label("Your name")).to_have_value("Ada"),
        expect(dlg.get_by_label("Your email")).to_have_value("ada@example.com"),
    ))
    dlg.get_by_label("Your email").fill("ada")
    dlg.get_by_role("button", name="Save").click()
    check("settings: a refused identity keeps the dialog open and says why", lambda: (
        expect(dlg.get_by_role("alert")).to_have_text("The email must contain an @."),
        expect(dlg).to_be_visible(),
    ))
    dlg.get_by_label("Your name").fill("Grace Hopper")
    dlg.get_by_label("Your email").fill("grace@example.com")
    dlg.get_by_role("button", name="Save").click()
    check("settings: a changed identity is saved in the configuration of git", lambda: (
        _assert_equal(last_call("set_git_identity")["identity"], {"name": "Grace Hopper", "email": "grace@example.com"}),
        expect(dlg).to_have_count(0),
    ))
    page.locator(".homelinks").get_by_role("button", name="Settings").click()
    n_before = page.evaluate("() => window.__calls.filter(x => x[0] === 'set_git_identity').length")
    page.get_by_role("dialog", name="Settings").get_by_role("button", name="Save").click()
    check("settings: an identity that did not change is not written again", lambda: _assert_equal(
        page.evaluate("() => window.__calls.filter(x => x[0] === 'set_git_identity').length"), n_before))
    page.reload()
    page.locator(".homelinks").get_by_role("button", name="Settings").click()
    dlg = page.get_by_role("dialog", name="Settings")
    check("settings: they survive a restart, git read back from Rust", lambda: (
        expect(page.locator("html")).to_have_attribute("data-theme", "dark"),
        expect(dlg.get_by_label("Git program")).to_have_value("/opt/git/bin/git"),
    ))
    dlg.get_by_label("Git program").fill("")
    dlg.get_by_label("Language").select_option("it")
    dlg.get_by_label("Theme").select_option("auto")
    dlg.get_by_role("button", name="Save").click()
    check("settings: an empty path goes back to the system git; the language changes at once", lambda: (
        expect(page.get_by_role("button", name="Clona repository…")).to_be_visible(),
        _assert_equal(last_call("programs_set")["git"], None),
        expect(page.locator("html")).not_to_have_attribute("data-theme", "dark"),
    ))
    page.locator(".homelinks").get_by_role("button", name="Impostazioni").click()
    page.get_by_role("dialog").get_by_label("Lingua").select_option("auto")
    page.get_by_role("dialog").get_by_role("button", name="Salva").click()
    page.get_by_role("button", name="About NurGit").click()
    check("About: version and build", lambda: (
        expect(page.get_by_role("dialog", name="About NurGit")).to_contain_text("Version "),
        expect(page.get_by_role("dialog", name="About NurGit")).to_contain_text("Build "),
    ))
    if args.shots:
        page.screenshot(path=f"{args.shots}/about-light.png")
    page.get_by_role("dialog").get_by_role("button", name="Close").click()
    if args.shots:
        page.screenshot(path=f"{args.shots}/home-recent-light.png")
    page.get_by_role("button", name="Open repository…").click()
    page.wait_for_selector(".tabpane:not([hidden]) .workspace")

    check("no script errors", lambda: (_ for _ in ()).throw(AssertionError(errors)) if errors else None)
    check("the page runs under the policy of the app with no violation", lambda: (
        assert_true(len(csp_served) > 0, "the page was not served with the policy"),
        _assert_equal(page.evaluate("() => window.__csp || []"), []),
    ))
    ctx.close()

    # With an editor in the settings the files and the repository can be opened in it.
    ctx_e, page_e = new_page()
    page_e.add_init_script("window.localStorage.setItem('nurgit.settings', JSON.stringify({ editor: 'code --reuse-window' }))")
    page_e.goto(args.url)
    page_e.get_by_role("button", name="Open repository…").click()
    page_e.wait_for_selector(".tabpane:not([hidden]) .workspace")
    page_e.locator(".viewtabs:not(.dtabs)").get_by_role("tab", name="Changes").click()
    page_e.locator(".fgroup li").first.click(button="right")
    check("editor: with one in the settings the menu of a file offers it, and it is asked with the settings", lambda: expect(page_e.locator(".ctxmenu button", has_text="Open in editor")).to_be_visible())
    page_e.locator(".ctxmenu button", has_text="Open in editor").click()
    check("editor: the editor kept by the window before goes to Rust once; the call carries only the path", lambda: (
        _assert_equal(page_e.evaluate("() => window.__calls.filter(x => x[0] === 'programs_set').map(x => x[1].editor)"), ["code --reuse-window"]),
        _assert_equal(page_e.evaluate("() => window.__calls.filter(x => x[0] === 'open_editor').map(x => 'editor' in x[1])"), [False]),
        assert_true(page_e.evaluate("() => window.__calls.filter(x => x[0] === 'open_editor')[0][1].path") != ""),
    ))
    page_e.locator(".menubar .menu-title", has_text="Repository").click()
    check("editor: the Repository menu opens the repository in it", lambda: expect(page_e.locator(".menu-panel .menu-item button", has_text="Open the repository in the editor")).to_be_enabled())
    page_e.keyboard.press("Escape")
    # A folder of the sidebar opened by hand is open again after a restart; the repository is not opened by itself.
    folder_e = page_e.locator(".sbsec", has=page_e.locator("h3", has_text="Branches")).locator(".sbfolder").first
    folder_name = folder_e.locator(".sblabel").inner_text().strip()
    was_open = folder_e.get_attribute("aria-expanded") == "true"
    folder_e.click()
    page_e.reload()
    check("restart: the start page comes first, the repositories are not opened again", lambda: (
        expect(page_e.get_by_role("button", name="Open repository…")).to_be_visible(),
        expect(page_e.locator(".tabpane .workspace.repo")).to_have_count(0),
    ))
    page_e.get_by_role("button", name="Open repository…").click()
    page_e.wait_for_selector(".tabpane:not([hidden]) .workspace")
    check("restart: a folder of the sidebar is open or closed as it was left", lambda: expect(
        page_e.locator(".sbsec", has=page_e.locator("h3", has_text="Branches")).locator(".sbfolder", has=page_e.locator(".sblabel", has_text=folder_name)).first
    ).to_have_attribute("aria-expanded", "false" if was_open else "true"))
    ctx_e.close()
    ctx, page = new_page(locale="it-IT", scheme="dark")
    page.goto(args.url)
    check("italian: the home is translated", lambda: expect(page.get_by_role("button", name="Apri repository…")).to_be_visible())
    page.get_by_role("button", name="Apri repository…").click()
    page.wait_for_selector(".tabpane:not([hidden]) .workspace")
    check("italian: lists and tooltips are translated", lambda: expect(page.locator(".fgroup h3").first).to_contain_text("In staging"))
    if args.shots:
        page.screenshot(path=f"{args.shots}/workspace-readme-dark-it.png")
    ctx.close()
