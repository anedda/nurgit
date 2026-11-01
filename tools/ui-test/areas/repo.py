"""UI test, area `repo`.

The repository: the name and email, tags and stashes.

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
    # What this area needs from the start (the same as the others have).
    bar, title, item, repo_menu = menubar_of(page)
    repo_menu("Name and email for this repository…")
    idlg = page.get_by_role("dialog", name=re.compile("Who commits"))
    check("repo identity: the dialog opens with empty fields and the global values in grey", lambda: (
        expect(idlg.get_by_label("Your name")).to_have_value(""),
        expect(idlg.get_by_label("Your name")).to_have_attribute("placeholder", "Ada"),
        expect(idlg.get_by_label("Your email")).to_have_attribute("placeholder", "ada@example.com"),
    ))
    idlg.get_by_label("Your email").fill("nope")
    idlg.get_by_role("button", name="Save").click()
    check("repo identity: a wrong email is refused in the dialog", lambda: expect(idlg.get_by_role("alert")).to_contain_text("@"))
    idlg.get_by_label("Your name").fill("Work Person")
    idlg.get_by_label("Your email").fill("work@example.com")
    idlg.get_by_role("button", name="Save").click()
    check("repo identity: saving sends it for the repository, not the global one", lambda: (
        expect(page.get_by_role("dialog")).to_have_count(0),
        _assert_equal(last_call("set_repo_identity")["identity"], {"name": "Work Person", "email": "work@example.com"}),
        _assert_equal(last_call("set_repo_identity")["repo"], fixture["repo"]["root"]),
    ))
    repo_menu("Name and email for this repository…")
    check("repo identity: it opens again with what was saved", lambda: expect(page.get_by_role("dialog", name=re.compile("Who commits")).get_by_label("Your name")).to_have_value("Work Person"))
    page.keyboard.press("Escape")
    repo_menu("New tag…")
    page.get_by_role("dialog").get_by_label("Name", exact=True).fill("v0.2.0")
    page.get_by_label("Message (makes it an annotated tag)").fill("Second release")
    page.get_by_role("button", name="Create").click()
    tags_sec = page.locator(".sbsec", has=page.locator("h3", has_text="Tags"))
    page.wait_for_selector(".sbsec .sbitem:has-text('v0.2.0')")
    check("new tag: annotated when it has a message, on HEAD", lambda: (
        _assert_equal(last_call("tag_create")["message"], "Second release"),
        _assert_equal(last_call("tag_create")["target"], None),
        expect(tags_sec.get_by_role("button", name="v0.2.0")).to_have_count(1),
    ))
    tags_sec.get_by_role("button", name="v0.2.0").click(button="right")
    page.locator(".ctxmenu").get_by_role("menuitem", name="Copy name").click()
    check("tag: Copy name puts the name of the tag on the clipboard", lambda: _assert_equal(clipboard_of(page), "v0.2.0"))
    tags_sec.get_by_role("button", name="v0.2.0").click(button="right")
    page.locator(".ctxmenu").get_by_role("menuitem", name="Delete…").click()
    page.get_by_role("button", name="Delete tag").click()
    page.wait_for_function("() => window.__calls.filter(x => x[0] === 'tag_delete').length === 1")
    check("delete tag: asks, then deletes", lambda: expect(tags_sec.get_by_role("button", name="v0.2.0")).to_have_count(0))

    repo_menu("Stash changes…")
    page.get_by_label("Message (optional)").fill("half done")
    page.get_by_label("Include new (untracked) files").check()
    page.get_by_role("dialog").get_by_role("button", name="Stash", exact=True).click()
    stash_sec = page.locator(".sbsec", has=page.locator("h3", has_text="Stashes"))
    page.wait_for_selector(".sbsec .sbitem:has-text('half done')")
    check("stash: message and untracked flag go to git, the stash is listed", lambda: (
        _assert_equal(last_call("stash_push")["message"], "half done"),
        _assert_equal(last_call("stash_push")["untracked"], True),
        expect(stash_sec.locator(".sbitem")).to_have_count(1),
        expect(stash_sec.locator(".sbitem svg")).to_have_count(1),
    ))
    stash_sec.get_by_role("button", name="half done").click(button="right")
    check("stash: the menu has apply, pop and delete", lambda: (
        expect(page.locator(".ctxmenu").get_by_role("menuitem")).to_have_text(["Apply", "Apply and remove (pop)", "Copy name", "Delete…"]),
    ))
    page.locator(".ctxmenu").get_by_role("menuitem", name="Copy name").click()
    check("stash: Copy name gives the reference of the stash", lambda: _assert_equal(clipboard_of(page), "stash@{0}"))
    stash_sec.get_by_role("button", name="half done").click(button="right")
    page.locator(".ctxmenu").get_by_role("menuitem", name="Delete…").click()
    check("stash: delete asks first", lambda: expect(page.get_by_role("alertdialog")).to_contain_text("cannot be recovered"))
    page.get_by_role("button", name="Delete stash").click()
    page.wait_for_function("() => window.__calls.filter(x => x[0] === 'stash_drop').length === 1")
