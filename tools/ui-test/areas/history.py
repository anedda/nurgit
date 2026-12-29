"""UI test, area `history`.

The history: the list with the graph, search, selection, comparison, the detail of a commit.

Every area runs after the previous ones, on the same page: `run(env)` takes what it needs from `env`."""
import json  # noqa: F401
import re  # noqa: F401

from playwright.sync_api import expect  # noqa: F401

from support import _assert_equal, assert_true, calls, check, clipboard_of, last_call_of, menubar_of, open_folders_of  # noqa: F401


def run(env):
    args = env.args
    fixture = env.fixture
    page = env.page
    last_call = last_call_of(page)
    # --- M3: history ---------------------------------------------------------------------------
    page.get_by_role("tab", name="History").click()
    page.wait_for_selector(".crow[role=row]")
    rows_el = page.locator(".crow[role=row]")
    subjects = [r["subject"] for r in fixture["history"]["all"]["rows"]]
    check("history: every commit is a row, newest first, with the count", lambda: (
        expect(rows_el).to_have_count(len(subjects)),
        expect(rows_el.first).to_contain_text(subjects[0]),
        expect(page.locator(".histbar")).to_contain_text(f"{len(subjects)} commits"),
    ))
    check("history: with nothing selected the panel says what to do, with the keys", lambda: (
        expect(page.locator(".emptystate")).to_contain_text("Select a commit to see what it changed"),
        expect(page.locator(".emptystate kbd")).to_have_text(["↑", "↓"]),
        expect(page.locator(".emptystate svg")).to_have_count(1),
    ))
    if args.shots:
        page.screenshot(path=f"{args.shots}/history-empty-light.png")
        page.evaluate("() => document.documentElement.setAttribute('data-theme', 'dark')")
        page.screenshot(path=f"{args.shots}/history-empty-dark.png")
        page.evaluate("() => document.documentElement.removeAttribute('data-theme')")
    check("history: the tabs have an icon and the search field a magnifier", lambda: (
        expect(page.locator(".viewtabs:not(.dtabs) button svg")).to_have_count(3),
        expect(page.locator(".histbar .search-field > svg")).to_have_count(1),
    ))
    # The controls of the browser take the accent of the app (check boxes, the focus ring of a menu), not the blue of the system.
    resolve = lambda css: page.evaluate("(c) => { const p = document.createElement('i'); p.style.color = c; document.body.appendChild(p); const v = getComputedStyle(p).color; p.remove(); return v; }", css)
    check("controls: the native ones use the accent colour of the app", lambda: _assert_equal(
        page.evaluate("() => getComputedStyle(document.documentElement).accentColor"), resolve("var(--accent)")))
    page.locator(".histsearch").focus()
    page.keyboard.press("Shift+Tab")
    check("controls: a menu focused with the keyboard has a ring in the accent colour", lambda: (
        expect(page.locator(".histbar select").first).to_be_focused(),
        _assert_equal(page.locator(".histbar select").first.evaluate("e => getComputedStyle(e).outlineColor"), resolve("var(--accent)")),
    ))
    page.locator(".histbar select").first.blur()
    check("history: no visible title over the graph; the other columns keep theirs", lambda: (
        expect(page.locator(".chead")).to_have_text("GraphMessageAuthorDateHash"),
        assert_true(page.locator(".chead .vh").evaluate("e => e.getBoundingClientRect().width") <= 1),
        expect(page.locator(".chead > span").nth(1)).to_be_visible(),
        expect(page.locator(".chead > span").nth(1)).to_have_text("Message"),
    ))
    check("history: the number of commits stands out", lambda: (
        expect(page.locator(".histcount b")).to_have_text(str(len(subjects))),
        expect(page.locator(".histcount")).to_have_text(f"{len(subjects)} commits"),
    ))
    check("history: the search arrows wait for something to search", lambda: (
        expect(page.get_by_role("button", name="Next match")).to_be_disabled(),
        expect(page.get_by_role("button", name="Previous match")).to_be_disabled(),
    ))
    check("history: the commit HEAD is on has a node with a halo, the others do not", lambda: (
        expect(rows_el.filter(has_text="Rename the changelog").locator(".headnode")).to_have_count(1),
        expect(rows_el.filter(has_text="Rename the changelog").locator(".headhalo")).to_have_count(1),
        expect(page.locator(".crow .headnode")).to_have_count(1),
    ))
    check("history: branches, remote and tags are shown as labels", lambda: (
        expect(rows_el.filter(has_text="Rename the changelog").locator(".ref-head")).to_have_text("main"),
        expect(rows_el.filter(has_text="Rename the changelog").locator(".ref-remote")).to_have_text("origin/main"),
        expect(rows_el.first.locator(".ref-branch")).to_have_text("experiment"),
        expect(rows_el.last.locator(".ref-tag")).to_have_text("v0.1.0"),
        expect(page.locator(".crow", has_text="Document how to add a language").locator(".ref-branch")).to_have_text("feature/i18n"),
    ))
    color = lambda loc: loc.evaluate("e => getComputedStyle(e).backgroundColor")
    check("history: only the current branch has a colour; the others are neutral, with an icon for remote and tag", lambda: (
        assert_true(color(rows_el.filter(has_text="Rename the changelog").locator(".ref-head")) != color(rows_el.first.locator(".ref-branch"))),
        expect(rows_el.filter(has_text="Rename the changelog").locator(".ref-head svg")).to_have_count(1),
        expect(rows_el.filter(has_text="Rename the changelog").locator(".ref-remote svg")).to_have_count(1),
        expect(rows_el.last.locator(".ref-tag svg")).to_have_count(1),
        expect(rows_el.first.locator(".ref-branch svg")).to_have_count(0),
        expect(rows_el.last.locator(".ref-tag")).to_have_attribute("title", "v0.1.0"),
    ))
    remote = rows_el.filter(has_text="Rename the changelog").locator(".ref-remote")
    check("history: a remote branch is easy to see: a dashed line, the full text colour, a filled chip", lambda: (
        _assert_equal(remote.evaluate("e => getComputedStyle(e).borderTopStyle"), "dashed"),
        _assert_equal(rows_el.last.locator(".ref-tag").evaluate("e => getComputedStyle(e).borderTopStyle"), "solid"),
        _assert_equal(remote.evaluate("e => getComputedStyle(e).color"), page.evaluate("() => getComputedStyle(document.body).color")),
        assert_true(color(remote) != "rgba(0, 0, 0, 0)"),
    ))
    check("history: each row draws its part of the graph", lambda: (
        expect(rows_el.first.locator("svg path")).not_to_have_count(0),
        expect(rows_el.first.locator("svg circle")).to_have_count(1),
    ))
    check("history: date, author and short id", lambda: (
        expect(rows_el.first).to_contain_text("2026"),
        expect(rows_el.first).to_contain_text("Test Author"),
        expect(rows_el.first.locator("code")).to_have_text(fixture["history"]["all"]["rows"][0]["oid"][:7]),
    ))
    hashes = [r["oid"] for r in fixture["history"]["all"]["rows"]]
    clip = lambda: page.evaluate("() => navigator.clipboard.readText()")
    check("history: one author, no circles with initials; the digits of the date line up", lambda: (
        expect(page.locator(".avatar")).to_have_count(0),
        assert_true("tabular-nums" in rows_el.first.locator(".cdate").evaluate("e => getComputedStyle(e).fontVariantNumeric")),
    ))
    rows_el.first.hover()
    rows_el.first.locator(".copybtn").click()
    check("history: the copy button next to the hash copies the full hash and says so", lambda: (
        _assert_equal(clip(), hashes[0]),
        expect(rows_el.first.locator(".copybtn")).to_have_text("✓"),
        expect(rows_el.first.locator(".copybtn")).to_have_attribute("title", "Hash copied"),
    ))
    rows_el.nth(1).click()
    page.keyboard.press("Control+c")
    check("history: Ctrl+C copies the hash of the selected commit", lambda: _assert_equal(clip(), hashes[1]))
    page.locator(".histbar select").first.select_option("current")
    check("history: scope current branch shows fewer commits", lambda: (
        expect(page.locator(".histbar")).to_contain_text(f'{fixture["history"]["current"]["total"]} commits'),
        expect(rows_el).to_have_count(fixture["history"]["current"]["total"]),
    ))
    page.locator(".histbar select").first.select_option("all")
    page.wait_for_function("(n) => document.querySelectorAll('.crow[role=row]').length === n", arg=len(subjects))

    diffs_before = calls(page, "commit_file_diff")
    rows_el.filter(has_text="Merge branch").click()
    page.wait_for_selector(".commitdetail h3")
    check("history: a commit opens on the Commit tab, and the diff of its first file is not asked for yet", lambda: (
        expect(page.locator(".dtabs button.active")).to_contain_text("Commit"),
        expect(page.locator(".dcommit")).to_have_count(1),
        _assert_equal(calls(page, "commit_file_diff"), diffs_before),
    ))
    # Where the commit is contained: the branches (the checked out one marked), the remote ones and the tags, all of them.
    check("history: the Commit tab says in which branches and tags the commit is contained", lambda: (
        expect(page.locator(".dcommit dt", has_text="Contained in")).to_have_count(1),
        expect(page.locator(".dcommit .containers .ref .rname")).to_have_text(["feature/i18n", "main", "origin/main", "v0.1.0"]),
        expect(page.locator(".dcommit .containers .ref-head")).to_have_text("main"),
        expect(page.locator(".dcommit .containers .ref-remote")).to_have_count(1),
        expect(page.locator(".dcommit .containers .ref-tag")).to_have_count(1),
    ))
    if args.shots:
        page.locator(".dcommit").screenshot(path=f"{args.shots}/commit-containing.png")
    merge_oid = page.evaluate("() => (window.__calls.filter(x => x[0] === 'commit_detail').pop() || [0, {}])[1].oid")
    check("history: it is asked for the commit that is shown", lambda: _assert_equal(last_call("commit_containing")["oid"], merge_oid))
    page.evaluate("([oid]) => { window.__containing = { [oid]: { branches: [], current: null, remotes: [], tags: [], more: 0 } }; }", [merge_oid])
    page.get_by_role("tab", name="History", exact=True).click()
    rows_el.filter(has_text="Document how to add a language").click()
    rows_el.filter(has_text="Merge branch").click()
    check("history: a commit that no branch or tag has says so", lambda: expect(page.locator(".dcommit .containers")).to_have_text("No branch or tag has this commit"))
    page.evaluate("([oid]) => { window.__containing = { [oid]: { branches: ['a', 'b'], current: null, remotes: [], tags: [], more: 7 } }; }", [merge_oid])
    rows_el.filter(has_text="Document how to add a language").click()
    rows_el.filter(has_text="Merge branch").click()
    check("history: when the list was cut, the rest is counted", lambda: expect(page.locator(".dcommit .containers")).to_contain_text("and 7 more"))
    page.evaluate("() => { window.__containing = {}; }")
    page.locator(".dtabs").get_by_role("tab", name=re.compile("Changes")).click()
    check("history: a merge commit shows its parents in the header, its files and a note", lambda: (
        expect(page.locator(".commitdetail h3")).to_have_text("Merge branch 'feature/i18n'"),
        expect(page.locator(".dsub")).to_contain_text("parents"),
        expect(page.locator(".dsub .plink")).to_have_count(2),
        expect(page.locator(".commitdetail .dleft")).to_contain_text("first parent"),
        expect(page.locator(".cfiles li")).to_have_count(1),
    ))
    check("history: the header copies with a labelled button and shows the hash in a box", lambda: (
        expect(page.locator(".dhead .copyhash")).to_have_text(["Copy message", re.compile(r"Copy hash|Hash copied")]),
        expect(page.locator(".dsub code.hashchip")).to_have_count(1),
    ))
    rows_el.filter(has_text="Document how to add a language").click()
    check("history: the diff of a commit is in the Changes tab, which is the one shown", lambda: (
        expect(page.locator(".commitdetail h3")).to_have_text("Document how to add a language"),
        expect(page.locator(".dtabs button.active")).to_contain_text("Changes"),
        expect(page.locator(".dtabs .count")).to_have_text("1"),
        expect(page.locator(".commitdetail .diffpane .sl.rightOnly")).to_have_count(1),
        expect(page.locator(".dcommit")).to_have_count(0),
    ))
    page.get_by_role("tab", name="Changes", exact=False).last.click()
    page.locator(".commitdetail").get_by_role("button", name="Unified").click()
    check("history: the diff of a commit can be seen in one column too", lambda: (
        expect(page.locator(".commitdetail .diffpane .ul.add")).to_have_count(1),
        expect(page.locator(".commitdetail .diffpane .ul.del")).to_have_count(0),
        expect(page.locator(".commitdetail .diffpane .sl")).to_have_count(0),
    ))
    page.locator(".commitdetail").get_by_role("button", name="Side by side").click()
    page.get_by_role("tab", name="Commit", exact=True).click()
    check("history: the Commit tab has the message apart, the people, the full hash and the parents", lambda: (
        expect(page.locator(".dcommit .body")).to_have_text("A new catalog is a copy of en.json."),
        expect(page.locator(".dcommit dt")).to_have_text(["Message", "Author", "Committer", "Hash", "Parents", "Contained in"]),
        expect(page.locator(".dcommit code")).to_have_text(fixture["history"]["all"]["rows"][3]["oid"]),
        expect(page.locator(".dcommit .plink")).to_have_count(1),
        expect(page.locator(".commitdetail .diffpane")).to_have_count(0),
    ))
    if args.shots:
        page.screenshot(path=f"{args.shots}/history-commit-tab-light.png")
    rows_el.filter(has_text="Add the Italian catalog").click()
    check("history: the tab stays when another commit is chosen", lambda: (
        expect(page.locator(".commitdetail h3")).to_have_text("Add the Italian catalog"),
        expect(page.locator(".dcommit")).to_have_count(1),
    ))
    page.locator(".crows").focus()
    page.keyboard.press("Control+2")
    check("history: Ctrl+2 goes back to the Changes tab and Ctrl+1 to the Commit tab", lambda: (
        expect(page.locator(".dcommit")).to_have_count(0),
        expect(page.locator(".commitdetail .diffpane")).to_have_count(1),
    ))
    page.keyboard.press("Control+1")
    check("history: Ctrl+1", lambda: expect(page.locator(".dcommit")).to_have_count(1))
    page.keyboard.press("Control+2")
    cfile = page.locator(".cfiles li").first
    cfile.click(button="right")
    check("history: the context menu of a file of a commit offers the diff tool and the file manager", lambda: (
        expect(page.locator(".ctxmenu button")).to_have_text(["Open in diff tool", "File history…", "Restore this version…", "Copy path", "Show in file manager"]),
    ))
    page.locator(".ctxmenu button", has_text="Open in diff tool").click()
    check("history: the diff tool is asked for the file at that commit", lambda: (
        _assert_equal(last_call("open_difftool")["path"], cfile.get_attribute("title")),
        expect(page.locator(".crow.sel")).to_have_count(1),
        _assert_equal(len(last_call("open_difftool")["oid"]) >= 40, True),
        _assert_equal(last_call("open_difftool")["tool"], None),
    ))
    rows_el.filter(has_text="Merge branch").click()
    page.locator(".dsub .plink").first.click()
    first_parent = fixture["history"]["all"]["rows"][3]["oid"]
    check("history: a parent in the header goes to that commit", lambda: (
        expect(page.locator(".crow.sel")).to_have_count(1),
        expect(page.locator(".commitdetail .dsub code")).not_to_have_text("Merge"),
        expect(page.locator(".commitdetail h3")).not_to_have_text("Merge branch 'feature/i18n'"),
    ))
    page.get_by_role("button", name="Copy hash").click()
    check("history: the copy button of the header copies the full hash", lambda: _assert_equal(page.evaluate("() => navigator.clipboard.readText()"), [r for r in fixture["history"]["all"]["rows"] if r["subject"] == page.locator(".commitdetail h3").inner_text()][0]["oid"]))
    shown = [r["oid"] for r in fixture["history"]["all"]["rows"] if r["subject"] == page.locator(".commitdetail h3").inner_text()][0]
    page.locator(".dhead").get_by_role("button", name="Copy message").click()
    check("history: the header copies the whole message, and says so", lambda: (
        expect(page.locator(".dhead .copymessage")).to_have_text(re.compile("Message copied")),
        _assert_equal(clipboard_of(page), fixture["details"][shown]["message"]),
    ))
    rows_el.filter(has_text="Document how to add a language").click()
    rows_el.filter(has_text="Rename the changelog").click()
    page.wait_for_timeout(300)
    if args.shots:
        page.screenshot(path=f"{args.shots}/history-light.png")
    check("history: a rename shows the old name, and the diff of the file", lambda: (
        expect(page.locator(".cfiles li", has_text="history.txt")).to_have_attribute("title", "docs/changelog.txt → docs/history.txt"),
        expect(page.locator(".commitdetail .diffpane .difftitle .fpath")).to_have_text("docs/history.txt"),
        expect(page.locator(".commitdetail .diffpane .sl.changed")).to_have_count(1),
    ))
    page.locator(".cfiles li", has_text="i18n.md").get_by_role("button").click()
    check("history: choosing another file of the commit shows its diff", lambda: (
        expect(page.locator(".commitdetail .diffpane .difftitle .fpath")).to_have_text("docs/i18n.md"),
    ))
    cur = lambda: page.locator(".cfiles li.sel .fname").inner_text()
    before = cur()
    page.keyboard.press("ArrowUp")
    check("history: the up arrow in the files of a commit moves to the file above, with the focus", lambda: (
        assert_true(cur() != before),
        assert_true(page.evaluate("() => document.activeElement.closest('li').classList.contains('sel')")),
        expect(page.locator(".commitdetail .diffpane .difftitle .fpath")).not_to_have_text("docs/i18n.md"),
    ))
    page.keyboard.press("ArrowDown")
    check("history: and the down arrow goes back", lambda: _assert_equal(cur(), before))
    check("history: the diff of a commit has no row controls", lambda: expect(page.locator(".commitdetail .hunkbar")).to_have_count(0))
