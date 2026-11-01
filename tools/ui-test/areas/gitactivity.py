"""UI test, area `gitactivity`.

The git command that is running, in a small panel under the toolbar: it comes for a slow command and for a failure, not for
a quick one or one that only reads; the list of the last commands; Copy and Cancel.

Every area has a page of its own: `run(env)` takes what it needs from `env`."""
import json  # noqa: F401
import re  # noqa: F401

from playwright.sync_api import expect  # noqa: F401

from support import _assert_equal, assert_true, calls, check, clipboard_of, last_call_of, menubar_of, open_folders_of  # noqa: F401


def run(env):
    args = env.args  # noqa: F841
    fixture = env.fixture
    page = env.page
    last_call = last_call_of(page)  # noqa: F841
    root = fixture["repo"]["root"]
    panel = page.locator(".gitact")

    def emit(event):
        page.evaluate("(e) => window.__emit('git-command', e)", event)

    def started(id, command, read_only=False, repo=None):
        emit({"kind": "started", "id": id, "repo": repo or root, "command": command, "readOnly": read_only})

    def finished(id, ok=True, millis=2000, error=None, cancelled=False):
        emit({"kind": "finished", "id": id, "ok": ok, "cancelled": cancelled, "code": 0 if ok else 128, "millis": millis, "error": error})

    page.locator(".viewtabs:not(.dtabs)").get_by_role("tab", name="Changes").click()
    check("git activity: nothing is shown while no command runs", lambda: expect(panel).to_have_count(0))

    # A quick command comes and goes without a flash.
    started(1, "git commit -m 'a message'")
    finished(1, millis=80)
    page.wait_for_timeout(800)
    check("git activity: a quick command does not open the panel", lambda: expect(panel).to_have_count(0))

    # One that only reads is never shown by itself, however long it takes.
    started(2, "git log -n 5", read_only=True)
    page.wait_for_timeout(800)
    finished(2, millis=800)
    check("git activity: a command that only reads is not shown", lambda: expect(panel).to_have_count(0))

    # A slow one: the panel opens by itself, with the command, the time and what git says.
    started(3, "git fetch --progress --prune --all")
    emit({"kind": "progress", "id": 3, "line": "Receiving objects:  40% (4/10)"})
    check("git activity: a slow command opens the panel with the command and its progress", lambda: (
        expect(panel).to_be_visible(),
        expect(panel.locator(".actrow code")).to_have_text("git fetch --progress --prune --all"),
        expect(panel.locator(".progress")).to_have_text("Receiving objects: 40% (4/10)"),
        expect(panel.locator(".actrow .time")).to_have_text(re.compile(r"^\d+ s$")),
    ))
    if args.shots:
        page.screenshot(path=f"{args.shots}/git-activity-running.png", clip={"x": 560, "y": 90, "width": 720, "height": 200})
    check("git activity: a command that talks to a server has Cancel", lambda: expect(panel.get_by_role("button", name="Cancel")).to_be_visible())
    cancels = calls(page, "cancel_network")
    panel.get_by_role("button", name="Cancel").click()
    check("git activity: Cancel stops the operation of the repository", lambda: _assert_equal(calls(page, "cancel_network"), cancels + 1))
    panel.get_by_role("button", name="Copy command").click()
    check("git activity: Copy puts the command on the clipboard", lambda: _assert_equal(clipboard_of(page), "git fetch --progress --prune --all"))
    finished(3, millis=2500)
    check("git activity: the end shows the tick, and a moment later the panel goes away", lambda: expect(panel.locator(".actrow.ok .mark")).to_have_text("✓"))
    page.wait_for_timeout(2300)
    check("git activity: it went away by itself", lambda: expect(panel).to_have_count(0))

    # A failure stays, with what went wrong, until it is closed.
    started(4, "git push --progress -- origin main")
    page.wait_for_timeout(700)
    finished(4, ok=False, millis=900, error="fatal: unable to access 'https://ada:***@host/r.git/'")
    page.wait_for_timeout(2000)
    check("git activity: a failure stays with the end of the error, hidden secrets included", lambda: (
        expect(panel.locator(".actrow.failed")).to_have_count(1),
        expect(panel.locator(".acterr")).to_contain_text("fatal: unable to access"),
        expect(panel.locator(".acterr")).not_to_contain_text("s3cret"),
    ))
    panel.get_by_role("button", name="Close").first.click()
    check("git activity: the cross closes it, and it does not come back", lambda: expect(panel).to_have_count(0))

    # The commands of another repository are not for this tab.
    started(5, "git fetch --all", repo="/somewhere/else")
    page.wait_for_timeout(800)
    check("git activity: the commands of another repository are ignored", lambda: expect(panel).to_have_count(0))

    # The list of the last commands: from the toolbar, without the reads until they are asked for.
    page.locator(".toolbar").get_by_role("button", name="Git log").click()
    check("git activity: the toolbar opens the list of the last commands, the slow ones first, no reads", lambda: (
        expect(panel).to_be_visible(),
        expect(panel.locator(".acthist li code")).to_have_text([
            "git push --progress -- origin main",
            "git fetch --progress --prune --all",
            "git commit -m 'a message'",
        ]),
        expect(panel.locator(".acthist li").first.locator(".mark")).to_have_text("✕"),
    ))
    # A read-only command is only kept once the list shows them.
    panel.get_by_label("Show the commands that only read").check()
    started(6, "git status --porcelain=v2", read_only=True)
    finished(6, millis=10)
    check("git activity: with the reads on, the ones that come after are listed", lambda: expect(panel.locator(".acthist li code").first).to_have_text("git status --porcelain=v2"))
    panel.get_by_label("Show the commands that only read").uncheck()
    check("git activity: and they go away from the list when it is off", lambda: expect(panel.locator(".acthist li code").first).to_have_text("git push --progress -- origin main"))
    panel.focus()
    panel.get_by_role("button", name="Last commands").focus()
    page.keyboard.press("Escape")
    check("git activity: Escape closes the panel", lambda: expect(panel).to_have_count(0))
