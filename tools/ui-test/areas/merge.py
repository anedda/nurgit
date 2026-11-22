"""UI test, area `merge`.

Merge, rebase and conflicts.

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
    open_folders = open_folders_of(page)
    # The calls are counted from here: what other areas asked before does not count.
    pulls_before = calls(page, "remote_pull")
    opens_before = calls(page, "open_path")
    # --- M6: merge, rebase, conflicts -----------------------------------------------------------
    page.locator(".viewtabs:not(.dtabs)").get_by_role("tab", name="Changes").click()
    base_entry = {"origPath": None, "index": None, "worktree": None, "untracked": False, "submodule": False}
    conflict_status = json.loads(json.dumps(fixture["status"]))
    conflict_status["entries"] = [
        {**base_entry, "path": "a.txt", "conflict": "bothModified"},
        {**base_entry, "path": "gone.txt", "conflict": "deletedByThem"},
    ]
    page.evaluate("""(st) => {
      const seg = (kind, o) => ({ kind, ...o });
      window.__status = st;
      window.__op = { kind: 'merge', step: null, total: null };
      window.__conflict = { path: 'a.txt', crlf: false, conflicts: 2, segments: [
        seg('text', { lines: ['one', 'two', 'three', 'four', 'five', 'six', 'seven'] }),
        seg('conflict', { ours: ['title: main'], base: ['title'], theirs: ['title: other'], oursLabel: 'HEAD', theirsLabel: 'other' }),
        seg('text', { lines: ['middle'] }),
        seg('conflict', { ours: ['end: main'], base: null, theirs: ['end: other', 'extra'], oursLabel: 'HEAD', theirsLabel: 'other' }),
      ] };
    }""", conflict_status)
    page.get_by_role("button", name="Refresh").click()
    page.wait_for_selector(".opbar")
    check("operation bar: what is in progress and how many files are in conflict", lambda: (
        expect(page.locator(".opbar")).to_contain_text("Merge in progress"),
        expect(page.locator(".opbar")).to_contain_text("2 files in conflict"),
        expect(page.locator(".opbar").get_by_role("button", name="Continue")).to_be_disabled(),
        expect(page.locator(".opbar").get_by_role("button", name="Skip this commit")).to_have_count(0),
    ))
    check("conflict list: the files in conflict are first, with the U badge", lambda: (
        expect(page.locator(".fgroup").first.locator("li")).to_have_count(2),
        expect(page.locator(".fgroup").first.locator(".st").first).to_have_text("U"),
    ))
    check("conflict pane: two blocks, unchanged lines collapsed, ancestor available", lambda: (
        expect(page.locator(".conflictpane .cblock")).to_have_count(2),
        expect(page.locator(".conflictpane .ctext").first).to_contain_text("7 unchanged lines".replace("7", "3")),
        expect(page.locator(".conflictpane .cblock").first).to_contain_text("Ours: HEAD"),
        expect(page.locator(".conflictpane .cblock").first).to_contain_text("Theirs: other"),
        expect(page.locator(".conflictpane .cbase")).to_have_count(1),
        expect(page.get_by_role("button", name="Resolve and stage")).to_be_disabled(),
    ))
    if args.shots:
        page.screenshot(path=f"{args.shots}/conflict-light.png")
    first_block = page.locator(".conflictpane .cblock").nth(0)
    second_block = page.locator(".conflictpane .cblock").nth(1)
    first_block.get_by_role("radio", name="Use theirs").click()
    check("conflict pane: one block chosen is not enough", lambda: (
        expect(first_block.get_by_role("radio", name="Use theirs")).to_have_attribute("aria-checked", "true"),
        expect(page.get_by_role("button", name="Resolve and stage")).to_be_disabled(),
    ))
    second_block.get_by_role("radio", name="Edit…").click()
    check("conflict pane: editing starts from our lines", lambda: expect(second_block.get_by_role("textbox")).to_have_value("end: main"))
    second_block.get_by_role("textbox").fill("end: merged")
    check("conflict pane: with every block chosen it can be applied", lambda: expect(page.get_by_role("button", name="Resolve and stage")).to_be_enabled())
    page.get_by_role("button", name="Resolve and stage").click()
    page.wait_for_function("() => window.__calls.some(x => x[0] === 'conflict_resolve')")
    check("conflict pane: one choice per block, in order, for the right file", lambda: (
        _assert_equal(last_call("conflict_resolve")["path"], "a.txt"),
        _assert_equal(last_call("conflict_resolve")["choices"], [{"kind": "theirs"}, {"kind": "custom", "text": "end: merged"}]),
    ))
    page.wait_for_selector(".conflictpane .conflictbtns")
    check("deleted on one side: whole-file choices with a plain question", lambda: (
        expect(page.locator(".conflictpane")).to_contain_text("Their side deleted this file"),
        expect(page.locator(".conflictpane .conflictbtns button")).to_have_text(["Use ours", "Delete the file"]),
    ))
    page.get_by_role("button", name="Delete the file").click()
    page.wait_for_function("() => window.__calls.some(x => x[0] === 'conflict_resolve_whole')")
    check("deleted on one side: choosing the deletion sends their side", lambda: (
        _assert_equal(last_call("conflict_resolve_whole")["resolution"], "theirs"),
        _assert_equal(last_call("conflict_resolve_whole")["path"], "gone.txt"),
    ))
    page.wait_for_selector(".opbar:has-text('All conflicts are resolved')")
    check("operation bar: with no conflict left, Continue is on", lambda: expect(page.locator(".opbar").get_by_role("button", name="Continue")).to_be_enabled())
    page.locator(".opbar").get_by_role("button", name="Continue").click()
    check("merge commit: the message git proposed, split into subject and description", lambda: (
        expect(page.get_by_role("dialog", name="Merge commit")).to_be_visible(),
        expect(page.get_by_label("Subject")).to_have_value("Merge branch 'other'"),
        expect(page.get_by_label("Description (optional)")).to_have_value("Extra line"),
    ))
    page.get_by_role("dialog").get_by_role("button", name="Continue").click()
    page.wait_for_function("() => window.__calls.some(x => x[0] === 'operation_continue')")
    check("merge commit: subject and description go together", lambda: (
        _assert_equal(last_call("operation_continue")["message"], "Merge branch 'other'\n\nExtra line"),
        expect(page.locator(".opbar")).to_have_count(0),
    ))

    # A rebase: step counter, skip, abort with a warning.
    page.evaluate("""(st) => { window.__status = st; window.__op = { kind: 'rebase', step: 1, total: 2 }; }""", conflict_status)
    page.get_by_role("button", name="Refresh").click()
    page.wait_for_selector(".opbar")
    check("rebase: shows the step and can skip a commit", lambda: (
        expect(page.locator(".opbar")).to_contain_text("Rebase in progress (1/2)"),
        expect(page.locator(".opbar").get_by_role("button", name="Skip this commit")).to_be_visible(),
        expect(page.locator(".conflictpane")).to_contain_text("During a rebase"),
    ))
    page.locator(".opbar").get_by_role("button", name="Abort").click()
    check("abort: asks first and says what is lost", lambda: expect(page.get_by_role("alertdialog")).to_contain_text("What you resolved so far is lost"))
    page.get_by_role("button", name="Abort and go back").click()
    page.wait_for_function("() => window.__calls.some(x => x[0] === 'operation_abort')")
    check("abort: the bar goes away", lambda: expect(page.locator(".opbar")).to_have_count(0))
    page.evaluate("() => { window.__status = null; }")
    page.get_by_role("button", name="Refresh").click()

    # Starting a merge, a rebase and a pull that diverged.
    branches = page.locator(".sbsec", has=page.locator("h3", has_text="Branches"))
    open_folders()
    branches.get_by_role("button", name="feature/i18n").click(button="right")
    page.locator(".ctxmenu").get_by_role("menuitem", name="Merge into the current branch…").click()
    check("merge: asks how, with the branch name", lambda: expect(page.get_by_role("dialog")).to_contain_text("Merge “feature/i18n” into the current branch"))

    def buttons_inside_the_panel():
        panel = page.locator(".modal").bounding_box()
        for b in page.get_by_role("dialog").get_by_role("button").all():
            box = b.bounding_box()
            assert box["x"] >= panel["x"] - 0.5 and box["x"] + box["width"] <= panel["x"] + panel["width"] + 0.5, f"{b.inner_text()!r} is out of the panel"
            assert box["y"] >= panel["y"] - 0.5 and box["y"] + box["height"] <= panel["y"] + panel["height"] + 0.5, f"{b.inner_text()!r} is out of the panel"
    if args.shots:
        page.locator(".modal").screenshot(path=f"{args.shots}/merge-choice.png")
    check("merge: three answers, each with its name and what it does, the usual one first; Cancel last, all inside the panel", lambda: (
        buttons_inside_the_panel(),
        expect(page.locator(".choiceopt b")).to_have_text(["Merge", "Always a merge commit", "Stage the changes (squash)"]),
        expect(page.locator(".choiceopt .muted")).to_have_count(3),
        expect(page.locator(".choiceopt .choiceicon svg")).to_have_count(3),
        expect(page.locator(".choiceopt").first).to_have_class(re.compile("usual")),
        expect(page.locator(".choiceopt.usual")).to_have_count(1),
        expect(page.get_by_role("dialog").get_by_role("button").last).to_have_text("Cancel"),
    ))
    page.evaluate("() => { window.__outcome = 'conflicts'; }")
    page.locator(".choiceopt", has=page.locator("b", has_text=re.compile(r"^Merge$"))).click()
    page.wait_for_function("() => window.__calls.some(x => x[0] === 'merge_branch')")
    check("merge: the branch and the mode are sent; stopping on conflicts is said clearly", lambda: (
        _assert_equal(last_call("merge_branch")["target"], "feature/i18n"),
        _assert_equal(last_call("merge_branch")["mode"], "auto"),
        expect(page.locator(".banner.info")).to_contain_text("It stopped on conflicts"),
    ))
    page.evaluate("() => { window.__outcome = 'done'; }")
    branches.get_by_role("button", name="feature/i18n").click(button="right")
    page.locator(".ctxmenu").get_by_role("menuitem", name="Rebase the current branch onto this…").click()
    check("rebase: asks first and warns about rewriting commits", lambda: expect(page.get_by_role("alertdialog")).to_contain_text("are rewritten"))
    page.get_by_role("alertdialog").get_by_role("button", name="Rebase").click()
    page.wait_for_function("() => window.__calls.some(x => x[0] === 'rebase_onto')")
    check("rebase: sent with the branch to rebase onto", lambda: _assert_equal(last_call("rebase_onto")["onto"], "feature/i18n"))

    # Interactive rebase: the plan is arranged in a dialog and sent as steps.
    branches.get_by_role("button", name="feature/i18n").click(button="right")
    page.locator(".ctxmenu").get_by_role("menuitem", name="Rebase interactively onto this…").click()
    rb = page.get_by_role("dialog", name="Interactive rebase")
    check("interactive rebase: the plan lists the commits, oldest first, asked for the branch", lambda: (
        _assert_equal(last_call("rebase_plan")["onto"], "feature/i18n"),
        expect(rb.locator(".rebaserow")).to_have_count(3),
        expect(rb.locator(".rebaserow").first).to_contain_text("first"),
        expect(rb.get_by_role("button", name="Start rebase")).to_be_enabled(),
    ))
    rb.get_by_role("combobox", name="Action for first").select_option("squash")
    check("interactive rebase: squashing the first commit is refused with the reason", lambda: (
        expect(rb.get_by_role("alert")).to_contain_text("cannot be squashed"),
        expect(rb.get_by_role("button", name="Start rebase")).to_be_disabled(),
    ))
    rb.get_by_role("combobox", name="Action for first").select_option("pick")
    rb.get_by_role("button", name="Move first later").click()
    rb.get_by_role("combobox", name="Action for third").select_option("drop")
    rb.get_by_role("combobox", name="Action for second").select_option("reword")
    rb.get_by_role("textbox", name="New message for second").fill("second, rewritten")
    rb.get_by_role("combobox", name="Action for first").select_option("fixup")
    rb.get_by_role("button", name="Start rebase").click()
    page.wait_for_function("() => window.__calls.some(x => x[0] === 'rebase_interactive')")
    check("interactive rebase: the new order, the actions and the new message are sent", lambda: (
        _assert_equal(last_call("rebase_interactive")["onto"], "feature/i18n"),
        _assert_equal(last_call("rebase_interactive")["steps"], [
            {"action": "reword", "oid": "b" * 40, "message": "second, rewritten"},
            {"action": "fixup", "oid": "a" * 40, "message": None},
            {"action": "drop", "oid": "c" * 40, "message": None},
        ]),
        expect(rb).to_have_count(0),
    ))
    page.evaluate("() => { window.__plan = []; }")
    branches.get_by_role("button", name="feature/i18n").click(button="right")
    page.locator(".ctxmenu").get_by_role("menuitem", name="Rebase interactively onto this…").click()
    check("interactive rebase: with no commits to replay it says so and opens nothing", lambda: (
        expect(page.locator(".banner.info")).to_contain_text("no commits after"),
        expect(page.get_by_role("dialog", name="Interactive rebase")).to_have_count(0),
    ))
    page.evaluate("() => { window.__plan = null; }")

    # The branch follows `origin/main`: the pull goes straight to git (one that follows nothing is asked first).
    refreshed = calls(page, "refs_list")
    page.evaluate("() => { window.__refs.branches.forEach((b) => { if (b.current) b.upstream = 'origin/main'; }); }")
    page.keyboard.press("F5")
    page.wait_for_function("(n) => window.__calls.filter(x => x[0] === 'refs_list').length > n", arg=refreshed)
    page.evaluate("() => { window.__diverged = true; }")
    page.locator(".toolbar .tool", has_text="Pull").click()
    page.wait_for_selector("[role=dialog]")
    check("pull: when the history diverged the user chooses merge or rebase", lambda: (
        expect(page.get_by_role("dialog")).to_contain_text("both have new commits"),
        expect(page.locator(".choiceopt b")).to_have_text(["Merge", "Rebase", "Stage the changes (squash)"]),
        expect(page.locator(".choiceopt .muted")).to_have_count(3),
        _assert_equal(last_call("remote_pull")["mode"], "fastForwardOnly"),
    ))
    page.locator(".choiceopt", has=page.locator("b", has_text="Rebase")).click()
    page.wait_for_function("() => window.__calls.filter(x => x[0] === 'remote_pull').length === %d" % (pulls_before + 2))
    check("pull: the chosen way is sent", lambda: _assert_equal(last_call("remote_pull")["mode"], "rebase"))
    page.evaluate("() => { window.__diverged = false; }")
    page.get_by_role("tab", name="History").click()

    page.locator(".viewtabs:not(.dtabs)").get_by_role("tab", name="Changes").click()

    first_file = page.locator(".fgroup li").first
    first_path = first_file.get_attribute("title")
    first_file.click(button="right")
    check("changes: the context menu of a file offers to show it in the file manager", lambda: (
        expect(page.locator(".ctxmenu button")).to_have_text(["Open in diff tool", "File history…", "Open", "Open terminal here", "Copy path", "Show in file manager"]),
    ))
    page.locator(".ctxmenu button", has_text="Copy path").click()
    check("changes: Copy path puts the path of the file on the clipboard", lambda: _assert_equal(clipboard_of(page), first_path))
    first_file.click(button="right")
    page.locator(".ctxmenu button", has_text="Open in diff tool").click()
    check("changes: Open in diff tool asks for that file and its area", lambda: (
        _assert_equal(last_call("open_difftool")["path"], first_path),
        _assert_equal(last_call("open_difftool")["area"], "staged"),
        _assert_equal(last_call("open_difftool")["oid"], None),
    ))
    page.locator('.fgroup[data-group="untracked"] li').first.click(button="right")
    check("changes: a new file has no diff to open in a tool", lambda: expect(page.locator(".ctxmenu button")).to_have_text(["File history…", "Open", "Open terminal here", "Add to .gitignore…", "Copy path", "Show in file manager"]))
    page.locator(".ctxmenu button", has_text="Add to .gitignore").click()
    check("ignore: the question offers the file, its extension and its folder, each with the pattern it will write", lambda: (
        expect(page.locator(".choiceopt b").first).to_have_text("Only this file"),
        expect(page.locator(".choiceopt b", has_text="All the files with this extension")).to_be_visible(),
        expect(page.locator(".choiceopt .mono").first).to_have_text(re.compile(r"^/.+")),
        expect(page.locator(".choiceopt .mono").nth(1)).to_have_text(re.compile(r"^\*\.")),
    ))
    page.locator(".choiceopt", has=page.locator("b", has_text="All the files with this extension")).click()
    check("ignore: the choice goes to .gitignore and the result is told", lambda: (
        _assert_equal(last_call("ignore_add")["scope"], "extension"),
        expect(page.get_by_text("Added to .gitignore: *.")).to_be_visible(),
    ))
    terminals = calls(page, "open_terminal")
    page.locator('.fgroup[data-group="untracked"] li').first.click(button="right")
    page.locator(".ctxmenu button", has_text="Open terminal here").click()
    check("open: a terminal is asked for the folder of the file", lambda: assert_true(calls(page, "open_terminal") == terminals + 1))
    page.locator('.fgroup[data-group="untracked"] li').first.click(button="right")
    page.locator(".ctxmenu button", has_text="Open", has_not_text="terminal").first.click()
    check("open: Open asks the system to open the file", lambda: assert_true(calls(page, "open_path") == opens_before + 1))
    check("open: an ordinary file is sent without the permission for programs", lambda: _assert_equal(last_call("open_path")["allowProgram"], False))
    # A file that the system would run: it is not opened until the user says yes.
    program = last_call("open_path")["path"]
    page.evaluate("(p) => { window.__programFiles = [p]; }", program)
    page.locator('.fgroup[data-group="untracked"] li').first.click(button="right")
    page.locator(".ctxmenu button", has_text="Open", has_not_text="terminal").first.click()
    check("open: a program asks first, and says it will be run", lambda: (
        expect(page.get_by_role("alertdialog")).to_contain_text("is a program"),
        expect(page.get_by_role("alertdialog").get_by_role("button", name="Open anyway")).to_be_visible(),
    ))
    page.get_by_role("alertdialog").get_by_role("button", name="Cancel").click()
    check("open: cancelling opens nothing", lambda: (
        expect(page.get_by_role("alertdialog")).to_have_count(0),
        _assert_equal(last_call("open_path")["allowProgram"], False),
    ))
    page.locator('.fgroup[data-group="untracked"] li').first.click(button="right")
    page.locator(".ctxmenu button", has_text="Open", has_not_text="terminal").first.click()
    page.get_by_role("alertdialog").get_by_role("button", name="Open anyway").click()
    page.wait_for_function("() => window.__calls.filter(x => x[0] === 'open_path').pop()[1].allowProgram === true")
    check("open: after the yes the file is opened, with the permission", lambda: (
        _assert_equal(last_call("open_path")["path"], program),
        expect(page.get_by_role("alertdialog")).to_have_count(0),
    ))
    page.evaluate("() => { window.__programFiles = []; }")
    page.keyboard.press("Escape")
    first_file.click(button="right")
    page.locator(".ctxmenu button", has_text="Show in file manager").click()
    check("changes: and Show in file manager asks for that file", lambda: (
        _assert_equal(last_call("show_in_file_manager")["path"], first_path),
        expect(page.locator(".ctxmenu")).to_have_count(0),
    ))
