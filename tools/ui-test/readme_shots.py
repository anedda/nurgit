"""Screenshots for the README: the home with some recent repositories, the history with the detail of a commit, and the
overview of the analysis, in the light and the dark theme. They use the simulated bridge and the fixture of the UI test.

Usage: python3 tools/ui-test/readme_shots.py --fixture fixture.json --url http://localhost:4173/ --out DIR"""
import argparse
import json
import re

from playwright.sync_api import expect, sync_playwright

from bridge import BRIDGE

ROOT = "/home/dev/projects"
RECENT = [("nurgit", "today"), ("nurdiff", "hours"), ("website", "days"), ("dotfiles", "weeks")]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--fixture", required=True)
    ap.add_argument("--url", default="http://localhost:4173/")
    ap.add_argument("--out", required=True)
    args = ap.parse_args()
    text = open(args.fixture).read()
    fixture = json.loads(text)
    # The repository of the fixture is shown under a plain name and path, not the temporary ones it was made in.
    text = text.replace(fixture["repo"]["root"], f"{ROOT}/nurgit")
    fixture = json.loads(text)
    fixture["repo"]["name"] = "nurgit"
    text = json.dumps(fixture)
    bridge = BRIDGE % text
    ago = {"today": 20 * 60, "hours": 5 * 3600, "days": 3 * 86400, "weeks": 12 * 86400}
    with sync_playwright() as p:
        browser = p.chromium.launch()
        for theme in ("light", "dark"):
            ctx = browser.new_context(viewport={"width": 1280, "height": 760}, locale="en-US", color_scheme=theme, timezone_id="Europe/Rome")
            page = ctx.new_page()
            page.add_init_script(bridge)
            recent = [f"{ROOT}/{name}" for name, _ in RECENT]
            at = {f"{ROOT}/{name}": f"@NOW@-{ago[when] * 1000}" for name, when in RECENT}
            settings = {"theme": theme, "language": "en", "recent": recent, "recentAt": "@AT@"}
            page.add_init_script(
                "const now = Date.now(); const at = %s; for (const k in at) at[k] = now - Number(at[k].split('-')[1]);"
                "window.localStorage.setItem('nurgit.settings', JSON.stringify(%s));" % (json.dumps(at), json.dumps(settings).replace('"@AT@"', "at"))
            )
            page.goto(args.url)
            expect(page.locator(".recent li")).to_have_count(len(RECENT))
            page.mouse.move(5, 400)
            page.screenshot(path=f"{args.out}/home-{theme}.png")
            page.get_by_role("button", name="Open repository…").click()
            page.wait_for_selector(".tabpane:not([hidden]) .workspace")
            page.wait_for_selector(".crow[role=row]")
            page.locator(".crow[role=row]").nth(1).click()
            page.locator(".dtabs").get_by_role("tab", name=re.compile("Changes")).click()
            page.wait_for_selector(".commitdetail .diffpane")
            page.mouse.move(5, 400)
            page.screenshot(path=f"{args.out}/history-{theme}.png")
            page.locator("button[aria-label*='nalysis'], [role=tab][aria-label*='nalysis']").first.click()
            page.wait_for_selector(".analysis")
            page.wait_for_timeout(600)
            page.screenshot(path=f"{args.out}/analysis-{theme}.png")
            ctx.close()
        browser.close()


if __name__ == "__main__":
    main()
