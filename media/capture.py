"""Capture the browser demo for the documentary and smoke-test its main paths."""
import json
import os
from pathlib import Path

from playwright.sync_api import expect, sync_playwright

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "media" / "output" / "frames"
OUT.mkdir(parents=True, exist_ok=True)
URL = os.environ.get("JOIN_MARGIN_URL", "http://127.0.0.1:8765/")


def spin_radius(page, value):
    page.locator("#radius").evaluate("(e,v) => { e.value=v; e.dispatchEvent(new Event('input')); }", value)


with sync_playwright() as pw:
    browser = pw.chromium.launch(channel="chrome")
    page = browser.new_page(viewport={"width": 1360, "height": 900}, device_scale_factor=1)
    errors = []
    page.on("pageerror", lambda error: errors.append(str(error)))
    page.goto(URL)
    expect(page.locator("#metric")).to_have_text("6 / 10")
    expect(page.locator("#margin")).to_have_text("2.94 m")
    expect(page.locator("#rows")).to_contain_text("East sector")
    page.get_by_role("button", name="Zoom to witness").click()
    expect(page.locator("#zoom")).to_have_attribute("aria-pressed", "true")
    page.locator(".lab-body").screenshot(path=OUT / "fiber-zoom.png")
    page.get_by_role("button", name="Zoom to witness").click()
    page.locator(".lab-body").screenshot(path=OUT / "fiber.png")

    spin_radius(page, 0)
    expect(page.locator("#metric")).to_have_text("0 / 10")
    page.locator(".lab-body").screenshot(path=OUT / "fiber-zero.png")
    spin_radius(page, 12)
    expect(page.locator("#metric")).to_have_text("6 / 10")
    with page.expect_download() as downloaded:
        page.get_by_role("button", name="Download witnesses").click()
    data = json.loads(downloaded.value.path().read_text())
    assert len(data["features"]) == 10
    assert data["features"][0]["properties"]["sensitive"] is True

    for demo in ("district", "geofence"):
        page.locator("#demo").select_option(demo)
        expect(page.locator("#metric")).to_contain_text("/ 6")
        if demo == "geofence":
            page.locator("#point").select_option("VAN-25")
        page.locator(".lab-body").screenshot(path=OUT / f"{demo}.png")

    page.locator("#demo").select_option("custom")
    page.locator("#points").set_input_files(ROOT / "docs/examples/fiber-points.geojson")
    page.locator("#zones").set_input_files(ROOT / "docs/examples/fiber-zones.geojson")
    page.get_by_role("button", name="Audit files").click()
    expect(page.locator("#metric")).to_have_text("6 / 10")
    page.set_viewport_size({"width": 390, "height": 850})
    assert page.evaluate("document.documentElement.scrollWidth === window.innerWidth")
    assert not errors, errors
    print("Chromium: WASM, live radius, all scenarios, custom files, export, and mobile layout passed.")
