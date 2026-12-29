"""UI test, area `staging`.

Staging, discarding and committing: files, blocks and lines, the commit box, the automatic refresh.

Every area runs after the previous ones, on the same page: `run(env)` takes what it needs from `env`."""
import json  # noqa: F401
import re  # noqa: F401

from playwright.sync_api import expect  # noqa: F401

from support import config_of, _assert_equal, assert_true, calls, check, clipboard_of, last_call_of, menubar_of, open_folders_of  # noqa: F401


def run(env):
    args = env.args
    fixture = env.fixture
    long_diff = env.long_diff
    page = env.page
    last_call = last_call_of(page)
    pick = env.pick
    # --- M2: staging, discarding, committing ---------------------------------------------------
    def row_of(path, group):
        return page.locator(f'.fgroup[data-group="{group}"] li', has=page.get_by_role("button", name=path, exact=False)).first

    def row_button(path, group, label):
        li = row_of(path, group)
        li.hover()
        li.get_by_role("button", name=f"{label}: {path}", exact=False).click()

    row_button("notes.txt", "untracked", "Stage")
    check("stage button of a file sends its path", lambda: _assert_equal(last_call("stage_files")["paths"], ["notes.txt"]))
    row_button("renamed.txt", "staged", "Unstage")
    check("unstage of a rename sends both names", lambda: _assert_equal(last_call("unstage_files")["paths"], ["renamed.txt", "rename-me.txt"]))
    page.get_by_role("button", name="Stage all", exact=True).first.click()
    check("Stage all of a list sends the paths of that list", lambda: assert_true(len(last_call("stage_files")["paths"]) >= 2))
    page.get_by_role("button", name="Unstage all", exact=True).click()
    check("Unstage all", lambda: assert_true(calls(page, "unstage_all") == 1))

    n_discard = calls(page, "discard_files")
    row_button("crlf.txt", "unstaged", "Discard changes")
    check("discarding asks first, and says what is lost", lambda: (
        expect(page.get_by_role("alertdialog")).to_be_visible(),
        expect(page.get_by_role("alertdialog")).to_contain_text("crlf.txt"),
        expect(page.get_by_role("alertdialog")).to_contain_text("cannot be recovered"),
    ))
    page.get_by_role("button", name="Cancel").click()
    check("Cancel discards nothing", lambda: (
        expect(page.get_by_role("alertdialog")).to_have_count(0),
        _assert_equal(calls(page, "discard_files"), n_discard),
    ))
    row_button("crlf.txt", "unstaged", "Discard changes")
    page.keyboard.press("Escape")
    check("Escape cancels too", lambda: _assert_equal(calls(page, "discard_files"), n_discard))
    row_button("crlf.txt", "unstaged", "Discard changes")
    page.get_by_role("alertdialog").get_by_role("button", name="Discard").click()
    check("confirming discards that file only", lambda: _assert_equal(last_call("discard_files")["paths"], ["crlf.txt"]))
    row_button("notes.txt", "untracked", "Delete file")
    check("a new file says it is deleted", lambda: expect(page.get_by_role("alertdialog")).to_contain_text("Delete the new file"))
    page.get_by_role("button", name="Cancel").click()

    # Rows and blocks of the diff.
    pick("App.tsx", "Changes")
    page.wait_for_selector(".hunkbar")
    token = fixture["diffs"]["unstaged:src/App.tsx"]["token"]
    hunks = fixture["diffs"]["unstaged:src/App.tsx"]["hunks"]
    check("every block has its bar", lambda: expect(page.locator(".hunkbar")).to_have_count(len(hunks)))
    check("every block says where it is and what it changes", lambda: (
        expect(page.locator(".hunkbar .hunkinfo")).to_have_count(len(hunks)),
        expect(page.locator(".hunkbar .hunkinfo").first).to_contain_text("Line "),
        expect(page.locator(".hunkbar .hunkinfo .fstat").first).to_contain_text("+"),
    ))
    check("the title of the diff has the letter of the file", lambda: expect(page.locator(".diffpane .difftitle .st").first).to_have_text("M"))
    sel = lambda: page.locator(".fgroup li.sel .fname").inner_text()
    first = sel()
    page.locator(".fgroup li.sel .fileitem").focus()
    page.keyboard.press("ArrowUp")
    check("changes: the up arrow moves to the file above, and the focus goes with it", lambda: (
        assert_true(sel() != first),
        assert_true(page.evaluate("() => document.activeElement.closest('li').classList.contains('sel')")),
    ))
    page.keyboard.press("ArrowDown")
    check("changes: the down arrow goes back", lambda: _assert_equal(sel(), first))
    page.keyboard.press("Home")
    check("changes: Home goes to the first file of the first list", lambda: _assert_equal(page.locator(".fgroup li.sel .fname").inner_text(), page.locator(".fgroup li .fname").first.inner_text()))
    page.keyboard.press("End")
    check("changes: End goes to the last file", lambda: _assert_equal(page.locator(".fgroup li.sel .fname").inner_text(), page.locator(".fgroup li .fname").last.inner_text()))
    pick("App.tsx", "Changes")
    page.wait_for_selector(".hunkbar")
    page.locator(".diffpane .difftitle .fileact").click()
    check("Stage file, in the title of the diff, stages the file", lambda: (
        expect(page.locator(".diffpane .difftitle .fileact")).to_contain_text("file"),
        _assert_equal(last_call("stage_files")["paths"], ["src/App.tsx"]),
    ))
    check("Stage file is as tall as the view switch and has its font size", lambda: (
        _assert_equal(page.locator(".difftitle .fileact").evaluate("e => e.getBoundingClientRect().height"), page.locator(".difftitle .viewseg").evaluate("e => e.getBoundingClientRect().height")),
        _assert_equal(page.locator(".difftitle .fileact").evaluate("e => getComputedStyle(e).fontSize"), page.locator(".difftitle .viewseg button").first.evaluate("e => getComputedStyle(e).fontSize")),
    ))
    check("the buttons of the changes have an icon; discard is red and stage is not", lambda: (
        expect(page.locator(".fgroup header .actbtn svg").first).to_be_visible(),
        expect(page.locator(".hunkbar .actbtn.danger").first).to_be_visible(),
        expect(page.locator(".fgroup li .rowbtn.stage").first).to_be_attached(),
    ))
    # Long stretches of unchanged lines are folded (3 lines of context at each side), one click shows them.
    def folds_of(rows):
        n, out, i = len(rows), 0, 0
        while i < n:
            if rows[i]["kind"] != "equal":
                i += 1
                continue
            end = i
            while end < n and rows[end]["kind"] == "equal":
                end += 1
            if (end if end == n else end - 3) - (0 if i == 0 else i + 3) >= 2:
                out += 1
            i = end
        return out
    nfolds = folds_of(fixture["diffs"]["unstaged:src/App.tsx"]["rows"])
    check("long unchanged stretches are folded", lambda: expect(page.locator(".diffbody .fold")).to_have_count(nfolds))
    page.evaluate("(d) => { window.__oldDiff = window.__F.diffs['unstaged:old.txt']; window.__F.diffs['unstaged:old.txt'] = d; }", long_diff)
    pick("old.txt", "Changes")
    page.wait_for_selector(".hunkbar")
    check("a long file keeps 3 lines at each side of the change and folds the rest", lambda: (
        expect(page.locator(".diffbody .fold")).to_have_count(2),
        expect(page.locator(".diffbody .fold").first).to_have_text("12 unchanged lines"),
        expect(page.locator(".diffbody .sl")).to_have_count(7),
    ))
    page.locator(".diffbody .fold").first.click()
    check("a click on a fold shows its lines", lambda: (
        expect(page.locator(".diffbody .fold")).to_have_count(1),
        expect(page.locator(".diffbody .sl")).to_have_count(19),
    ))
    check("a deleted file: letter in the title, name crossed out in the title and in the list", lambda: (
        expect(page.locator(".diffpane .difftitle .st").first).to_have_text("D"),
        expect(page.locator(".diffpane .fpath.gone")).to_have_count(1),
        expect(page.locator(".fgroup li.deleted")).to_have_count(1),
    ))
    page.evaluate("() => { window.__F.diffs['unstaged:old.txt'] = window.__oldDiff; }")
    pick("App.tsx", "Changes")
    page.wait_for_selector(".hunkbar")
    page.get_by_role("button", name="Stage block", exact=True).first.click()
    check("Stage block sends the rows of the block and the token of the diff", lambda: (
        _assert_equal(last_call("apply_rows")["action"], "stage"),
        _assert_equal(last_call("apply_rows")["rows"], list(range(hunks[0]["start"], hunks[0]["end"]))),
        _assert_equal(last_call("apply_rows")["token"], token),
        _assert_equal(last_call("apply_rows")["path"], "src/App.tsx"),
    ))
    page.locator(".sl.changed input[type=checkbox]").first.check()
    check("picking a row shows the count and the actions", lambda: (
        expect(page.locator(".pickbar")).to_contain_text("1 line selected"),
        expect(page.get_by_role("button", name="Stage selected", exact=True)).to_be_visible(),
        expect(page.get_by_role("button", name="Discard selected")).to_be_visible(),
    ))
    if args.shots:
        page.locator(".commitbox").get_by_label("Summary").fill("Rename the main element")
        page.get_by_role("button", name="Stage selected", exact=True).scroll_into_view_if_needed()
        page.screenshot(path=f"{args.shots}/workspace-m2-light.png")
        page.locator(".commitbox").get_by_label("Summary").fill("")
    page.get_by_role("button", name="Stage selected", exact=True).click()
    check("Stage selected sends only the picked rows", lambda: _assert_equal(len(last_call("apply_rows")["rows"]), 1))
    n_rows = calls(page, "apply_rows")
    page.get_by_role("button", name="Discard selected").click()
    check("discarding rows asks first", lambda: (
        expect(page.get_by_role("alertdialog")).to_contain_text("App.tsx"),
        _assert_equal(calls(page, "apply_rows"), n_rows),
    ))
    page.get_by_role("alertdialog").get_by_role("button", name="Discard").click()
    check("and then discards", lambda: _assert_equal(last_call("apply_rows")["action"], "discard"))

    # The same diff in one column: the same blocks, the same rows, the same actions.
    view_group = page.get_by_role("group", name="How the diff is shown")
    check("diff view: side by side is the one shown, and there is a switch for the other", lambda: (
        expect(view_group.get_by_role("button", name="Side by side")).to_have_attribute("aria-pressed", "true"),
        expect(view_group.get_by_role("button", name="Unified")).to_have_attribute("aria-pressed", "false"),
        expect(page.locator(".diffbody .ul")).to_have_count(0),
    ))
    rows_of = fixture["diffs"]["unstaged:src/App.tsx"]["rows"]
    n_lines = sum(2 if r["kind"] == "changed" else 1 for r in rows_of)
    n_picks = sum(1 for r in rows_of if r["kind"] != "equal")
    view_group.get_by_role("button", name="Unified").click()
    check("diff view: Unified is one column: removed lines, added lines and context, with both numbers", lambda: (
        expect(page.locator(".diffbody .sl")).to_have_count(0),
        expect(page.locator(".diffbody .ul")).to_have_count(n_lines),
        expect(page.locator(".diffbody .ul.del").first).to_be_visible(),
        expect(page.locator(".diffbody .ul.add").first).to_be_visible(),
        expect(page.locator(".diffbody .ul.equal").first).to_be_visible(),
        expect(page.locator(".diffbody .ul.del .sign").first).to_have_text("−"),
        expect(page.locator(".diffbody .ul.add .sign").first).to_have_text("+"),
        expect(page.locator(".diffbody .ul.del mark").first).to_be_visible(),
    ))
    if args.shots:
        page.screenshot(path=f"{args.shots}/diff-unified-changes-light.png")
        page.evaluate("() => document.documentElement.setAttribute('data-theme', 'dark')")
        page.screenshot(path=f"{args.shots}/diff-unified-changes-dark.png")
        page.evaluate("() => document.documentElement.removeAttribute('data-theme')")
    check("diff view: the choice is remembered with the settings", lambda: _assert_equal(
        config_of(page, 'settings')['diffView'], "unified"))
    opts = page.locator(".diffopts")
    check("diff options: the two switches are icons with their names, not words", lambda: (
        expect(opts.locator("button.icon")).to_have_count(2),
        expect(opts.get_by_role("button", name="Wrap", exact=True)).to_have_text(""),
        expect(opts.get_by_role("button", name="Ignore spaces")).to_have_text(""),
        expect(opts.get_by_role("button", name="Wrap", exact=True).locator("svg")).to_have_count(1),
        expect(opts.get_by_role("button", name="Wrap", exact=True)).to_have_attribute("title", re.compile("^Wrap — ")),
    ))
    opts.get_by_role("button", name="Wrap", exact=True).click()
    check("diff options: wrapping long lines is remembered and changes the white-space of the rows", lambda: (
        expect(page.locator(".diffbody.wrap")).to_have_count(1),
        _assert_equal(page.locator(".diffbody .ul").first.evaluate("e => getComputedStyle(e).whiteSpace"), "pre-wrap"),
        _assert_equal(config_of(page, 'settings')['diffWrap'], True),
    ))
    opts.get_by_role("button", name="Wrap", exact=True).click()
    opts.get_by_label("Unchanged lines around a change").select_option("10")
    check("diff options: the lines around a change are remembered", lambda: _assert_equal(
        config_of(page, 'settings')['diffContext'], 10))
    opts.get_by_label("Unchanged lines around a change").select_option("3")
    before_ws = calls(page, "file_diff")
    opts.get_by_role("button", name="Ignore spaces").click()
    check("diff options: ignoring spaces asks for the diff again, with the rule, and stops the staging by lines", lambda: (
        page.wait_for_function("(n) => window.__calls.filter(x => x[0] === 'file_diff').length > n", arg=before_ws),
        _assert_equal(last_call("file_diff")["whitespace"], "all"),
        expect(page.locator(".diffbody input[type=checkbox]")).to_have_count(0),
        expect(page.locator(".hunkbar")).to_have_count(0),
        expect(page.locator(".difftitle")).to_contain_text("Spaces are ignored"),
    ))
    opts.get_by_role("button", name="Ignore spaces").click()
    check("diff options: turning it off gives the staging back", lambda: (
        expect(page.locator(".hunkbar").first).to_be_visible(),
        _assert_equal(last_call("file_diff")["whitespace"], None),
    ))
    check("diff view: the blocks keep their bars and every changed row can be picked once", lambda: (
        expect(page.locator(".hunkbar")).to_have_count(len(hunks)),
        expect(page.locator(".diffbody .ul input[type=checkbox]")).to_have_count(n_picks),
    ))
    page.locator(".diffbody .ul.del input[type=checkbox]").first.check()
    check("diff view: picking a row in Unified selects the whole row (both of its lines)", lambda: (
        expect(page.locator(".pickbar")).to_contain_text("1 line selected"),
        expect(page.locator(".diffbody .ul.picked").first).to_be_visible(),
    ))
    n_rows2 = calls(page, "apply_rows")
    page.get_by_role("button", name="Stage selected", exact=True).click()
    check("diff view: Stage selected from Unified sends the row, as in side by side", lambda: (
        _assert_equal(calls(page, "apply_rows"), n_rows2 + 1),
        _assert_equal(len(last_call("apply_rows")["rows"]), 1),
    ))
    page.get_by_role("button", name="Stage block", exact=True).first.click()
    check("diff view: Stage block from Unified sends the rows of the block", lambda: _assert_equal(last_call("apply_rows")["rows"], list(range(hunks[0]["start"], hunks[0]["end"]))))
    view_group.get_by_role("button", name="Side by side").click()
    check("diff view: and back to side by side", lambda: (expect(page.locator(".diffbody .ul")).to_have_count(0), expect(page.locator(".diffbody .sl").first).to_be_visible()))

    # A new file has nothing to put on the left: it starts in one column, whatever the usual view is.
    one_column = lambda: (
        expect(view_group.get_by_role("button", name="Unified")).to_have_attribute("aria-pressed", "true"),
        expect(page.locator(".diffbody .sl")).to_have_count(0),
        expect(page.locator(".diffbody .ul").first).to_be_visible(),
    )
    two_columns = lambda: (
        expect(view_group.get_by_role("button", name="Side by side")).to_have_attribute("aria-pressed", "true"),
        expect(page.locator(".diffbody .ul")).to_have_count(0),
        expect(page.locator(".diffbody .sl").first).to_be_visible(),
    )
    pick("notes.txt", "Untracked")
    expect(page.locator(".difftitle .fpath b")).to_have_text("notes.txt")
    check("new file: shown in one column, and the usual view stays side by side", lambda: (
        one_column(),
        _assert_equal(config_of(page, 'settings')['diffView'], "split"),
    ))
    page.get_by_role("button", name="Stage block", exact=True).first.click()
    check("new file: Stage block sends its rows", lambda: _assert_equal(
        last_call("apply_rows")["rows"], list(range(len(fixture["diffs"]["unstaged:notes.txt"]["rows"])))))
    view_group.get_by_role("button", name="Side by side").click()
    check("new file: side by side can still be chosen", two_columns)
    pick("docs/piano.md", "Staged")
    expect(page.locator(".difftitle .fpath b")).to_have_text("piano.md")
    check("new file: that choice is for that file, another new one (staged) starts in one column", one_column)
    pick("old.txt")
    expect(page.locator(".difftitle .fpath b")).to_have_text("old.txt")
    check("deleted file: shown in one column too", one_column)
    view_group.get_by_role("button", name="Side by side").click()
    check("deleted file: side by side can still be chosen", two_columns)
    pick("both.txt", "Staged")
    expect(page.locator(".difftitle .fpath b")).to_have_text("both.txt")
    check("new file: a file that is neither new nor deleted goes back to the usual view", two_columns)

    pick("both.txt", "Staged")
    page.wait_for_selector(".hunkbar")
    check("staged file: unstage only, nothing to discard", lambda: (
        expect(page.get_by_role("button", name="Unstage block").first).to_be_visible(),
        expect(page.get_by_role("button", name="Discard block")).to_have_count(0),
    ))
    pick("logo.bin", "Untracked")
    check("binary file: no row controls", lambda: expect(page.locator(".hunkbar")).to_have_count(0))

    # The commit box.
    box = page.locator(".commitbox")
    check("commit is disabled without a summary", lambda: expect(box.get_by_role("button", name="Commit", exact=True)).to_be_disabled())
    box.get_by_label("Summary").fill("My summary")
    box.get_by_label("Description").fill("Some details")
    check("commit is enabled with a summary and staged files", lambda: expect(box.get_by_role("button", name="Commit", exact=True)).to_be_enabled())
    box.get_by_role("button", name="Commit", exact=True).click()
    check("commit sends summary and description", lambda: (
        _assert_equal(last_call("commit")["message"], "My summary\n\nSome details"),
        _assert_equal(last_call("commit")["amend"], False),
        expect(page.locator(".banner.info")).to_contain_text("Committed abc1234: My summary"),
        expect(box.get_by_label("Summary")).to_have_value(""),
    ))
    if args.shots:
        page.locator(".banner.info").screenshot(path=f"{args.shots}/banner-info.png")
    page.locator(".banner.info").get_by_role("button", name="Close").click()
    check("the green bar has a cross, and it closes the bar", lambda: expect(page.locator(".banner.info")).to_have_count(0))
    check("commit box: header and the length of the summary", lambda: (
        expect(box.locator(".commithead")).to_contain_text("Commit"),
        expect(box.locator(".count")).to_have_text("0/72"),
    ))
    # The last messages of the branch, to start from one of them.
    recent = box.get_by_role("button", name="Recent")
    recent.click()
    items = page.locator(".ctxmenu").get_by_role("menuitem")
    check("recent messages: the last five of the branch, by their first line, with the whole message as a tooltip", lambda: (
        _assert_equal(last_call("recent_commit_messages")["repo"], fixture["repo"]["root"]),
        expect(items).to_have_count(5),
        expect(items.nth(0)).to_have_text("Newest subject"),
        expect(items.nth(0)).to_have_attribute("title", "Newest subject\n\nNewest body"),
        assert_true(page.locator(".ctxmenu").evaluate("e => { const r = e.getBoundingClientRect(); return r.width <= 500 && r.right <= innerWidth && r.bottom <= innerHeight; }")),
    ))
    if args.shots:
        page.screenshot(path=f"{args.shots}/recent-messages.png")
    items.nth(2).click()
    check("recent messages: the one chosen fills the summary and the description, and nothing is committed", lambda: (
        expect(page.locator(".ctxmenu")).to_have_count(0),
        expect(box.get_by_label("Summary")).to_have_value("Same subject"),
        expect(box.get_by_label("Description")).to_have_value("Second"),
        expect(box.get_by_label("Summary")).to_be_focused(),
        _assert_equal(calls(page, "commit"), 1),
    ))
    page.evaluate("() => { window.__recent = []; }")
    recent.click()
    check("recent messages: a branch without commits says so", lambda: (
        expect(items).to_have_count(1),
        expect(items).to_be_disabled(),
        expect(items).to_have_text("No commits on this branch yet"),
    ))
    page.keyboard.press("Escape")
    page.evaluate("() => { window.__recent = null; }")
    box.get_by_label("Summary").fill("")
    box.get_by_label("Description").fill("")
    box.get_by_label("Amend last commit").check()
    check("amend fills in the last message and warns", lambda: (
        expect(box.get_by_label("Summary")).to_have_value("Previous subject"),
        expect(box.get_by_label("Description")).to_have_value("Previous body"),
        expect(box).to_contain_text("do not do it if it is already pushed"),
    ))
    box.get_by_label("Summary").press("Control+Enter")
    check("Ctrl+Enter commits, as an amend", lambda: (
        page.wait_for_function("() => window.__calls.filter(x => x[0] === 'commit').length === 2"),
        _assert_equal(last_call("commit")["amend"], True),
    ))
    pick("ünï cödé.txt")
    before = calls(page, "git_status")
    page.keyboard.press("F5")
    check("F5 asks for the status again and keeps the selection", lambda: (
        page.wait_for_function("(n) => window.__calls.filter(x => x[0] === 'git_status').length > n", arg=before),
        expect(page.locator(".difftitle .fpath")).to_have_text("dir with space/ünï cödé.txt"),
    ))
    before = calls(page, "git_status")
    page.evaluate("(r) => window.__emit('repo-changed', r)", "/somewhere/else")
    page.wait_for_timeout(300)
    check("repo-changed: starts the watcher of the open repository", lambda: (
        page.wait_for_function("(r) => window.__calls.some(x => x[0] === 'watch_repository' && x[1].repo === r)", arg=fixture["repo"]["root"]),
    ))
    check("repo-changed of another repository is ignored", lambda: (
        _assert_equal(calls(page, "git_status"), before),
    ))
    page.evaluate("(r) => window.__emit('repo-changed', r)", fixture["repo"]["root"])
    check("repo-changed of this repository refreshes by itself, keeping the selection", lambda: (
        page.wait_for_function("(n) => window.__calls.filter(x => x[0] === 'git_status').length > n", arg=before),
        expect(page.locator(".difftitle .fpath")).to_have_text("dir with space/ünï cödé.txt"),
    ))
    check("Commit is off while nothing is ready to commit", lambda: (
        expect(page.get_by_role("button", name="Commit", exact=True)).to_be_disabled(),
    ))

    # The bar of a long list takes its own room: an overlay bar (WebKitGTK) was drawn over the buttons at the right edge of
    # a row. The test browser hides its bars, so what is checked is the rule that gives the bar its width.
    bar = page.evaluate("() => getComputedStyle(document.querySelector('.filepane'), '::-webkit-scrollbar').width")
    check("changes list: its scrollbar is styled, so it takes its own room and does not cover the row buttons", lambda: _assert_equal(bar, "12px"))

    # The divider between the list of files and the diff.
    vsplit = page.locator(".changes > .vsplitter")
    w0 = page.locator(".filepane").evaluate("e => e.getBoundingClientRect().width")
    vb = vsplit.bounding_box()
    page.mouse.move(vb["x"] + vb["width"] / 2, vb["y"] + vb["height"] / 2)
    page.mouse.down()
    page.mouse.move(vb["x"] + vb["width"] / 2 + 80, vb["y"] + vb["height"] / 2, steps=4)
    page.mouse.up()
    check("changes: dragging the divider changes the width of the list of files, and it is remembered", lambda: (
        assert_true(abs(page.locator(".filepane").evaluate("e => e.getBoundingClientRect().width") - (w0 + 80)) < 3),
        assert_true(int(config_of(page, 'state')['panes']['changes']) > 300),
    ))
    vsplit.focus()
    page.keyboard.press("ArrowLeft")
    check("changes: the arrows move the divider", lambda: assert_true(
        abs(page.locator(".filepane").evaluate("e => e.getBoundingClientRect().width") - (w0 + 80 - 24)) < 3))
    page.mouse.move(vb["x"] + 40, vb["y"] + 40)
    vb2 = vsplit.bounding_box()
    page.mouse.move(vb2["x"] + vb2["width"] / 2, vb2["y"] + vb2["height"] / 2)
    page.mouse.down()
    page.mouse.move(0, vb2["y"] + vb2["height"] / 2, steps=4)
    page.mouse.up()
    check("changes: the list cannot get narrower than its least width", lambda: assert_true(
        page.locator(".filepane").evaluate("e => e.getBoundingClientRect().width") >= 219))
    vsplit.dblclick()
    check("changes: a double click gives the usual width back", lambda: (
        assert_true(abs(page.locator(".filepane").evaluate("e => e.getBoundingClientRect().width") - w0) < 3),
        _assert_equal(config_of(page, 'state')['panes'].get('changes'), None),
    ))

    # The number of changed files on the tab has the blue of the numbers of Push and Pull.
    tab_count = page.locator(".viewtabs:not(.dtabs)").get_by_role("tab", name="Changes").locator(".count")
    check("changes tab: the number of changed files stands out, in the blue of the push and pull numbers", lambda: (
        expect(tab_count).to_have_class(re.compile("attention")),
        expect(tab_count).to_have_css("background-color", re.compile(r"^rgb\(147, 197, 253\)$")),
        # The same pill as the badge of Push and Pull: size of the text, weight, height and room at the sides.
        expect(tab_count).to_have_css("font-size", "11px"),
        expect(tab_count).to_have_css("font-weight", "400"),
        expect(tab_count).to_have_css("line-height", "16px"),
        expect(tab_count).to_have_css("padding", "0px 5px"),
        expect(tab_count).to_have_css("border-radius", "8px"),
    ))
    if args.shots:
        page.locator(".viewtabs:not(.dtabs)").screenshot(path=f"{args.shots}/changes-tab-count.png")
