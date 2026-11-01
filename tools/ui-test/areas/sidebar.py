"""UI test, area `sidebar`.

The sidebar: branches, remotes and tags, its menus, the filter, the width, the arrow keys.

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
    # --- M4: branches, tags, stashes, actions on a commit ---------------------------------------
    # Its own start: the history is the view in front (a click on a branch there selects its commit).
    page.get_by_role("tab", name="History").click()
    page.wait_for_selector(".crow[role=row]")
    refs = fixture["refs"]
    branch_names = [b["name"] for b in refs["branches"]]
    stored = lambda: page.evaluate("() => JSON.parse(window.localStorage.getItem('nurgit.sidebar') || 'null')")
    sec = lambda name: page.locator(".sbsec", has=page.locator("h3", has_text=name))
    labels = lambda name: sec(name).locator(".sbitem").evaluate_all("els => els.map(e => e.getAttribute('aria-label'))")
    open_folders = open_folders_of(page)
    check("sidebar: a name with a slash goes into a folder, closed at first", lambda: (
        expect(sec("Branches").locator(".sbfolder")).to_have_text("feature1"),
        expect(sec("Branches").locator(".sbfolder")).to_have_attribute("aria-expanded", "false"),
        expect(sec("Branches").locator(".sbitem")).to_have_count(2),
    ))
    check("sidebar: the filter has a magnifier; remote branches and tags have an icon, branches do not", lambda: (
        expect(page.locator(".sbfilterrow .search-field > svg")).to_have_count(1),
        expect(sec("Remotes").locator(".sbitem svg")).to_have_count(1),
        expect(sec("Tags").locator(".sbitem svg")).to_have_count(1),
        expect(sec("Branches").locator(".sbitem svg")).to_have_count(0),
    ))
    sec("Branches").locator(".sbfolder").click()
    check("sidebar: clicking the folder opens it and shows the last part of the name", lambda: (
        expect(sec("Branches").locator(".sbfolder")).to_have_attribute("aria-expanded", "true"),
        expect(sec("Branches").get_by_role("button", name="feature/i18n")).to_have_text("i18n"),
    ))
    open_folders()
    check("sidebar: branches, remote branches and tags come from git", lambda: (
        _assert_equal(sorted(labels("Branches")), sorted(branch_names)),
        _assert_equal(sorted(labels("Remotes")), sorted(r["name"] for r in refs["remotes"])),
        _assert_equal(sorted(labels("Tags")), sorted(t["name"] for t in refs["tags"])),
        expect(page.locator(".sbsec li.cur .sblabel")).to_have_text("main"),
        expect(sec("Branches").locator(".sbitem").first).to_have_attribute("aria-label", "main"),  # the branch checked out comes first, before the folders
        expect(page.locator(".sbsec li.cur .headtag")).to_have_text("HEAD"),
        expect(sec("Branches").locator("h3 .count")).to_have_text(str(len(branch_names))),
    ))
    check("sidebar: the address of a remote shows over it and over its branches", lambda: (
        expect(sec("Remotes").locator(".sbfolder").first).to_have_attribute("title", "origin — /srv/git/nurdiff.git"),
        expect(sec("Remotes").locator("li", has=page.get_by_role("button", name="origin/main", exact=True))).to_have_attribute("title", "origin/main — /srv/git/nurdiff.git"),
    ))
    sec("Remotes").locator(".sbfolder").first.click(button="right")
    check("sidebar: the menu of a remote copies and edits its address, renames it and removes it", lambda: (
        expect(page.locator(".ctxmenu").get_by_role("menuitem")).to_have_text(["Copy address", "Edit address…", "Rename…", "Remove remote…"]),
    ))
    page.locator(".ctxmenu").get_by_role("menuitem", name="Edit address…").click()
    dlg_url = page.get_by_role("dialog", name="Address of origin")
    check("sidebar: editing the address starts from the current one", lambda: expect(dlg_url.get_by_role("textbox")).to_have_value("/srv/git/nurdiff.git"))
    dlg_url.get_by_role("textbox").fill("/srv/git/moved.git")
    dlg_url.get_by_role("button", name="Save").click()
    page.wait_for_function("() => window.__calls.some(x => x[0] === 'remote_set_url')")
    check("sidebar: the new address goes to git", lambda: (
        _assert_equal(last_call("remote_set_url")["name"], "origin"),
        _assert_equal(last_call("remote_set_url")["url"], "/srv/git/moved.git"),
    ))
    check("sidebar: and shows at once", lambda: expect(sec("Remotes").locator(".sbfolder").first).to_have_attribute("title", "origin — /srv/git/moved.git"))
    sec("Remotes").locator(".sbfolder").first.click(button="right")
    page.locator(".ctxmenu").get_by_role("menuitem", name="Remove remote…").click()
    check("sidebar: removing a remote asks first and says the server is not touched", lambda: expect(page.get_by_role("alertdialog")).to_contain_text("nothing changes on the server"))
    page.get_by_role("alertdialog").get_by_role("button", name="Cancel").click()
    other_branch = next(b for b in refs["branches"] if not b["current"])
    sec("Branches").get_by_role("button", name=other_branch["name"]).click()
    check("sidebar: a click on a branch asks the history for the commit it points to", lambda: (
        _assert_equal((last_call("history_position") or {}).get("oid"), other_branch["oid"]),
    ))
    # Two entries one after the other on the screen (folders count as stops, so none may be between them).
    pair = sec("Branches").evaluate("""sec => {
      const stops = Array.from(sec.querySelectorAll('.sbitem, .sbfolder'));
      const i = stops.findIndex((e, k) => e.classList.contains('sbitem') && stops[k + 1] && stops[k + 1].classList.contains('sbitem'));
      return [stops[i].getAttribute('aria-label'), stops[i + 1].getAttribute('aria-label')];
    }""")
    by_name = {b["name"]: b for b in refs["branches"]}
    first = sec("Branches").get_by_role("button", name=pair[0], exact=True)
    first.click()
    first.press("ArrowDown")
    check("sidebar: the arrow keys move the choice to the next entry and ask the history for its commit", lambda: (
        expect(sec("Branches").locator("li.sel .sbitem")).to_have_attribute("aria-label", pair[1]),
        expect(sec("Branches").get_by_role("button", name=pair[1], exact=True)).to_be_focused(),
        _assert_equal((last_call("history_position") or {}).get("oid"), by_name[pair[1]]["oid"]),
    ))
    sec("Branches").get_by_role("button", name=pair[1], exact=True).press("ArrowUp")
    check("sidebar: the up arrow goes back", lambda: expect(sec("Branches").locator("li.sel .sbitem")).to_have_attribute("aria-label", pair[0]))
    if args.shots:
        page.screenshot(path=f"{args.shots}/sidebar-light.png")

    check("sidebar: the groups are separated by a line; the first one has none", lambda: (
        _assert_equal(sec("Branches").evaluate("e => getComputedStyle(e).borderTopWidth"), "0px"),
        _assert_equal([sec(n).evaluate("e => getComputedStyle(e).borderTopWidth") for n in ("Remotes", "Tags", "Stashes")], ["1px", "1px", "1px"]),
    ))
    # Filter and folding.
    flt = page.get_by_placeholder("Filter…")
    flt.fill("i18n")
    check("sidebar: the filter keeps what matches, with its folder open, and hides the other sections", lambda: (
        expect(sec("Branches").locator(".sbitem")).to_have_count(1),
        expect(sec("Branches").get_by_role("button", name="feature/i18n")).to_be_visible(),
        expect(page.locator(".sbsec")).to_have_count(1),
    ))
    flt.fill("zzz")
    check("sidebar: nothing matches: it says so", lambda: expect(page.locator(".sbnone")).to_have_text("Nothing matches"))
    flt.press("Escape")
    check("sidebar: Escape clears the filter", lambda: (expect(flt).to_have_value(""), expect(page.locator(".sbsec")).to_have_count(4)))
    flt.fill("x")
    page.locator(".sbfilterrow .search-clear").click()
    check("sidebar: the clear button empties the filter", lambda: (expect(flt).to_have_value(""), expect(page.locator(".sbfilterrow .search-clear")).to_have_count(0)))
    sec("Tags").locator(".sbhead").click()
    check("sidebar: a section folds away and the choice is remembered", lambda: (
        expect(sec("Tags").locator(".sbitem")).to_have_count(0),
        expect(sec("Tags").locator(".sbhead")).to_have_attribute("aria-expanded", "false"),
        assert_true("tags" in stored()["collapsed"]),
    ))
    sec("Tags").locator(".sbhead").click()
    check("sidebar: and opens again", lambda: (expect(sec("Tags").locator(".sbitem")).to_have_count(1), assert_true(stored()["collapsed"] == [])))

    # The frame of the sidebar: open by default, an edge to drag, a button and Ctrl+B to hide it.
    side = page.locator(".sidebar")
    width = lambda: round(side.bounding_box()["width"])
    check("sidebar: open by default, with the strip of icons", lambda: (
        expect(side).to_have_count(1),
        expect(page.locator(".sb-strip .sb-tab")).to_have_count(2),
        assert_true(width() == 220),
    ))
    edge = page.locator(".sb-resize").bounding_box()
    page.mouse.move(edge["x"] + 3, edge["y"] + 100)
    page.mouse.down()
    page.mouse.move(edge["x"] + 83, edge["y"] + 100)
    page.mouse.up()
    check("sidebar: dragging the edge changes the width and remembers it", lambda: (
        assert_true(abs(width() - 300) <= 2),
        assert_true(abs(stored()["width"] - 300) <= 2),
    ))
    page.mouse.move(edge["x"] + 83, edge["y"] + 100)
    page.mouse.down()
    page.mouse.move(edge["x"] - 900, edge["y"] + 100)
    page.mouse.up()
    check("sidebar: the width stops at the minimum", lambda: assert_true(width() == 200))
    page.locator(".sbtoggle").click()
    check("sidebar: the button hides it and the choice is remembered", lambda: (
        expect(side).to_have_count(0),
        assert_true(stored()["open"] is False),
        expect(page.locator(".sbtoggle")).to_have_attribute("aria-pressed", "false"),
    ))
    page.keyboard.press("Control+b")
    check("sidebar: Ctrl+B shows it again", lambda: (
        expect(side).to_have_count(1),
        expect(page.locator(".sbsec li.cur .sblabel")).to_have_text("main"),
        assert_true(stored()["open"] is True),
    ))
