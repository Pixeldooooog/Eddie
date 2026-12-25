"""Run against the built local browser fixture with Playwright installed."""
from pathlib import Path
from playwright.sync_api import sync_playwright, expect


def exercise(page):
    page.goto("file://" + str(Path(__file__).resolve().parents[2] / "apps/desktop/dist/layout.html"))
    def focused(region):
        expect(page.locator(f'[data-region="{region}"]:focus-within')).to_have_count(1)
    page.keyboard.press("Meta+1")
    focused("editor")
    page.keyboard.press("F6")
    focused("assistant")
    page.keyboard.press("Meta+j")
    focused("bottom")
    page.keyboard.press("Meta+j")
    focused("assistant")
    page.keyboard.press("Shift+F6")
    focused("editor")
    page.keyboard.press("Meta+b")
    expect(page.locator('[data-region="left"]')).to_be_hidden()
    page.reload()
    expect(page.locator('[data-region="left"]')).to_be_hidden()
    page.set_viewport_size({"width": 680, "height": 510})
    page.keyboard.press("Meta+b")
    focused("left")
    page.keyboard.press("Escape")
    focused("editor")
    expect(page.locator('[data-region="left"]')).to_be_hidden()


if __name__ == "__main__":
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch()
        try:
            exercise(browser.new_page(viewport={"width": 1280, "height": 820}))
        finally:
            browser.close()
