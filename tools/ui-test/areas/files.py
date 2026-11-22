"""UI test, area `files`.

The files of the working tree: the tree, the state of each file, the text of the one chosen.

Every area runs after the previous ones, on the same page: `run(env)` takes what it needs from `env`."""
import json  # noqa: F401
import re  # noqa: F401

from playwright.sync_api import expect  # noqa: F401

from support import _assert_equal, assert_true, calls, check, clipboard_of, last_call_of, menubar_of, open_folders_of  # noqa: F401


def run(env):
    args = env.args
    files_paths = env.files_paths
    fixture = env.fixture
    page = env.page
    last_call = last_call_of(page)
    bar, title, item, repo_menu = menubar_of(page)
    # --- Files: the tree of the working tree, the state of each file, the text of the one chosen ---------
    files_tab = page.locator(".viewtabs:not(.dtabs)").get_by_role("tab", name="Filesystem")
    files_tab.click()
    frows = page.locator(".filesview .frow")
    frow = lambda name: page.locator(".filesview .frow", has=page.locator(".fname", has_text=name))
    check("files: a third tab at the top, History first; it shows the first level: folders first, then the files", lambda: (
        expect(page.locator(".viewtabs:not(.dtabs) button")).to_have_text(["History", re.compile(r"^Changes\s*\d*$"), "Filesystem"]),
        expect(page.locator(".filesview .frow[aria-expanded]")).to_have_count(3),
        expect(frows.nth(0)).to_contain_text("dir with space"),
        expect(frows.nth(1)).to_contain_text("docs"),
        expect(frows.nth(2)).to_contain_text("src"),
        expect(frows).to_have_count(3 + sum(1 for p in files_paths if "/" not in p)),
        expect(page.locator(".filesview .fcount")).to_have_text(f"{len(fixture['files'])} files"),
    ))
    # The divider between the tree and the preview.
    tree_w = lambda: page.locator(".ftree").evaluate("e => e.getBoundingClientRect().width")
    vsplit = page.locator(".filesview .vsplitter")
    w0 = tree_w()
    vb = vsplit.bounding_box()
    page.mouse.move(vb["x"] + vb["width"] / 2, vb["y"] + vb["height"] / 2)
    page.mouse.down()
    page.mouse.move(vb["x"] + vb["width"] / 2 + 80, vb["y"] + vb["height"] / 2, steps=4)
    page.mouse.up()
    check("files: dragging the divider changes the width of the tree, and it is remembered", lambda: (
        assert_true(abs(tree_w() - (w0 + 80)) < 3),
        assert_true(int(page.evaluate("() => window.localStorage.getItem('nurgit.filesPane')")) > 300),
        # Each page keeps its own width.
        _assert_equal(page.evaluate("() => window.localStorage.getItem('nurgit.changesPane')"), None),
    ))
    vsplit.focus()
    page.keyboard.press("ArrowLeft")
    check("files: the arrows move the divider", lambda: assert_true(abs(tree_w() - (w0 + 80 - 24)) < 3))
    vsplit.dblclick()
    check("files: a double click gives the usual width back", lambda: (
        assert_true(abs(tree_w() - w0) < 3),
        _assert_equal(page.evaluate("() => window.localStorage.getItem('nurgit.filesPane')"), None),
    ))
    check("files: each file shows its state like the lists of changes, a folder with some has a dot", lambda: (
        expect(frow("old.txt").locator(".st")).to_have_text("D"),
        expect(frow("notes.txt").locator(".st")).to_have_text("?"),
        expect(frow("both.txt").locator(".st")).to_have_text("M"),
        expect(frow("README.md").locator(".st")).to_have_count(1),
        expect(frow("src").locator(".chdot")).to_have_count(1),
        expect(frow("docs").locator(".chdot")).to_have_count(1),
        expect(frow("logo.bin").locator(".st")).to_have_text("?"),
    ))
    check("files: a file shows its size and the date of its last change; a folder shows neither and no number", lambda: (
        expect(frow("README.md").locator(".fsize")).to_have_text(re.compile(r"^\d+(\.\d)? (B|KB|MB)$")),
        expect(frow("README.md").locator(".fdate")).not_to_have_text(""),
        expect(frow("src").locator(".fsize")).to_have_text(""),
        expect(frow("src").locator(".fdate")).to_have_text(""),
        expect(frow("src").locator(".count")).to_have_count(0),
    ))
    frow("src").click()
    check("files: a folder opens with a click and its files are one step in", lambda: (
        expect(frow("App.tsx")).to_have_count(1),
        expect(frow("src")).to_have_attribute("aria-expanded", "true"),
        expect(frow("App.tsx")).to_have_attribute("aria-level", "2"),
    ))
    frow("src").click()
    check("files: and closes with another", lambda: expect(frow("App.tsx")).to_have_count(0))
    frow("both.txt").click()
    both = fixture["fileContents"]["both.txt"]
    check("tabs of the views: the icon of the tab in front is red, the others have the colour of the text", lambda: (
        _assert_equal(
            page.locator(".viewtabs:not(.dtabs) button.active svg").evaluate("e => getComputedStyle(e).color"),
            page.evaluate("() => { const e = document.createElement('i'); e.style.color = getComputedStyle(document.documentElement).getPropertyValue('--accent'); document.body.append(e); const c = getComputedStyle(e).color; e.remove(); return c; }"),
        ),
        expect(page.locator(".viewtabs:not(.dtabs) button:not(.active) svg").first).not_to_have_css("color", page.locator(".viewtabs:not(.dtabs) button.active svg").evaluate("e => getComputedStyle(e).color")),
    ))
    page.locator(".viewtabs:not(.dtabs) button", has_text="History").hover()
    check("tabs of the views: the one under the mouse shows it (text, line), the one in front keeps its red line", lambda: (
        expect(page.locator(".viewtabs:not(.dtabs) button", has_text="History")).not_to_have_css("border-bottom-color", "rgba(0, 0, 0, 0)"),
        expect(page.locator(".viewtabs:not(.dtabs) button.active")).to_have_css("border-bottom-color", re.compile("rgb")),
    ))
    check("files: choosing a text file shows its text with the line numbers, size and encoding", lambda: (
        expect(page.locator(".fpreview .difftitle  b")).to_have_text("both.txt"),
        expect(page.locator(".fpreview .fcode")).to_have_text(both["text"].rstrip("\n")),
        expect(page.locator(".fpreview .fgutter")).to_have_text("\n".join(str(i + 1) for i in range(both["text"].count("\n")))),
        expect(page.locator(".fpreview .difftitle .chip").nth(1)).to_have_text("UTF-8"),
        expect(page.locator(".fpreview .difftitle .chip")).to_have_count(4),
    ))
    page.locator(".fpreview .titleactions button").nth(0).click()
    check("files: the title has a button that copies the contents", lambda: _assert_equal(page.evaluate("() => navigator.clipboard.readText()"), both["text"]))
    page.locator(".fpreview .titleactions button").nth(1).click()
    check("files: and one that shows the file in the file manager", lambda: _assert_equal(last_call("show_in_file_manager")["path"], "both.txt"))

    def top_files():
        return page.evaluate("() => [...document.querySelectorAll('.frow')].filter(r => r.getAttribute('aria-level') === '1' && !r.hasAttribute('aria-expanded')).map(r => r.querySelector('.fname').textContent).filter(n => !n.startsWith('caf'))")
    top = [x for x in fixture["files"] if "/" not in x["path"] and not x["path"].startswith("caf")]
    check("files: the columns are named, and the name is the order at first", lambda: (
        expect(page.locator(".flist .fcol")).to_have_text(["Name", "Size", "Modified"]),
        expect(page.locator(".flist .fcol.name")).to_have_class(re.compile("on")),
    ))
    page.locator(".flist .fcol.size").click()
    by_size = [x["path"] for x in sorted(top, key=lambda x: (-(x["size"] if x["size"] is not None else -1), x["path"].lower()))]
    check("files: a click on Size puts the biggest first; the folders stay on top", lambda: (
        _assert_equal([x for x in top_files()], [x for x in by_size]),
        expect(page.locator(".frow").first).to_have_attribute("aria-expanded", re.compile("true|false")),
    ))
    page.locator(".flist .fcol.size").click()
    check("files: a second click turns it around", lambda: _assert_equal(top_files(), list(reversed(by_size))))
    page.locator(".flist .fcol.name").click()
    check("files: Name goes back to the names", lambda: _assert_equal(top_files(), sorted(top_files(), key=lambda n: n.lower())))
    if args.shots:
        page.screenshot(path=f"{args.shots}/files-light.png")
        page.evaluate("() => document.documentElement.setAttribute('data-theme', 'dark')")
        page.screenshot(path=f"{args.shots}/files-dark.png")
        page.evaluate("() => document.documentElement.removeAttribute('data-theme')")
    frow("logo.bin").click()
    check("files: a binary file is said so, with its size", lambda: expect(page.locator(".fpreview .diffmsg")).to_have_text("This is not a text file (10 B)."))
    frow("huge.log").click()
    check("files: a file too large is not shown", lambda: expect(page.locator(".fpreview .diffmsg")).to_contain_text("too large to show (3.0 MB)"))
    frow("old.txt").click()
    check("files: a tracked file that is not on the disk is said so", lambda: expect(page.locator(".fpreview .diffmsg")).to_have_text("This file is not on the disk: it was deleted."))
    page.get_by_placeholder("Filter files…").fill("app")
    check("files: the filter keeps what matches with its folders open, and counts it", lambda: (
        expect(frows).to_have_count(2),
        expect(frow("src")).to_have_attribute("aria-expanded", "true"),
        expect(frow("App.tsx")).to_have_count(1),
        expect(page.locator(".filesview .fcount")).to_have_text("1 file"),
    ))
    page.get_by_placeholder("Filter files…").fill("zzzzzz")
    check("files: nothing matches: it says so", lambda: expect(page.locator(".filesview .flist ~ .diffmsg, .filesview .ftree > .diffmsg")).to_have_text("No file matches."))
    page.get_by_placeholder("Filter files…").press("Escape")
    check("files: Escape clears the filter", lambda: expect(frows).to_have_count(3 + sum(1 for p in files_paths if "/" not in p)))
    frow("src").click(button="right")
    check("files: the context menu of a folder offers the file manager", lambda: expect(page.locator(".ctxmenu button")).to_have_text(["Open terminal here", "Copy path", "Show in file manager"]))
    page.locator(".ctxmenu button", has_text="Show in file manager").click()
    check("files: and the choice asks for that folder", lambda: _assert_equal(last_call("show_in_file_manager")["path"], "src"))
    frow("README.md").click(button="right")
    check("files: a file offers to open it, with the history and a terminal", lambda: expect(page.locator(".ctxmenu button")).to_have_text(["File history…", "Open", "Open terminal here", "Copy path", "Show in file manager"]))
    page.locator(".ctxmenu button", has_text="Show in file manager").click()
    check("files: a file too", lambda: _assert_equal(last_call("show_in_file_manager")["path"], "README.md"))
    frow("README.md").click(button="right")
    page.locator(".ctxmenu button", has_text="File history").click()
    if args.shots:
        page.screenshot(path=f"{args.shots}/file-history.png")
    check("file history: the menu of a file opens its history, the newest commit chosen and its diff shown", lambda: (
        expect(page.locator(".filehistory h2")).to_contain_text("README.md"),
        expect(page.locator(".filehistory h2")).to_contain_text("3 commits"),
        expect(page.locator(".filehistory .fhlist li")).to_have_count(3),
        expect(page.locator(".filehistory .fhlist li.sel .fname")).to_have_text("Tidy README.md"),
        expect(page.locator(".filehistory .diffpane .difftitle .fpath")).to_have_text("README.md"),
    ))
    page.keyboard.press("ArrowDown")
    check("file history: the arrows move through the commits, with the path the file had then", lambda: (
        expect(page.locator(".filehistory .fhlist li.sel .fname")).to_have_text("Rename it"),
        _assert_equal(last_call("commit_file_diff")["origPath"], "old-README.md"),
    ))
    page.keyboard.press("End")
    check("file history: a commit that did not delete the file can be restored", lambda: expect(page.get_by_role("button", name="Restore this version…")).to_be_enabled())
    page.get_by_role("button", name="Restore this version…").click()
    check("file history: restoring asks first and says what is lost", lambda: (
        expect(page.locator(".filehistory")).to_have_count(0),
        expect(page.locator(".modal")).to_contain_text("old-README.md"),
        expect(page.locator(".modal")).to_contain_text("not committed"),
    ))
    page.get_by_role("button", name="Restore", exact=True).click()
    check("file history: and then it restores that commit with the name the file had in it", lambda: (
        _assert_equal(last_call("restore_file")["oid"], "a" * 40),
        _assert_equal(last_call("restore_file")["path"], "old-README.md"),
    ))
    frow("README.md").click(button="right")
    page.locator(".ctxmenu button", has_text="File history").click()
    page.keyboard.press("Escape")
    check("file history: Escape closes it", lambda: expect(page.locator(".filehistory")).to_have_count(0))
    page.locator(".filesview .flist").focus()
    page.keyboard.press("Home")
    page.keyboard.press("ArrowDown")
    page.keyboard.press("ArrowDown")
    page.keyboard.press("ArrowRight")
    check("files: the keyboard moves through the rows and opens a folder with the right arrow", lambda: (
        expect(frow("src")).to_have_attribute("aria-selected", "true"),
        expect(frow("src")).to_have_attribute("aria-expanded", "true"),
    ))
    page.keyboard.press("ArrowDown")
    page.keyboard.press("ArrowLeft")
    check("files: the left arrow goes up to the folder, and closes it", lambda: (
        expect(frow("src")).to_have_attribute("aria-selected", "true"),
        expect(frow("src")).to_have_attribute("aria-expanded", "true"),
    ))
    page.keyboard.press("ArrowLeft")
    check("files: again", lambda: expect(frow("src")).to_have_attribute("aria-expanded", "false"))
    page.evaluate("() => { window.__files = [...window.__files, { path: 'brand-new.txt', size: 1, modified: 1 }]; }")
    page.keyboard.press("F5")
    check("files: when the state of the repository changes the list is read again", lambda: expect(frow("brand-new.txt")).to_have_count(1))
    page.evaluate("() => { window.__files = window.__files.filter((f) => f.path !== 'brand-new.txt'); }")
    page.keyboard.press("F5")
    check("files: and a file that went away is gone", lambda: expect(frow("brand-new.txt")).to_have_count(0))
    title("View").click()
    check("menus: View lists the three views, the one shown is marked", lambda: (
        expect(item("Filesystem").locator(".check")).to_have_text("✓"),
        expect(item("Changes").locator(".check")).to_have_text(""),
    ))
    item("Changes").click()
    check("menus: choosing Changes from View shows it", lambda: expect(page.locator(".viewtabs:not(.dtabs) button.active")).to_have_text(re.compile(r"^Changes\s*\d*$")))
    title("View").click()
    item("Filesystem").click()
    check("menus: and Filesystem", lambda: expect(page.locator(".filesview")).to_be_visible())
    page.locator(".viewtabs:not(.dtabs)").get_by_role("tab", name="Changes").click()
