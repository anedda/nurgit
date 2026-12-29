"""UI test, area `blame`.

Blame: who last changed each line of the file chosen, as it was at the commit.

Every area runs after the previous ones, on the same page: `run(env)` takes what it needs from `env`."""
import json  # noqa: F401
import re  # noqa: F401

from playwright.sync_api import expect  # noqa: F401

from support import config_of, _assert_equal, assert_true, calls, check, clipboard_of, last_call_of, menubar_of, open_folders_of  # noqa: F401


def run(env):
    args = env.args
    fixture = env.fixture
    page = env.page
    last_call = last_call_of(page)
    rows_el = page.locator(".crow[role=row]")
    subjects = [r["subject"] for r in fixture["history"]["all"]["rows"]]
    # --- Blame: who last changed each line of the file chosen, as it was at the commit ---------------
    rename_oid = [r["oid"] for r in fixture["history"]["all"]["rows"] if r["subject"].startswith("Rename the changelog")][0]
    blame_of = fixture["blames"][rename_oid + ":docs/history.txt"]
    runs = sum(1 for i, l in enumerate(blame_of["lines"]) if i == 0 or blame_of["lines"][i - 1]["commit"] != l["commit"])
    # Its own start: the history, with the commit that renamed the file selected.
    page.get_by_role("tab", name="History").click()
    page.wait_for_selector(".crow[role=row]")
    page.locator(".crow[role=row]", has_text="Rename the changelog").first.click()
    page.locator(".dtabs").get_by_role("tab", name=re.compile("Changes")).click()
    page.locator(".cfiles li", has_text="history.txt").get_by_role("button").click()
    page.get_by_role("tab", name="Blame").click()
    page.wait_for_selector(".blamepane .bl")
    check("blame: the tab shows each line of the file with the commit that last changed it", lambda: (
        expect(page.locator(".dtabs button.active")).to_contain_text("Blame"),
        expect(page.locator(".blamepane .difftitle b")).to_have_text("docs/history.txt"),
        expect(page.locator(".blamepane .difftitle .muted")).to_have_text(f"{len(blame_of['lines'])} lines"),
        expect(page.locator(".blamepane .bl")).to_have_count(len(blame_of["lines"])),
        expect(page.locator(".blamepane .bl code")).to_have_text([l["text"] for l in blame_of["lines"]]),
        expect(page.locator(".blamepane .bl .ln")).to_have_text([str(l["number"]) for l in blame_of["lines"]]),
        expect(page.locator(".commitdetail .dleft .cfiles li")).to_have_count(2),
    ))
    check("blame: the commit, author and date are written once for each run of lines", lambda: (
        expect(page.locator(".blamepane .bl .plink")).to_have_count(runs),
        expect(page.locator(".blamepane .bl .bauthor").first).to_have_text("Test Author"),
        expect(page.locator(".blamepane .bl", has_text="GAMMA").locator(".plink")).to_have_text(rename_oid[:7]),
        expect(page.locator(".blamepane .bl .bdate").first).to_contain_text("2026"),
    ))
    check("blame: the rename is followed: the lines that did not change come from the commit before it", lambda: (
        expect(page.locator(".blamepane .bl", has_text="alpha").locator(".plink")).not_to_have_text(rename_oid[:7]),
        expect(page.locator(".blamepane .bl", has_text="alpha").locator(".binfo")).to_have_attribute("title", re.compile("Start the changelog")),
    ))
    check("blame: every commit has its colour at the left edge", lambda: assert_true(
        page.locator(".blamepane .bl").first.evaluate("e => getComputedStyle(e).borderLeftColor") !=
        page.locator(".blamepane .bl", has_text="GAMMA").evaluate("e => getComputedStyle(e).borderLeftColor")))
    # The divider between the files of the commit and what is beside them: one width for Changes, Blame and the comparison.
    left_w = lambda: page.locator(".commitdetail .dleft").evaluate("e => e.getBoundingClientRect().width")
    vsplit = page.locator(".commitdetail .dbody > .vsplitter")
    detail_tab = lambda name: page.locator(".dtabs").get_by_role("tab", name=re.compile(name)).click()
    detail_tab("Changes")
    w0 = left_w()
    vb = vsplit.bounding_box()
    page.mouse.move(vb["x"] + vb["width"] / 2, vb["y"] + vb["height"] / 2)
    page.mouse.down()
    page.mouse.move(vb["x"] + vb["width"] / 2 + 80, vb["y"] + vb["height"] / 2, steps=4)
    page.mouse.up()
    check("commit detail: dragging the divider changes the width of the list of files, and it is remembered", lambda: (
        assert_true(abs(left_w() - (w0 + 80)) < 3),
        assert_true(abs(int(config_of(page, "state")["panes"]["detail"]) - (w0 + 80)) < 3),
    ))
    detail_tab("Blame")
    check("commit detail: the Blame tab has the same divider and the same width", lambda: (
        expect(vsplit).to_have_count(1),
        assert_true(abs(left_w() - (w0 + 80)) < 3),
    ))
    page.locator(".crow[role=row]", has_text="Start the changelog").first.click(modifiers=["Control"])
    page.wait_for_selector(".comparepanel .cfiles li")
    check("commit detail: the comparison of two commits has the divider too, with that width", lambda: (
        expect(page.locator(".comparepanel .dbody > .vsplitter")).to_have_count(1),
        assert_true(abs(left_w() - (w0 + 80)) < 3),
    ))
    page.locator(".crows").press("Escape")
    page.wait_for_selector(".blamepane .bl")
    vsplit.focus()
    page.keyboard.press("ArrowLeft")
    check("commit detail: the arrows move the divider", lambda: assert_true(abs(left_w() - (w0 + 80 - 24)) < 3))
    vsplit.dblclick()
    check("commit detail: a double click gives the usual width back", lambda: (
        assert_true(abs(left_w() - w0) < 3),
        _assert_equal(config_of(page, "state")["panes"].get("detail"), None),
    ))
    if args.shots:
        page.screenshot(path=f"{args.shots}/blame-light.png")
        page.evaluate("() => document.documentElement.setAttribute('data-theme', 'dark')")
        page.screenshot(path=f"{args.shots}/blame-dark.png")
        page.evaluate("() => document.documentElement.removeAttribute('data-theme')")
    page.locator(".cfiles li", has_text="i18n.md").get_by_role("button").click()
    check("blame: another file of the commit gives its own blame", lambda: expect(page.locator(".blamepane .difftitle b")).to_have_text("docs/i18n.md"))
    page.locator(".cfiles li", has_text="history.txt").get_by_role("button").click()
    page.locator(".blamepane .bl", has_text="alpha").locator(".plink").click()
    check("blame: the id of a commit goes to that commit, and the tab stays", lambda: (
        expect(page.locator(".commitdetail h3")).to_have_text("Start the changelog"),
        expect(page.locator(".dtabs button.active")).to_contain_text("Blame"),
        expect(page.locator(".blamepane .difftitle b")).to_have_text("docs/changelog.txt"),
    ))
    rows_el.filter(has_text="Rename the changelog").click()
    check("blame: the file stays the same one when another commit that has it is chosen", lambda: expect(page.locator(".blamepane .difftitle b")).to_have_text("docs/history.txt"))
    page.evaluate("() => { window.__blameError = 'err.blame.binary'; }")
    page.locator(".cfiles li", has_text="i18n.md").get_by_role("button").click()
    check("blame: an error is said in words", lambda: expect(page.locator(".commitdetail .dbody .diffmsg")).to_have_text("A binary file has no lines to blame."))
    page.evaluate("() => { window.__blameError = null; window.__blameHold = true; }")
    page.locator(".cfiles li", has_text="history.txt").get_by_role("button").click()
    check("blame: while it is read the pane says so", lambda: expect(page.locator(".commitdetail .dbody .diffmsg")).to_have_text("Reading the history of the file…"))
    page.evaluate("() => { window.__blameHold = false; window.__blameRelease && window.__blameRelease(); }")
    check("blame: and then shows the lines", lambda: expect(page.locator(".blamepane .bl")).to_have_count(len(blame_of["lines"])))
    page.get_by_role("tab", name="Changes", exact=False).last.click()
    n_blames = page.evaluate("() => window.__blameCalls")
    rows_el.filter(has_text="Document how to add a language").click()
    page.wait_for_timeout(300)
    check("blame: nothing is read while another tab is shown", lambda: _assert_equal(page.evaluate("() => window.__blameCalls"), n_blames))
    page.locator(".crows").focus()
    page.keyboard.press("Control+3")
    check("blame: Ctrl+3 shows the tab", lambda: (
        expect(page.locator(".dtabs button.active")).to_contain_text("Blame"),
        expect(page.locator(".dtabs .keys kbd")).to_have_text(["Ctrl 1", "Ctrl 2", "Ctrl 3", "Ctrl 4"]),
    ))
    # The divider between the list and the panel.
    split = page.locator(".history .splitter")
    h0 = page.locator(".commitlist").evaluate("e => e.getBoundingClientRect().height")
    sb = split.bounding_box()
    page.mouse.move(sb["x"] + sb["width"] / 2, sb["y"] + sb["height"] / 2)
    page.mouse.down()
    page.mouse.move(sb["x"] + sb["width"] / 2, sb["y"] + sb["height"] / 2 - 60, steps=4)
    page.mouse.up()
    check("history: dragging the divider changes the height of the list, and it is remembered", lambda: (
        assert_true(abs(page.locator(".commitlist").evaluate("e => e.getBoundingClientRect().height") - (h0 - 60)) < 3),
        assert_true(int(config_of(page, 'state')['historySplit']) > 100),
    ))
    split.focus()
    page.keyboard.press("ArrowDown")
    check("history: the arrows move the divider", lambda: assert_true(
        abs(page.locator(".commitlist").evaluate("e => e.getBoundingClientRect().height") - (h0 - 60 + 24)) < 3))
    split.dblclick()
    check("history: a double click gives the half and half back", lambda: (
        assert_true(abs(page.locator(".commitlist").evaluate("e => e.getBoundingClientRect().height") - h0) < 3),
        _assert_equal(config_of(page, 'state').get('historySplit'), None),
    ))
    page.get_by_role("tab", name="Changes", exact=False).last.click()
    rows_el.filter(has_text="Rename the changelog").click()

    page.locator(".crows").focus()
    page.keyboard.press("End")
    check("history: End selects the last commit, ArrowUp the one before", lambda: (
        expect(page.locator(".crow.sel")).to_contain_text("Initial commit"),
    ))
    page.keyboard.press("ArrowUp")
    check("history: arrow keys move the selection", lambda: expect(page.locator(".crow.sel")).not_to_contain_text("Initial commit"))
    page.keyboard.press("Home")
    check("history: Home goes back to the newest", lambda: expect(page.locator(".crow.sel")).to_contain_text(subjects[0]))

    check("history: a line separates the branches shown from the search", lambda: (
        expect(page.locator(".histbar > .sep")).to_have_count(1),
        expect(page.locator(".histbar > .scope + .sep + *").first).to_be_visible(),
    ))
    # Several commits selected together: Shift+click from the selected one, the menu of all of them.
    hist_rows = fixture["history"]["all"]["rows"]
    page.keyboard.press("Home")
    rows_el.nth(2).click(modifiers=["Shift"])
    check("history: Shift+click selects the commits between, and says how many", lambda: (
        expect(page.locator(".crow.sel")).to_have_count(3),
        expect(page.locator(".histbar")).to_contain_text("3 commits selected"),
    ))
    if args.shots:
        page.screenshot(path=f"{args.shots}/history-several.png")
    rows_el.nth(1).click(button="right")
    check("history: the menu on the selected commits is the one of all of them", lambda: expect(page.locator(".ctxmenu").get_by_role("menuitem")).to_have_text(["Squash these 3 commits into one…", "Cherry-pick these 3 commits"]))
    page.locator(".ctxmenu").get_by_role("menuitem", name="Cherry-pick these 3 commits").click()
    check("history: they are cherry-picked, the oldest first", lambda: _assert_equal(last_call("cherry_pick_many")["oids"], [hist_rows[2]["oid"], hist_rows[1]["oid"], hist_rows[0]["oid"]]))
    page.evaluate("(p) => { window.__plan = p; }", [{"oid": r["oid"], "subject": r["subject"], "message": r["subject"]} for r in reversed(hist_rows[:3])])
    rows_el.nth(1).click(button="right")
    page.locator(".ctxmenu").get_by_role("menuitem", name="Squash these 3 commits into one…").click()
    check("history: squashing opens the plan of the rebase with the oldest as it is and the others squashed", lambda: (
        expect(page.locator(".modal.rebase select")).to_have_count(3),
        expect(page.locator(".modal.rebase select").nth(0)).to_have_value("pick"),
        expect(page.locator(".modal.rebase select").nth(1)).to_have_value("squash"),
        expect(page.locator(".modal.rebase select").nth(2)).to_have_value("squash"),
    ))
    page.get_by_role("button", name="Start rebase").click()
    check("history: and starting it sends the steps onto the parent of the oldest", lambda: (
        _assert_equal(last_call("rebase_interactive")["onto"], hist_rows[2]["parents"][0]),
        _assert_equal([x["action"] for x in last_call("rebase_interactive")["steps"]], ["pick", "squash", "squash"]),
    ))
    page.evaluate("() => { window.__plan = null; }")
    rows_el.first.click()
    check("history: a plain click goes back to one commit", lambda: expect(page.locator(".crow.sel")).to_have_count(1))
    rows_el.nth(1).click(modifiers=["Shift"])
    page.keyboard.press("Escape")
    check("history: Escape gives up the selection of several", lambda: expect(page.locator(".crow.sel")).to_have_count(1))

    box = page.locator(".histsearch")
    box.fill("italian")
    box.press("Enter")
    check("history: search selects the next match", lambda: expect(page.locator(".crow.sel")).to_contain_text("Add the Italian catalog"))
    box.fill("zzzz-nothing")
    box.press("Enter")
    check("history: typing enables the arrows", lambda: (
        expect(page.get_by_role("button", name="Next match")).to_be_enabled(),
        expect(page.get_by_role("button", name="Previous match")).to_be_enabled(),
    ))
    check("history: search says when nothing matches", lambda: expect(page.locator(".histbar")).to_contain_text("No match"))
    check("history: and the message sits inside the field, whose border turns red", lambda: (
        expect(page.locator(".histbar .search-field.none .search-count")).to_have_text("No match"),
        assert_true(page.locator(".histbar .search-field").evaluate("e => getComputedStyle(e).borderTopColor") != page.locator(".histbar select").first.evaluate("e => getComputedStyle(e).borderTopColor")),
    ))
    page.locator(".histbar .search-clear").click()
    check("history: the clear button empties the field and the red goes away", lambda: (
        expect(box).to_have_value(""),
        expect(page.locator(".histbar .search-field.none")).to_have_count(0),
        expect(page.get_by_role("button", name="Next match")).to_be_disabled(),
    ))
    # Where to search, and a stretch of time.
    page.locator(".histbar select.searchfield").select_option("author")
    check("history: the placeholder follows where it searches", lambda: expect(box).to_have_attribute("placeholder", re.compile("author")))
    box.fill(hist_rows[2]["author"])
    box.press("Enter")
    check("history: search by author sends the field", lambda: (
        _assert_equal(last_call("history_search")["filter"]["field"], "author"),
        expect(page.locator(".crow.sel")).to_have_count(1),
    ))
    dates_btn = page.locator(".histbar").get_by_role("button", name="Dates", exact=True)
    check("history: the date fields are out of the way until the Dates button is pressed", lambda: (
        expect(page.locator(".histbar .daterange")).to_have_count(0),
        expect(dates_btn).to_have_attribute("aria-pressed", "false"),
    ))
    dates_btn.click()
    check("history: the Dates button shows the two fields", lambda: (
        expect(page.locator(".histbar .daterange input")).to_have_count(2),
        expect(dates_btn).to_have_attribute("aria-pressed", "true"),
    ))
    page.locator(".histbar .daterange input").first.fill("2999-01-01")
    box.press("Enter")
    check("history: a date from the far future finds nothing", lambda: (
        expect(page.locator(".histbar")).to_contain_text("No match"),
        assert_true(last_call("history_search")["filter"]["since"] > 32000000000),
    ))
    page.locator(".histbar .daterange input").first.fill("")
    page.locator(".histbar .daterange input").last.fill("2999-12-31")
    dates_btn.click()
    check("history: pressing the button again hides the fields and drops the period", lambda: (
        expect(page.locator(".histbar .daterange")).to_have_count(0),
        expect(dates_btn).to_have_attribute("aria-pressed", "false"),
    ))
    dates_btn.click()
    check("history: the fields come back empty", lambda: expect(page.locator(".histbar .daterange input").last).to_have_value(""))
    dates_btn.click()
    page.locator(".histbar select.searchfield").select_option("content")
    check("history: a search in the content has no dates", lambda: expect(page.locator(".histbar .daterange")).to_have_count(0))
    box.fill("anything")
    box.press("Enter")
    check("history: a search in the content sends its field", lambda: _assert_equal(last_call("history_search")["filter"]["field"], "content"))
    page.locator(".histbar select.searchfield").select_option("any")
    box.fill("")
    box.fill("catalog")
    box.press("Enter")
    box.press("Shift+Enter")
    check("history: Shift+Enter goes to the previous match", lambda: expect(page.locator(".crow.sel")).to_contain_text("catalog", ignore_case=True))

    # A long history: only the rows in view are in the page, and the end is reachable.
    page.evaluate("() => { window.__big = true; }")
    page.locator(".histbar select").first.select_option("current")
    page.wait_for_function("() => document.querySelector('.histbar').textContent.includes('100000') || document.querySelector('.histbar').textContent.includes('100,000')")
    check("history: 100 000 commits draw only the rows in view", lambda: (
        assert_true(page.locator(".crow").count() < 120),
        expect(page.locator(".crow[role=row]").first).to_contain_text("Commit number 0"),
    ))
    page.locator(".crows").focus()
    page.keyboard.press("End")
    page.wait_for_selector(".crow.sel")
    check("history: End reaches the last of 100 000 commits", lambda: (
        expect(page.locator(".crow.sel")).to_contain_text("Commit number 99999"),
        assert_true(page.locator(".crow").count() < 120),
        expect(page.locator(".commitdetail h3")).to_have_text("Commit number 99999"),
    ))
    scrolled = page.evaluate("() => document.querySelector('.crows').scrollTop")
    check("history: the list scrolled a long way", lambda: assert_true(scrolled > 2_000_000))
    page.evaluate("() => { window.__big = false; }")
    page.locator(".histbar select").first.select_option("all")
    page.wait_for_function("(n) => document.querySelectorAll('.crow[role=row]').length === n", arg=len(subjects))
