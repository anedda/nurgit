"""UI test, area `remotes`.

Remotes: fetch, pull, push, passwords, cancelling.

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
    bar, title, item, repo_menu = menubar_of(page)
    # --- M5: remotes, fetch, pull, push, passwords ----------------------------------------------
    page.locator(".viewtabs:not(.dtabs)").get_by_role("tab", name="Changes").click()
    check("toolbar: Fetch, Pull and Push are on when there is a remote", lambda: (
        expect(page.locator(".toolbar .tool", has_text="Fetch")).to_be_enabled(),
        expect(page.locator(".toolbar .tool", has_text="Pull")).to_be_enabled(),
        expect(page.locator(".toolbar .tool", has_text="Push")).to_be_enabled(),
    ))
    page.locator(".toolbar .tool", has_text="Fetch").click()
    page.wait_for_selector(".banner.info")
    check("fetch: asks git for all remotes and says it is done", lambda: (
        _assert_equal(last_call("remote_fetch")["remote"], None),
        expect(page.locator(".banner.info")).to_have_text("Fetched from the remotes."),
    ))
    # The branch follows nothing and the server has one of that name: the pull asks to follow it first.
    page.locator(".toolbar .tool", has_text="Pull").click()
    check("pull: a branch that follows nothing offers to follow the branch of the same name on the server", lambda: (
        expect(page.get_by_role("dialog")).to_contain_text("“main” follows no remote branch"),
        expect(page.locator(".choiceopt b")).to_have_text(["origin/main"]),
        _assert_equal(calls(page, "remote_pull"), 0),
    ))
    page.locator(".choiceopt").first.click()
    page.wait_for_function("() => window.__calls.some(x => x[0] === 'remote_pull')")
    check("pull: it follows it first, and then pulls", lambda: (
        _assert_equal(last_call("branch_set_upstream"), {"repo": fixture["repo"]["root"], "name": "main", "upstream": "origin/main"}),
    ))
    page.locator(".toolbar .tool", has_text="Push").first.click()
    page.wait_for_function("() => window.__calls.some(x => x[0] === 'remote_push')")
    check("pull and push are sent for the open repository, push without force", lambda: (
        _assert_equal(last_call("remote_pull")["repo"], fixture["repo"]["root"]),
        _assert_equal(last_call("remote_pull")["mode"], "fastForwardOnly"),
        _assert_equal(last_call("remote_push")["force"], False),
        _assert_equal(last_call("remote_push")["remote"], None),
    ))

    # The arrow next to Push: the push and the safe force push, from the toolbar.
    arrow = page.locator(".toolbar .tool.splitarrow")
    arrow.click()
    check("toolbar: the arrow next to Push opens a menu with Push, Push to and Force push", lambda: (
        expect(page.locator(".ctxmenu").get_by_role("menuitem")).to_have_text(["Push", "Push to…", "Force push (safe)…"]),
        expect(page.locator(".ctxmenu").get_by_role("menuitem", name="Force push (safe)…")).to_be_enabled(),
    ))
    if args.shots:
        page.screenshot(path=f"{args.shots}/push-menu.png", clip={"x": 0, "y": 66, "width": 700, "height": 170})
    pushes = calls(page, "remote_push")
    page.locator(".ctxmenu").get_by_role("menuitem", name="Push", exact=True).click()
    page.wait_for_function("(n) => window.__calls.filter(x => x[0] === 'remote_push').length === n + 1", arg=pushes)
    check("toolbar: Push of the menu is the normal push, without force", lambda: _assert_equal(last_call("remote_push")["force"], False))
    arrow.click()
    page.locator(".ctxmenu").get_by_role("menuitem", name="Force push (safe)…").click()
    check("toolbar: Force push of the menu asks first and says what can be lost", lambda: (
        expect(page.get_by_role("alertdialog")).to_contain_text("Overwrite"),
        _assert_equal(calls(page, "remote_push"), pushes + 1),
    ))
    page.get_by_role("button", name="Force push").click()
    page.wait_for_function("(n) => window.__calls.filter(x => x[0] === 'remote_push').length === n + 2", arg=pushes)
    check("toolbar: after the answer it is sent with force", lambda: _assert_equal(last_call("remote_push")["force"], True))

    # A slow operation: Cancel shows, the other buttons wait, and cancelling ends it with a message.
    page.evaluate("() => { window.__hold = true; }")
    page.locator(".toolbar .tool", has_text="Fetch").click()
    page.wait_for_selector(".netbusy")
    check("network: while it runs, Cancel is there and Fetch, Pull and Push are off", lambda: (
        expect(page.get_by_role("button", name="Cancel")).to_be_visible(),
        expect(page.locator(".toolbar .tool", has_text="Fetch")).to_be_disabled(),
        expect(page.locator(".toolbar .tool", has_text="Pull")).to_be_disabled(),
        expect(page.locator(".toolbar .tool", has_text="Push")).to_be_disabled(),
        expect(page.locator(".toolbar .tool.splitarrow")).to_be_disabled(),
    ))
    page.get_by_role("button", name="Cancel").click()
    page.wait_for_selector(".banner.error")
    check("network: Cancel stops it, the buttons come back", lambda: (
        _assert_equal(calls(page, "cancel_network"), 1),
        expect(page.locator(".netbusy")).to_have_count(0),
        expect(page.locator(".toolbar .tool", has_text="Fetch")).to_be_enabled(),
    ))
    if args.shots:
        page.locator(".banner.error").screenshot(path=f"{args.shots}/banner-error.png")
    page.locator(".banner.error").get_by_role("button", name="Close").click()
    check("the red bar has a cross too, and it closes the bar", lambda: expect(page.locator(".banner.error")).to_have_count(0))
    page.evaluate("() => { window.__hold = false; }")

    # Git asks for a password.
    page.evaluate("() => window.__emit('askpass-request', { id: 7, prompt: \"Password for 'https://alice@example.invalid': \", secret: true })")
    dialog = page.get_by_role("dialog", name="Git asks")
    check("password: the question of git is shown, and what is typed is hidden", lambda: (
        expect(dialog).to_be_visible(),
        expect(dialog).to_contain_text("Password for 'https://alice@example.invalid':"),
        expect(dialog.locator("input")).to_have_attribute("type", "password"),
        expect(dialog.locator("input")).to_be_focused(),
    ))
    dialog.locator("input").fill("hunter2")
    page.keyboard.press("Enter")
    check("password: Enter sends the answer to the right question", lambda: (
        _assert_equal(last_call("askpass_answer"), {"id": 7, "answer": "hunter2"}),
        expect(page.get_by_role("dialog")).to_have_count(0),
    ))
    page.evaluate("() => window.__emit('askpass-request', { id: 8, prompt: \"Username for 'https://example.invalid': \", secret: false })")
    check("user name: shown as text", lambda: expect(dialog.locator("input")).to_have_attribute("type", "text"))
    # The focus goes to the field in the same step that makes Escape work: wait for it before pressing the key.
    expect(dialog.locator("input")).to_be_focused()
    page.keyboard.press("Escape")
    check("password: Escape cancels the question", lambda: (
        _assert_equal(last_call("askpass_answer"), {"id": 8, "answer": None}),
        expect(page.get_by_role("dialog")).to_have_count(0),
    ))
    page.evaluate("() => window.__emit('askpass-request', { id: 11, prompt: 'Elsewhere: ', secret: false })")
    expect(dialog.locator("input")).to_be_focused()
    page.locator("body").evaluate("() => document.activeElement && document.activeElement.blur()")
    page.keyboard.press("Escape")
    check("password: Escape cancels it even when the focus is not in the dialog", lambda: (
        _assert_equal(last_call("askpass_answer"), {"id": 11, "answer": None}),
        expect(page.get_by_role("dialog")).to_have_count(0),
    ))
    # Two questions in a row come one after the other.
    page.evaluate("() => { window.__emit('askpass-request', { id: 9, prompt: 'First: ', secret: false }); window.__emit('askpass-request', { id: 10, prompt: 'Second: ', secret: false }); }")
    check("password: questions that come together are asked one at a time", lambda: (
        expect(dialog).to_contain_text("First:"),
    ))
    expect(dialog.locator("input")).to_be_focused()
    page.keyboard.type("a")
    page.keyboard.press("Enter")
    check("password: then the next", lambda: expect(dialog).to_contain_text("Second:"))
    page.keyboard.press("Escape")
    check("password: the queue is empty at the end", lambda: expect(page.get_by_role("dialog")).to_have_count(0))

    branches = page.locator(".sbsec", has=page.locator("h3", has_text="Branches"))
    branches.locator("li.cur .sbitem").click(button="right")
    page.locator(".ctxmenu").get_by_role("menuitem", name="Force push (safe)…").click()
    sent = calls(page, "remote_push")
    check("force push: asks and says what can be lost, and nothing is sent yet", lambda: (
        expect(page.get_by_role("alertdialog")).to_contain_text("Overwrite"),
        _assert_equal(calls(page, "remote_push"), sent),
    ))
    page.get_by_role("button", name="Force push").click()
    page.wait_for_function("(n) => window.__calls.filter(x => x[0] === 'remote_push').length === n + 1", arg=sent)
    check("force push: after the answer it is sent with force", lambda: _assert_equal(last_call("remote_push")["force"], True))

    remotes_sec = page.locator(".sbsec", has=page.locator("h3", has_text="Remotes"))
    remotes_sec.get_by_role("button", name="origin/main").click(button="right")
    page.locator(".ctxmenu").get_by_role("menuitem", name="Delete on the server…").click()
    check("remote branch: deleting on the server asks first", lambda: expect(page.get_by_role("alertdialog")).to_contain_text("Other people lose it too"))
    page.get_by_role("button", name="Delete on the server").click()
    page.wait_for_function("() => window.__calls.some(x => x[0] === 'remote_delete_branch')")
    check("remote branch: remote and branch name are split", lambda: (
        _assert_equal(last_call("remote_delete_branch")["remote"], "origin"),
        _assert_equal(last_call("remote_delete_branch")["name"], "main"),
    ))

    tags_sec = page.locator(".sbsec", has=page.locator("h3", has_text="Tags"))
    tags_sec.get_by_role("button", name="v0.1.0").click(button="right")
    check("tag: the menu offers pushing it, and deleting it on the server too", lambda: expect(page.locator(".ctxmenu").get_by_role("menuitem")).to_have_text(["Copy name", "Push to a remote…", "Delete on the server…", "Delete…"]))
    page.locator(".ctxmenu").get_by_role("menuitem", name="Push to a remote…").click()
    check("tag: the remote is asked even when there is only one", lambda: (
        expect(page.get_by_role("dialog")).to_contain_text("Push the tag “v0.1.0” to which remote?"),
        expect(page.locator(".choiceopt b")).to_have_text(["origin"]),
    ))
    page.keyboard.press("Escape")
    check("tag: cancelling sends nothing", lambda: _assert_equal(calls(page, "remote_push_tag"), 0))
    # With two remotes the usual one (origin) comes first, and the one chosen gets the tag.
    page.evaluate("() => { window.__remotes.push({ name: 'backup', url: '/srv/backup.git', pushUrl: null }); }")
    page.keyboard.press("F5")
    tags_sec.get_by_role("button", name="v0.1.0").click(button="right")
    page.locator(".ctxmenu").get_by_role("menuitem", name="Push to a remote…").click()
    check("tag: with several remotes each is a card with its address, the usual one first", lambda: (
        expect(page.locator(".choiceopt b")).to_have_text(["origin", "backup"]),
        expect(page.locator(".choiceopt").nth(1)).to_contain_text("/srv/backup.git"),
    ))
    page.locator(".choiceopt", has=page.locator("b", has_text="backup")).click()
    page.wait_for_function("() => window.__calls.some(x => x[0] === 'remote_push_tag')")
    check("tag: the tag goes to the remote that was chosen, and the bar says so", lambda: (
        _assert_equal(last_call("remote_push_tag"), {"repo": fixture["repo"]["root"], "remote": "backup", "name": "v0.1.0"}),
        expect(page.locator(".banner.info")).to_contain_text("Tag v0.1.0 pushed to backup."),
    ))
    # The upstream of a branch: shown, taken away, and a push that has to ask where to (two remotes).
    branches = page.locator(".sbsec", has=page.locator("h3", has_text="Branches"))
    check("upstream: the sidebar says what a branch follows", lambda: expect(branches.locator("li.cur")).to_have_attribute("title", "main → origin/main"))
    branches.locator("li.cur .sbitem").click(button="right")
    check("upstream: the menu of the branch says what it follows and offers to change or stop it", lambda: (
        expect(page.locator(".ctxmenu").get_by_role("menuitem", name="Follows origin/main")).to_be_disabled(),
        expect(page.locator(".ctxmenu").get_by_role("menuitem", name="Follow a remote branch…")).to_be_enabled(),
        expect(page.locator(".ctxmenu").get_by_role("menuitem", name="Stop following the remote branch")).to_be_enabled(),
    ))
    page.locator(".ctxmenu").get_by_role("menuitem", name="Stop following the remote branch").click()
    page.wait_for_function("() => window.__refs.branches.find((b) => b.current).upstream === null")
    check("upstream: stopping sends no upstream and says so", lambda: (
        _assert_equal(last_call("branch_set_upstream")["upstream"], None),
        expect(page.locator(".banner.info")).to_contain_text("follows no remote branch any more"),
    ))
    pushes = calls(page, "remote_push")
    page.locator(".toolbar .tool", has_text="Push").first.click()
    check("push: a branch that follows nothing, with several remotes, asks where to", lambda: (
        expect(page.get_by_role("dialog")).to_contain_text("To which remote should “main” be pushed?"),
        expect(page.locator(".choiceopt b")).to_have_text(["origin", "backup"]),
        _assert_equal(calls(page, "remote_push"), pushes),
    ))
    page.locator(".choiceopt", has=page.locator("b", has_text="backup")).click()
    page.wait_for_function("(n) => window.__calls.filter(x => x[0] === 'remote_push').length === n + 1", arg=pushes)
    check("push: it goes to the remote that was chosen, without force", lambda: (
        _assert_equal(last_call("remote_push")["remote"], "backup"),
        _assert_equal(last_call("remote_push")["force"], False),
    ))
    branches.locator("li.cur .sbitem").click(button="right")
    page.locator(".ctxmenu").get_by_role("menuitem", name="Follow a remote branch…").click()
    check("upstream: the question lists the remote branches", lambda: (
        expect(page.get_by_role("dialog")).to_contain_text("Which remote branch should “main” follow?"),
        expect(page.locator(".choiceopt b")).to_have_text(["origin/main"]),
    ))
    page.locator(".choiceopt").first.click()
    page.wait_for_function("() => window.__refs.branches.find((b) => b.current).upstream === 'origin/main'")
    check("upstream: the one chosen is sent and said", lambda: (
        _assert_equal(last_call("branch_set_upstream")["upstream"], "origin/main"),
        expect(page.locator(".banner.info")).to_contain_text("now follows origin/main"),
    ))
    page.evaluate("() => { window.__pushFail = Array.from({ length: 80 }, (_, i) => `remote: line ${i}`).join('\\n'); }")
    page.locator(".toolbar .tool", has_text="Push").first.click()
    failed = page.locator(".banner.error")
    check("errors: a long message of git keeps its lines and scrolls in its bar, the page stays in sight", lambda: (
        expect(failed).to_contain_text("remote: line 79"),
        assert_true(failed.bounding_box()["height"] < 200),
        assert_true("\n" in failed.locator(".bannertext").inner_text()),
        expect(page.locator(".commitbox")).to_be_in_viewport(ratio=1),
    ))
    page.evaluate("() => { window.__pushFail = null; }")
    failed.get_by_role("button", name="Close").click()
    # Push to…: any branch, to a remote and a branch that are chosen.
    root = fixture["repo"]["root"]
    push_menu = lambda: (branches.get_by_role("button", name="feature/i18n").click(button="right"), page.locator(".ctxmenu").get_by_role("menuitem", name="Push to…").click())
    dlg = page.get_by_role("dialog", name="Push “feature/i18n” to…")
    follow = dlg.get_by_label("Follow this branch from now on")
    open_folders_of(page)()
    push_menu()
    check("push to: a branch that is not the current one; the same name is proposed, as new, and to be followed", lambda: (
        expect(dlg.get_by_label("Remote", exact=True)).to_have_value("origin"),
        expect(dlg.get_by_label("Branch on the remote", exact=True).locator("option")).to_have_text(["feature/i18n (new)", "main", "Another name…"]),
        expect(follow).to_be_checked(),
    ))
    if args.shots:
        page.screenshot(path=f"{args.shots}/push-to.png")
    dlg.get_by_label("Remote", exact=True).select_option("backup")
    check("push to: the branches are those of the remote", lambda: expect(dlg.get_by_label("Branch on the remote", exact=True).locator("option")).to_have_text(["feature/i18n (new)", "Another name…"]))
    dlg.get_by_label("Branch on the remote", exact=True).select_option(label="Another name…")
    check("push to: another name has to be written", lambda: expect(dlg.get_by_role("button", name="Push")).to_be_disabled())
    dlg.get_by_label("Name of the branch on the remote").fill("team/i18n")
    follow.uncheck()
    dlg.get_by_role("button", name="Push").click()
    check("push to: what was chosen is sent, and where it went is said", lambda: (
        expect(page.locator(".banner.info")).to_contain_text("“feature/i18n” pushed to backup/team/i18n."),
        _assert_equal(last_call("remote_push_to"), {"repo": root, "branch": "feature/i18n", "remote": "backup", "target": "team/i18n", "follow": False}),
    ))
    sent = calls(page, "remote_push_to")
    arrow.click()
    page.locator(".ctxmenu").get_by_role("menuitem", name="Push to…").click()
    mine = page.get_by_role("dialog", name="Push “main” to…")
    check("push to: from the arrow it is the current branch; one that follows a branch does not change it by itself", lambda: expect(mine.get_by_label("Follow this branch from now on")).not_to_be_checked())
    page.keyboard.press("Escape")
    check("push to: Escape sends nothing", lambda: (expect(mine).to_have_count(0), _assert_equal(calls(page, "remote_push_to"), sent)))
    # A branch that follows one with another name: Push says where it goes.
    page.evaluate("() => { window.__pushTarget = 'origin/main'; window.__refs.branches.find((b) => b.current).upstream = 'origin/dev'; }")
    page.keyboard.press("F5")
    check("push: when it does not go to the branch followed, the button says where", lambda: expect(page.locator(".toolbar .tool", has_text="Push").first).to_have_attribute("title", "Push “main” to origin/main (it follows origin/dev: to push there, use “Push to…”)"))
    page.evaluate("() => { window.__pushTarget = null; window.__refs.branches.find((b) => b.current).upstream = 'origin/main'; }")

    page.evaluate("() => { window.__remotes = window.__remotes.filter((r) => r.name !== 'backup'); }")
    page.keyboard.press("F5")

    # A repository with no remote: the group says so and offers to add one; with remotes the group offers nothing.
    check("remotes: with some, no row of help", lambda: expect(page.locator(".sbempty")).to_have_count(0))
    page.evaluate("() => { window.__savedRemotes = window.__refs.remotes; window.__refs.remotes = []; }")
    page.keyboard.press("F5")
    check("remotes: with none, the group says so and offers to add one", lambda: (
        expect(page.locator(".sbempty")).to_contain_text("No remotes"),
        expect(page.locator(".sbempty").get_by_role("button", name="Add remote…")).to_have_text("Add…"),
    ))
    page.evaluate("() => { window.__refs.remotes = window.__savedRemotes; }")
    page.keyboard.press("F5")
    check("remotes: and the row goes away when there are some again", lambda: expect(page.locator(".sbempty")).to_have_count(0))
    repo_menu("Add remote…")
    page.get_by_label("Name (usually origin)").fill("backup")
    page.get_by_label("Address (URL or path)").fill("/srv/backup.git")
    page.get_by_role("button", name="Create").click()
    page.wait_for_function("() => window.__calls.some(x => x[0] === 'remote_add')")
    check("add remote: name and address go to git", lambda: (
        _assert_equal(last_call("remote_add")["name"], "backup"),
        _assert_equal(last_call("remote_add")["url"], "/srv/backup.git"),
    ))
    page.get_by_role("tab", name="History").click()
