"""B193/B194. Exercise filename-only creation and folder initialization in WebView2."""
from pathlib import Path
import re
import sys
from uuid import UUID

from windows_editor import BINARY, editor, expect, seed, sync_playwright, test_workspace


def open_post(ui, folder=""):
    if folder:
        ui.item(folder).click(button="right")
        ui.page.locator(".tree-context-menu").get_by_role("button", name="새 글", exact=True).click()
    else:
        ui.button("새 글").click()
    dialog = ui.page.get_by_role("dialog", name="새 글", exact=True)
    field = dialog.get_by_label("파일명", exact=True)
    prefix = dialog.get_by_role("button", name="폴더 경로 수정")
    title = dialog.get_by_label("제목", exact=True)
    expect(field).to_be_focused()
    expect(field).to_have_value("")
    expect(title).to_have_value("")
    expect(prefix).to_have_text(folder + "/")
    expect(ui.button("만들기")).to_be_disabled()
    return dialog, prefix, field, title


def create_folder(ui, name):
    ui.button("새 폴더").click()
    ui.field("폴더 경로").fill(name)
    ui.button("만들기").click()
    expect(ui.item(name)).to_be_visible()


def main(binary=BINARY, output=None):
    with test_workspace() as folder, sync_playwright() as pw:
        seed(folder, binary=binary)
        content = folder / "innk/content"
        source = content / "notes/example.md"
        before = source.read_bytes()
        with editor(pw, folder) as ui:
            ui.connected("innk")
            page = ui.page
            page.set_viewport_size(dict(width=1180, height=780))
            page.emulate_media(color_scheme="dark")
            dialog, prefix, field, title = open_post(ui, "notes")
            create = ui.button("만들기")
            for name in [".md", "../bad.md", "bad/name", "bad\\name"]:
                field.fill(name)
                expect(create).to_be_disabled()
                expect(dialog.get_by_role("alert")).to_be_visible()
            field.fill("example.md")
            expect(dialog.locator(".extension")).to_have_count(0)
            field.press("Enter")
            expect(dialog.get_by_role("alert")).to_be_visible()
            assert source.read_bytes() == before
            field.press("Control+a")
            page.keyboard.insert_text("개발 일지.v2")
            expect(dialog.get_by_role("alert")).to_have_count(0)
            expect(prefix).to_have_text("notes/")
            expect(title).to_have_attribute("placeholder", "개발 일지.v2")
            expect(dialog.locator(".extension")).to_have_text(".md")
            expect(create).to_be_enabled()
            page.mouse.move(0, 0)
            if output:
                output.mkdir(exist_ok=True, parents=True)
                dialog.screenshot(path=output / "new-post.png", animations="disabled")
            color = prefix.evaluate("e => getComputedStyle(e).backgroundColor")
            prefix.hover()
            expect(prefix).not_to_have_css("background-color", color)
            if output:
                dialog.screenshot(path=output / "new-post-hover.png", animations="disabled")
            prefix.click()
            path = ui.field("폴더 경로")
            expect(path).to_be_focused()
            expect(path).to_have_value("notes/")
            path.fill("other/path")
            path.press("Escape")
            expect(field).to_be_focused()
            expect(prefix).to_have_text("notes/")
            expect(field).to_have_value("개발 일지.v2")
            title.fill("직접 입력")
            field.fill("개발 일지.v3")
            expect(title).to_have_value("직접 입력")
            title.fill("")
            expect(title).to_have_attribute("placeholder", "개발 일지.v3")
            field.press("Enter")
            expect(ui.selected).to_have_attribute("title", "/notes/개발 일지.v3.md")
            saved = (content / "notes/개발 일지.v3.md").read_text(encoding="utf8")
            UUID(re.search(r"^id: (.+)$", saved, re.M).group(1))
            assert 'title: "개발 일지.v3"' in saved and "visibility: draft" in saved
            assert not (content / "other").exists()

            dialog, prefix, field, title = open_post(ui)
            field.fill("hello.MD")
            title.fill("별도의 제목")
            field.press("Shift+Tab")
            expect(prefix).to_be_focused()
            prefix.press("Enter")
            path.fill("notes/../bad")
            expect(create).to_be_disabled()
            path.fill("notes/기술 블로그 개발 기록/서버 설정/운영")
            path.press("Enter")
            expect(field).to_be_focused()
            expect(title).to_have_value("별도의 제목")
            expect(prefix).to_have_text("notes/기술 블로그 개발 기록/서버 설정/운영/")
            page.emulate_media(color_scheme="light")
            page.set_viewport_size(dict(width=350, height=460))
            expect(create).to_be_in_viewport()
            assert field.bounding_box()["width"] >= 100
            assert dialog.locator(".popup-body").evaluate("e => e.scrollWidth <= e.clientWidth + 1")
            if output:
                dialog.screenshot(path=output / "new-post-narrow.png", animations="disabled")
            prefix.click()
            path.fill("/notes/운영/")
            if output:
                dialog.screenshot(path=output / "new-post-edit.png", animations="disabled")
            # A single click after editing the folder must commit both fields.
            create.click()
            expect(ui.selected).to_have_attribute("title", "/notes/운영/hello.md")
            assert 'title: "별도의 제목"' in (content / "notes/운영/hello.md").read_text(encoding="utf8")
            assert not (content / "notes/운영/_index.md").exists()
            assert source.read_bytes() == before
            page.set_viewport_size(dict(width=1180, height=780))
            dialog, prefix, field, title = open_post(ui, "notes")
            prefix.click()
            path.fill("")
            path.press("Tab")
            expect(prefix).to_have_text("/")
            expect(field).to_be_focused()
            field.fill("top")
            field.press("Enter")
            expect(ui.selected).to_have_attribute("title", "/top.md")
            assert (content / "top.md").is_file()

            create_folder(ui, "새 폴더")
            policy = content / "새 폴더/_index.md"
            assert policy.read_text(encoding="utf8") == "---\nvisibility: public\n---\n"
            ui.item("새 폴더").click()
            expect(ui.selected).to_have_attribute("title", "/새 폴더/_index.md")
            expect(ui.item("새 폴더/_index.md")).to_be_visible()
            if output:
                expect(page.locator(".preview-body")).to_contain_text("visibility: public")
                page.set_viewport_size(dict(width=1024, height=364))
                expect(ui.item("새 폴더/_index.md")).to_be_in_viewport()
                ui.tree.screenshot(path=output / "new-folder.png", animations="disabled")
                page.set_viewport_size(dict(width=1180, height=780))
            ui.choose("Hugo")
            ui.connected("Hugo")
            create_folder(ui, "dev")
            assert (folder / "hugo/content/dev/_index.md").read_text(encoding="utf8") == "---\ndraft: false\n---\n"
            dialog, prefix, field, title = open_post(ui, "dev")
            field.fill("hello-world.md")
            field.press("Enter")
            expect(ui.selected).to_have_attribute("title", "/dev/hello-world.md")
            hugo = (folder / "hugo/content/dev/hello-world.md").read_text(encoding="utf8")
            assert 'title: "hello-world"' in hugo and "draft: true" in hugo
    print("B193/B194 Windows OK - paths, hover, keyboard, title, draft, indexes, Hugo and innk")


if __name__ == "__main__":
    main(*map(Path, sys.argv[1:]))
