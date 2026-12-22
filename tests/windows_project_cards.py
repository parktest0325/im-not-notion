"""B165, B166. Edit portable article properties in a disposable local and SSH workspace."""

from pathlib import Path
import sys
from playwright.sync_api import expect, sync_playwright
from windows_editor import BINARY, editor, fixture, seed, test_workspace


def project(content, png):
    assets = content / "projects/demo.assets"
    assets.mkdir(parents=True)
    for name in ("one", "two"):
        (assets / (name + ".png")).write_bytes(png)
    file = content / "projects/demo.md"
    file.write_text(
        "---\nid: be4c116a-caba-4052-b668-cc84185af593\ntitle: 편집기\n"
        "visibility: public\ntags: [Rust, Markdown]\ndescription: 여러 서버를 지원하는 글 편집기\n---\n\n"
        "![첫 화면](demo.assets/one.png)\n\n![편집 화면](demo.assets/two.png)\n",
        encoding="utf8",
    )
    return file


def check(ui, file, screenshot=None):
    page = ui.page
    original = file.read_text(encoding="utf8")
    ui.button("프로젝트").click()
    ui.item("projects/demo.md").click()
    expect(ui.selected).to_have_attribute("title", "/projects/demo.md")
    panel = page.get_by_role("complementary", name="글 속성")
    pin = panel.get_by_label("고정", exact=True)
    cover = panel.get_by_role("combobox", name="대표 이미지", exact=True)
    props = ui.button("글 속성")
    def open_properties():
        if props.get_attribute("aria-pressed") != "true":
            props.click()
        expect(panel).to_be_visible()
        expect(pin).to_be_enabled()
    def save():
        page.locator(".cm-content").press("Control+s")
        ui.button("저장").click()
        expect(page.locator(".document-body .preview-body")).to_be_visible(timeout=14000)
        expect(panel).to_have_count(0)
    open_properties()
    expect(pin).not_to_be_checked()
    expect(cover).to_have_value("")
    assert file.read_text(encoding="utf8") == original
    expect(cover.locator("option")).to_have_count(3)
    cover.select_option("two.png")
    pin.check()
    expect(page.locator(".cm-content")).to_contain_text("pinned: true")
    if screenshot:
        screenshot.parent.mkdir(parents=True, exist_ok=True)
        panel.screenshot(path=screenshot)
    save()
    updated = file.read_text(encoding="utf8")
    assert 'cover_image: "two.png"' in updated and "pinned: true" in updated
    assert updated.split("---\n", 2)[2] == original.split("---\n", 2)[2]
    open_properties()
    expect(pin).to_be_checked()
    expect(cover).to_have_value("two.png")
    pin.uncheck()
    cover.select_option("")
    save()
    assert file.read_text(encoding="utf8") == original.replace("편집기\n---\n", "편집기\npinned: false\n---\n")


def main(binary=BINARY, screenshot=None):
    with test_workspace() as folder, sync_playwright() as pw:
        seed(folder, binary=binary)
        png = (folder / "innk/content/figure.assets/box.png").read_bytes()
        local = project(folder / "innk/content", png)
        remote = project(folder / "remote/site/content", png)
        with fixture(folder / "remote") as port, editor(pw, folder) as ui:
            errors = []
            ui.page.on("pageerror", lambda error: errors.append(str(error)))
            ui.page.set_viewport_size({"width": 1240, "height": 820})
            ui.connected("innk")
            check(ui, local, screenshot)
            ui.choose("Hugo")
            ui.connected("Hugo")
            ui.item("entry.md").click()
            ui.button("글 속성").click()
            panel = ui.page.locator('aside[aria-label="글 속성"]')
            expect(panel).to_be_visible()
            expect(panel.get_by_label("고정", exact=True)).to_have_count(0)
            expect(panel.get_by_role("combobox", name="대표 이미지", exact=True)).to_have_count(0)
            ui.register("개발 서버", port)
            check(ui, remote)
            assert not errors, errors
    print("B165/B166: INN cover and pin save, clear, body preservation, local + SSH + Hugo separation OK")


if __name__ == "__main__":
    main(*(Path(arg).resolve() for arg in sys.argv[1:]))
