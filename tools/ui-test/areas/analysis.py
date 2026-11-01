"""UI test, area `analysis`.

The analysis of the repository: its pages and filters.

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
    # The branch the pages ask for is the one of the references of the bridge (the one checked out).
    head = page.evaluate("() => (window.__refs && window.__refs.head) || null") or fixture["refs"]["head"]
    # The analysis: the second icon of the column at the left.
    refresh = page.locator(".toolbar").get_by_role("button", name="Refresh")
    bg_rest = refresh.evaluate("e => getComputedStyle(e).backgroundColor")
    refresh.hover()
    check("toolbar: Refresh answers the pointer with another background and border", lambda: (
        assert_true(refresh.evaluate("e => getComputedStyle(e).backgroundColor") != bg_rest),
    ))
    page.mouse.move(600, 400)
    rail_before = page.locator(".sb-strip").bounding_box()
    check("toolbar: the repository has it, with the icons of the column beside it", lambda: (
        expect(page.locator(".toolbar")).to_have_count(1),
        expect(page.locator(".toolbar").get_by_role("button", name="Fetch")).to_be_visible(),
        expect(page.locator(".analysisbar")).to_have_count(0),
    ))
    page.get_by_role("tab", name="Analysis of the repository").click()
    rail_after = page.locator(".sb-strip").bounding_box()
    check("analysis: the toolbar is gone and the column of icons stays where it was, the whole height", lambda: (
        expect(page.locator(".toolbar:not(.analysisbar)")).to_have_count(0),
        _assert_equal([round(rail_before[k]) for k in ("x", "y", "width")], [round(rail_after[k]) for k in ("x", "y", "width")]),
        assert_true(rail_after["height"] >= rail_before["height"]),
    ))
    check("analysis: a bar like the toolbar has the pages Overview, Size and Process, the first one chosen", lambda: (
        expect(page.locator(".analysisbar .toolgroup .tool")).to_have_text(["Overview", "Code health", "Size", "Process", "Hygiene"]),
        expect(page.locator(".analysisbar .tool.on")).to_have_text("Overview"),
    ))
    check("analysis: the icon shows the page, with the cards of the overview", lambda: (
        expect(page.locator(".analysis")).to_be_visible(),
        expect(page.locator(".acard").nth(0)).to_contain_text("120"),
        expect(page.locator(".acard").nth(0)).to_contain_text("+20%"),
        expect(page.locator(".acard").nth(1)).to_contain_text("3"),
        expect(page.locator(".acard").nth(2)).to_contain_text("1.50 MB"),
        expect(page.locator(".acard").nth(3)).to_contain_text("1 stale"),
        expect(page.locator(".sb-panel")).to_have_count(0),
        expect(page.locator(".viewtabs:not(.dtabs)")).to_be_hidden(),
    ))
    check("analysis: it asks for the current branch and the last 24 months, leaving out generated files", lambda: (
        _assert_equal(last_call("analysis_overview")["query"]["months"], 24),
        _assert_equal(last_call("analysis_overview")["query"]["excludeGenerated"], True),
        _assert_equal(last_call("analysis_overview")["query"]["branch"], head),
        _assert_equal(last_call("analysis_overview")["fresh"], False),
    ))
    check("analysis: the charts, the table and the languages are drawn", lambda: (
        expect(page.locator(".bars .barcol")).to_have_count(3),
        expect(page.locator(".bars .bar.peak")).to_have_count(1),
        expect(page.locator(".heat i[data-level='4']")).to_have_count(1),
        expect(page.locator(".atable tbody tr")).to_have_count(3),
        expect(page.locator(".atable tbody tr").first).to_contain_text("Ada"),
        expect(page.locator(".atable tbody tr").first).to_contain_text("75%"),
        expect(page.locator(".langlist li")).to_have_count(3),
        expect(page.locator(".langlist li").nth(2)).to_contain_text("Other"),
        expect(page.locator(".analysis")).to_contain_text("Bus factor: 1 person wrote 75%"),
        expect(page.locator(".analysis")).to_contain_text("Thursday 9–12"),
    ))
    if args.shots:
        page.screenshot(path=f"{args.shots}/analysis-light.png")
        page.evaluate("() => document.documentElement.setAttribute('data-theme', 'dark')")
        page.screenshot(path=f"{args.shots}/analysis-dark.png")
        page.evaluate("() => document.documentElement.removeAttribute('data-theme')")
    page.locator(".afilters select").nth(2).select_option("Grace")
    check("analysis: choosing a person asks again with that person", lambda: (
        page.wait_for_function("() => window.__calls.filter(x => x[0] === 'analysis_overview').pop()[1].query.author === 'Grace'"),
    ))
    page.locator(".afilters select").nth(2).select_option("")
    page.locator(".afilters select").nth(1).select_option("0")
    check("analysis: the whole history is period 0", lambda: page.wait_for_function("() => window.__calls.filter(x => x[0] === 'analysis_overview').pop()[1].query.months === 0"))
    page.locator(".afilters select").nth(1).select_option("24")
    page.get_by_role("button", name="Recompute").click()
    check("analysis: Recompute asks to read everything again", lambda: page.wait_for_function("() => window.__calls.filter(x => x[0] === 'analysis_overview').pop()[1].fresh === true"))
    page.locator(".bars .barcol").nth(1).click()
    check("analysis: a month of the chart opens the history with its dates", lambda: (
        expect(page.locator(".analysis")).to_have_count(0),
        expect(page.locator(".histbar input[type=date]").first).to_have_value("2026-09-01"),
        expect(page.locator(".histbar input[type=date]").nth(1)).to_have_value("2026-09-30"),
    ))
    page.get_by_role("tab", name="Analysis of the repository").click()
    page.get_by_role("tab", name="Size", exact=True).click()
    check("size: the page asks for every branch and 10 MB, without the reflog", lambda: (
        expect(page.locator(".analysisbar .tool.on")).to_have_text("Size"),
        _assert_equal(last_call("analysis_size")["query"], {"scope": "all", "minBytes": 10 * 1048576, "includeReflog": False}),
        _assert_equal(last_call("analysis_size")["fresh"], False),
    ))
    check("size: the cards, the map and the growth", lambda: (
        expect(page.locator(".acard").nth(0)).to_contain_text("1.77 GB"),
        expect(page.locator(".acard").nth(0)).to_contain_text("214380 objects"),
        expect(page.locator(".acard").nth(1)).to_contain_text("126 MB"),
        expect(page.locator(".acard").nth(2)).to_contain_text("37"),
        expect(page.locator(".acard").nth(2)).to_contain_text("9 over 50 MB"),
        expect(page.locator(".acard").nth(3)).to_contain_text("114 MB"),
        expect(page.locator(".treemap .tmbox")).to_have_count(4),
        expect(page.locator(".treemap .tmbox").last).to_have_attribute("title", "other · 3 MB"),
        expect(page.locator(".treemap .tmbox").first).to_contain_text("assets/"),
        expect(page.locator(".treemap .tmbox").first).to_contain_text(".mp4"),
        expect(page.locator(".bars .barcol")).to_have_count(3),
        expect(page.locator(".bars .bar.peak")).to_have_count(1),
        expect(page.locator(".analysis")).to_contain_text("+469 MB in Q1 24"),
    ))
    check("size: the files, the first one chosen with its detail and a command to move it to LFS", lambda: (
        expect(page.locator(".atable.files tbody tr")).to_have_count(2),
        expect(page.locator(".atable.files tbody tr.sel")).to_have_count(1),
        expect(page.locator(".detail .dpath")).to_have_text("assets/video/promo intro.mp4"),
        expect(page.locator(".detail")).to_contain_text("Still in HEAD"),
        expect(page.locator(".detail .suggest pre")).to_have_text("git lfs migrate import --include='assets/video/promo intro.mp4' --everything"),
        expect(page.locator(".detail")).to_contain_text("rewrites the history"),
        expect(page.locator(".detail")).to_contain_text("no command is run"),
    ))
    page.locator(".analysis").evaluate("e => { e.scrollTop = 300; }")
    check("size: the filters stay at the top when the page scrolls, and the map is not taller than 440 px", lambda: (
        assert_true(page.locator(".analysis").evaluate("e => e.scrollTop") > 50, "scrolled"),
        assert_true(abs(page.locator(".afilters").bounding_box()["y"] - page.locator(".analysis").bounding_box()["y"]) < 3, "sticky"),
        assert_true(page.locator(".treemap").bounding_box()["height"] <= 441, "map height"),
        assert_true(page.locator(".treemap .tmbox").last.bounding_box()["x"] + page.locator(".treemap .tmbox").last.bounding_box()["width"] <= page.locator(".treemap").bounding_box()["x"] + page.locator(".treemap").bounding_box()["width"] + 1, "no box outside the map"),
    ))
    page.locator(".analysis").evaluate("e => { e.scrollTop = 0; }")
    page.locator(".atable.files tbody tr").nth(1).click()
    check("size: another file shows the command to remove it, with its path quoted", lambda: (
        expect(page.locator(".detail")).to_contain_text("Only in the history"),
        expect(page.locator(".detail .suggest pre")).to_have_text("git filter-repo --invert-paths --path 'data/dumps/it'\\''s.sql'"),
        expect(page.locator(".detail")).to_contain_text("−114 MB"),
    ))
    page.get_by_label("Only files no longer in HEAD").check()
    check("size: only the files that are gone", lambda: expect(page.locator(".atable.files tbody tr")).to_have_count(1))
    page.get_by_label("Only files no longer in HEAD").uncheck()
    page.get_by_role("button", name="Logical size").click()
    check("size: the map can weigh the logical size", lambda: expect(page.get_by_role("button", name="Logical size")).to_have_attribute("aria-pressed", "true"))
    page.locator(".afilters select").nth(1).select_option("50")
    check("size: a new minimum asks again", lambda: page.wait_for_function("() => window.__calls.filter(x => x[0] === 'analysis_size').pop()[1].query.minBytes === 52428800"))
    page.get_by_label("Include the reflog").check()
    check("size: the reflog is asked for", lambda: page.wait_for_function("() => window.__calls.filter(x => x[0] === 'analysis_size').pop()[1].query.includeReflog === true"))
    if args.shots:
        page.screenshot(path=f"{args.shots}/analysis-size-light.png")
        page.evaluate("() => document.documentElement.setAttribute('data-theme', 'dark')")
        page.screenshot(path=f"{args.shots}/analysis-size-dark.png")
        page.evaluate("() => document.documentElement.removeAttribute('data-theme')")
    page.get_by_role("tab", name="Analysis of the repository").click()
    page.get_by_role("tab", name="Process", exact=True).click()
    check("process: the bar has three pages and the cards say how the work is done", lambda: (
        expect(page.locator(".analysisbar .toolgroup .tool")).to_have_text(["Overview", "Code health", "Size", "Process", "Hygiene"]),
        expect(page.locator(".acard").nth(0)).to_contain_text("83%"),
        expect(page.locator(".acard").nth(0)).to_contain_text("17% to fix (17 commits)"),
        expect(page.locator(".acard").nth(1)).to_contain_text("38 lines"),
        expect(page.locator(".acard").nth(1)).to_contain_text("90th percentile: 192"),
        expect(page.locator(".acard").nth(2)).to_contain_text("3 h 20 min"),
        expect(page.locator(".acard").nth(3)).to_contain_text("3"),
    ))
    check("process: it asks for the branch of the references and 24 months", lambda: (
        _assert_equal(last_call("analysis_process")["query"], {"branch": head, "months": 24, "excludeGenerated": True}),
    ))
    check("process: the types, the messages that are not conventional and the quick corrections", lambda: (
        expect(page.locator(".langlist.types li")).to_have_count(6),
        expect(page.locator(".langlist.types li").first).to_contain_text("feat"),
        expect(page.locator(".langlist.types li").first).to_contain_text("31%"),
        expect(page.locator(".langlist.types li").last).to_contain_text("not conventional"),
        expect(page.locator(".analysis")).to_contain_text("«update» ×5"),
        expect(page.locator(".bars.withline .barcol")).to_have_count(3),
        expect(page.locator(".bars.withline .bar.alert")).to_have_count(1),
        expect(page.locator(".analysis")).to_contain_text("worst month is"),
    ))
    check("process: the size of the commits, the tags and the branches", lambda: (
        expect(page.locator(".sizelist li")).to_have_count(5),
        expect(page.locator(".sizelist li").nth(1)).to_contain_text("11–50 lines"),
        expect(page.locator(".sizelist li").nth(1)).to_contain_text("40"),
        expect(page.locator(".analysis")).to_contain_text("Median interval: 42 days"),
        expect(page.locator(".panel, .apanel").filter(has_text="Tags and releases").locator("tbody tr")).to_have_count(3),
        expect(page.locator(".apanel").filter(has_text="Branches").last.locator("tbody tr")).to_have_count(4),
        expect(page.locator(".apanel").filter(has_text="need a look").locator("tbody tr").first).to_contain_text("Stale"),
        expect(page.locator(".apanel").filter(has_text="need a look").locator("tbody tr").nth(1)).to_contain_text("Merged · delete it"),
        expect(page.locator(".apanel").filter(has_text="need a look").locator("tbody tr").nth(2)).to_contain_text("31 commits behind"),
    ))
    if args.shots:
        page.screenshot(path=f"{args.shots}/analysis-process-light.png")
        page.evaluate("() => document.documentElement.setAttribute('data-theme', 'dark')")
        page.screenshot(path=f"{args.shots}/analysis-process-dark.png")
        page.evaluate("() => document.documentElement.removeAttribute('data-theme')")
    page.get_by_role("tab", name="Code health", exact=True).click()
    check("health: the bar has five pages", lambda: expect(page.locator(".analysisbar .toolgroup .tool")).to_have_text(["Overview", "Code health", "Size", "Process", "Hygiene"]))
    check("health: it asks for the branch, 24 months and a folder if one is typed", lambda: (
        _assert_equal(last_call("analysis_health")["query"], {"branch": head, "months": 24, "path": None, "excludeGenerated": True}),
    ))
    check("health: the hotspots with their level", lambda: (
        expect(page.locator(".apanel").filter(has_text="Hotspots").locator(".rowlist li")).to_have_count(3),
        expect(page.locator(".apanel").filter(has_text="Hotspots").locator(".rowlist li").first).to_contain_text("OrderService.ts"),
        expect(page.locator(".apanel").filter(has_text="Hotspots").locator(".rowlist li").first).to_contain_text("312"),
        expect(page.locator(".apanel").filter(has_text="Hotspots").locator(".rowlist li").first.locator(".chip")).to_have_text("High"),
        expect(page.locator(".apanel").filter(has_text="Hotspots").locator(".rowlist li").last.locator(".chip")).to_have_text("Low"),
    ))
    check("health: the pairs that change together, with their kind", lambda: (
        expect(page.locator(".couplelist li")).to_have_count(3),
        expect(page.locator(".couplelist li").first).to_contain_text("92%"),
        expect(page.locator(".couplelist li").first).to_contain_text("Different folders"),
        expect(page.locator(".couplelist li").nth(1)).to_contain_text("File and its test"),
        expect(page.locator(".couplelist li").nth(2)).to_contain_text("Same folder"),
    ))
    check("health: who writes the folders, and that it is counted in commits", lambda: (
        expect(page.locator(".rowlist.owners li")).to_have_count(3),
        expect(page.locator(".rowlist.owners li").first).to_contain_text("Marco"),
        expect(page.locator(".rowlist.owners li").first).to_contain_text("91%"),
        expect(page.locator(".analysis")).to_contain_text("need git blame"),
    ))
    check("health: the commits to look at, with the reason", lambda: (
        expect(page.locator(".apanel").filter(has_text="Commits to look at").locator("tbody tr")).to_have_count(3),
        expect(page.locator(".apanel").filter(has_text="Commits to look at").locator("tbody tr").first).to_contain_text("Generic message"),
        expect(page.locator(".apanel").filter(has_text="Commits to look at").locator("tbody tr").nth(1)).to_contain_text("(no message)"),
        expect(page.locator(".apanel").filter(has_text="Commits to look at").locator("tbody tr").nth(2)).to_contain_text("3418 files touched"),
    ))
    page.locator(".pathlink").first.click()
    check("health: a path opens the history of the file", lambda: expect(page.get_by_role("dialog")).to_be_visible())
    page.keyboard.press("Escape")
    if args.shots:
        page.screenshot(path=f"{args.shots}/analysis-health-light.png")
        page.evaluate("() => document.documentElement.setAttribute('data-theme', 'dark')")
        page.screenshot(path=f"{args.shots}/analysis-health-dark.png")
        page.evaluate("() => document.documentElement.removeAttribute('data-theme')")
    page.get_by_role("tab", name="Hygiene", exact=True).click()
    check("hygiene: the cards", lambda: (
        expect(page.locator(".acard").nth(0)).to_contain_text("1,200"),
        expect(page.locator(".acard").nth(0)).to_contain_text("90 with Windows line endings"),
        expect(page.locator(".acard").nth(1)).to_contain_text("2"),
        expect(page.locator(".acard").nth(2)).to_contain_text("3"),
        expect(page.locator(".acard").nth(3)).to_contain_text("2 on the server · 2 here"),
    ))
    check("hygiene: remote branches to clean up with a command to delete them on the server", lambda: (
        expect(page.locator(".atable.remotes tbody tr")).to_have_count(3),
        expect(page.locator(".atable.remotes tbody tr").first).to_contain_text("origin/feature/dark-mode"),
        expect(page.locator(".atable.remotes tbody tr").first).to_contain_text("Stale"),
        expect(page.locator(".atable.remotes tbody tr").first.get_by_role("button", name="Copy command")).to_have_attribute("title", "git push 'origin' --delete 'feature/dark-mode'"),
        expect(page.locator(".atable.remotes tbody tr").nth(2).get_by_role("button", name="Copy command")).to_have_count(0),
    ))
    check("hygiene: local branches whose server branch is gone; only a merged one has a command", lambda: (
        expect(page.locator(".rowlist.gone li")).to_have_count(2),
        expect(page.locator(".rowlist.gone li").first).to_contain_text("Merged · can go"),
        expect(page.locator(".rowlist.gone li").first.get_by_role("button", name="Copy command")).to_have_attribute("title", "git branch -d 'fix/done'"),
        expect(page.locator(".rowlist.gone li").nth(1)).to_contain_text("4 commits only here"),
        expect(page.locator(".rowlist.gone li").nth(1).get_by_role("button", name="Copy command")).to_have_count(0),
    ))
    check("hygiene: files tracked though ignored, names, line endings and executable bits", lambda: (
        expect(page.locator(".apanel").filter(has_text="Tracked files that .gitignore ignores").locator("li")).to_have_count(2),
        expect(page.locator(".apanel").filter(has_text="Tracked files that .gitignore ignores").get_by_role("button", name="Copy command").first).to_have_attribute("title", "git rm --cached -- 'logs/debug.log'"),
        expect(page.locator(".apanel").filter(has_text="Same name, different case")).to_contain_text("Readme.txt  ≠  readme.txt"),
        expect(page.locator(".apanel").filter(has_text="Same name, different case")).to_contain_text("Reserved name"),
        expect(page.locator(".apanel").filter(has_text="Same name, different case")).to_contain_text("Ends with a dot or space"),
        expect(page.locator(".apanel").filter(has_text="Line endings in a mess")).to_contain_text("src/legacy.txt"),
        expect(page.locator(".apanel").filter(has_text="Executable bit on documents").get_by_role("button", name="Copy command")).to_have_attribute("title", "git update-index --chmod=-x -- 'notes.md'"),
        expect(page.locator(".analysis")).to_contain_text("no command is run"),
    ))
    if args.shots:
        page.screenshot(path=f"{args.shots}/analysis-hygiene-light.png")
        page.evaluate("() => document.documentElement.setAttribute('data-theme', 'dark')")
        page.screenshot(path=f"{args.shots}/analysis-hygiene-dark.png")
        page.evaluate("() => document.documentElement.removeAttribute('data-theme')")
    page.get_by_role("tab", name="Size", exact=True).click()
    page.locator(".detail .plink").click()
    check("size: the commit that brought a file in opens the history", lambda: (
        expect(page.locator(".analysis")).to_have_count(0),
        expect(page.locator(".history")).to_be_visible(),
    ))
    page.get_by_role("tab", name="Analysis of the repository").click()
    page.get_by_role("tab", name="Branches, remotes, tags and stashes").click()
    check("analysis: the first icon gives the sidebar and the toolbar back", lambda: (
        expect(page.locator(".analysis")).to_have_count(0),
        expect(page.locator(".toolbar:not(.analysisbar)")).to_have_count(1),
        expect(page.locator(".analysisbar")).to_have_count(0),
        expect(page.locator(".sb-panel")).to_be_visible(),
    ))
