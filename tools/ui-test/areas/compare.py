"""UI test, area `compare`.

The history: lines added and removed in a commit, and two commits compared with each other.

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
    hist_rows = fixture["history"]["all"]["rows"]
    # Lines gained and lost, the title of a diff and the heads of its two columns.
    page.get_by_role("tab", name="History").click()
    page.locator(".crow[role=row]").nth(3).click()
    page.locator(".dtabs").get_by_role("tab", name=re.compile("Changes")).click()
    page.wait_for_selector(".commitdetail .cfiles li")
    check("history: every file has its lines added and removed, and the list has the totals", lambda: (
        expect(page.locator(".commitdetail .cfiles li .fstat").first).to_contain_text("+"),
        expect(page.locator(".commitdetail .nfiles .fstat")).to_have_count(1),
        expect(page.locator(".commitdetail .nfiles")).to_contain_text("changed"),
    ))
    check("history: the title of the diff has the status, the dimmed folders and the name of the file", lambda: (
        expect(page.locator(".commitdetail .difftitle .st")).to_have_count(1),
        expect(page.locator(".commitdetail .difftitle .fpath b")).to_be_visible(),
        expect(page.locator(".commitdetail .difftitle .fstat")).to_have_count(1),
    ))
    check("history: the two columns say which commits they are", lambda: (
        expect(page.locator(".commitdetail .sidehead .side").first).to_contain_text("Before"),
        expect(page.locator(".commitdetail .sidehead .side").nth(1)).to_contain_text(hist_rows[3]["oid"][:7]),
    ))
    page.get_by_role("tab", name="Changes").first.click()

    # Two commits compared with each other (Ctrl+click on a second one).
    page.get_by_role("tab", name="History").click()
    page.wait_for_selector(".crow[role=row]")
    page.locator(".crow[role=row]").nth(2).click()
    check("compare: a hint says how to compare once a commit is selected", lambda: expect(page.locator(".histbar")).to_contain_text("Ctrl+click to compare"))
    page.locator(".crow[role=row]").nth(4).click(modifiers=["Control"])
    a_oid, b_oid = sorted([hist_rows[2]["oid"], hist_rows[4]["oid"]])
    check("compare: Ctrl+click on a second commit compares the two", lambda: (
        _assert_equal(last_call("compare_commits")["a"], hist_rows[2]["oid"]),
        _assert_equal(last_call("compare_commits")["b"], hist_rows[4]["oid"]),
        expect(page.locator(".comparepanel")).to_contain_text(a_oid[:7]),
        expect(page.locator(".comparepanel .cfiles li")).to_have_count(2),
        expect(page.locator(".crow.sel")).to_have_count(2),
        expect(page.locator(".comparepanel .diffbody, .comparepanel .diffrows, .comparepanel .diffpane").first).to_be_visible(),
    ))
    page.locator(".comparepanel .cfiles li").nth(1).locator("button").click()
    page.wait_for_function("() => window.__calls.filter(x => x[0] === 'compare_file_diff').length >= 2")
    check("compare: a file of the list is compared between the two commits", lambda: (
        _assert_equal(last_call("compare_file_diff")["path"], "new.txt"),
        _assert_equal(last_call("compare_file_diff")["from"], a_oid),
        _assert_equal(last_call("compare_file_diff")["to"], b_oid),
    ))
    page.locator(".crow[role=row]").nth(4).click(modifiers=["Control"])
    check("compare: Ctrl+click on the second commit again closes the comparison", lambda: (
        expect(page.locator(".comparepanel")).to_have_count(0),
        expect(page.locator(".crow.sel")).to_have_count(1),
    ))
    page.locator(".crow[role=row]").nth(4).click(modifiers=["Control"])
    page.locator(".crows").press("Escape")
    check("compare: Escape closes it", lambda: expect(page.locator(".comparepanel")).to_have_count(0))
    page.locator(".crow[role=row]").nth(4).click(modifiers=["Control"])
    page.locator(".crow[role=row]").nth(5).click()
    check("compare: a plain click goes back to one commit", lambda: (
        expect(page.locator(".comparepanel")).to_have_count(0),
        expect(page.locator(".crow.sel")).to_have_count(1),
    ))
    page.evaluate("() => { window.__cmpFiles = []; }")
    page.locator(".crow[role=row]").nth(4).click(modifiers=["Control"])
    check("compare: commits with no difference say so", lambda: expect(page.locator(".comparepanel")).to_contain_text("No differences"))
    page.evaluate("() => { window.__cmpFiles = null; }")
    page.locator(".crow[role=row]").nth(1).click()
