"""B161, B162, B163, B189, B190, B191. A disposable INN workbench, never a user's active connection."""
from pathlib import Path
import sys
import re
from playwright.sync_api import expect, sync_playwright
from windows_editor import BINARY, editor, seed, test_workspace


HUGO = "---\r\ntitle: Notes\r\nweight: 55 # order\r\ndraft: false\r\ncustom: [a, b]\r\n---\r\nHugo introduction\r\n"


def exercise(ui, content, directory=None):
    page = ui.page
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    ui.connected("innk")
    page.set_viewport_size(dict(width=1300, height=840))
    policy = content / "notes/_index.md"
    article = content / "notes/example.md"
    original = article.read_bytes()
    ui.item("entry.md").click()
    dialog = page.get_by_role("dialog", name="폴더 속성")
    save = dialog.get_by_role("button", name="저장")
    def open_properties(path):
        ui.item(path).click(button="right")
        page.locator(".tree-context-menu").get_by_role("button", name="폴더 속성", exact=True).click()
        expect(dialog).to_be_visible()
        expect(save).to_be_enabled(timeout=10000)

    # B168. Check the actual order in the WebView, not just what was written to disk.
    def order(*paths):
        rows = ui.tree.locator(", ".join(f'[data-tree-path="/{path}"]' for path in paths))
        expect(rows).to_have_count(len(paths))
        assert rows.evaluate_all("items => items.map(e => e.dataset.treePath)") == ["/" + p for p in paths]

    order("archive", "notes", "entry.md")
    # B191. A literal underscore is a normal directory, even at the root.
    ui.button("새 폴더").click()
    ui.field("폴더 경로").fill("_")
    ui.button("만들기").click()
    expect(ui.item("_")).to_be_visible()
    assert (content / "_").is_dir()
    ui.item("_").click(button="right")
    ui.button("삭제").click()
    ui.button("삭제").click()
    expect(ui.item("_")).to_have_count(0)
    assert not (content / "_").exists()
    ui.item("entry.md").click()
    open_properties("notes")
    assert not policy.exists()
    expect(ui.button("공개")).to_have_attribute("aria-pressed", "true")
    ui.field("표시 이름").fill("기술 노트")
    ui.field("순서").fill("-2")
    ui.field("설명").fill("코드와 실험 기록")
    ui.button("비공개").click()
    expect(dialog).to_contain_text("RSS")
    if directory:
        directory.mkdir(parents=True, exist_ok=True)
        dialog.screenshot(path=directory / "folder-properties.png")
    save.click()
    expect(dialog).not_to_be_visible()
    text = policy.read_text(encoding="utf8")
    assert 'visibility: "private"' in text and 'title: "기술 노트"' in text and "weight: -2" in text
    assert "id:" not in text and article.read_bytes() == original
    order("notes", "archive", "entry.md")
    expect(ui.selected).to_have_attribute("title", "/entry.md")
    # B190. A first lazy expansion opens the existing settings in a tab.
    notes = ui.item("notes")
    source = ui.item("notes/_index.md")
    preview = page.locator(".preview-body")
    notes.click()
    expect(ui.selected).to_have_attribute("title", "/notes/_index.md")
    expect(preview).to_contain_text("weight: -2")
    order("notes/before", "notes/child", "notes/example.md", "notes/_index.md")
    if directory:
        page.screenshot(path=directory / "folder-activation.png", clip=dict(x=0, y=0, width=795, height=284))
    notes.press("Space")
    expect(source).to_have_count(0)
    expect(ui.selected).to_have_attribute("title", "/notes/_index.md")
    ui.item("entry.md").click()
    notes.click(modifiers=["Control"])
    expect(notes).to_have_attribute("aria-expanded", "false")
    expect(ui.selected).to_have_attribute("title", "/entry.md")
    ui.item("entry.md").click()
    ui.button("notes 펼치기").click()
    expect(source).to_be_visible()
    expect(ui.selected).to_have_attribute("title", "/entry.md")
    # B190, B196. A folder activation leaves the unsaved post in its own tab.
    saved_entry = (content / "entry.md").read_bytes()
    preview.press("Enter")
    code = page.locator(".cm-content")
    code.press("Control+End")
    page.keyboard.insert_text("pending change")
    notes.click()
    expect(ui.selected).to_have_attribute("title", "/notes/_index.md")
    expect(ui.button("저장 안 함")).to_have_count(0)
    ui.item("entry.md").click()
    expect(ui.selected).to_have_attribute("title", "/entry.md")
    expect(code).to_contain_text("pending change")
    code.press("Escape")
    ui.button("저장 안 함").click()
    expect(preview).to_be_visible()
    assert (content / "entry.md").read_bytes() == saved_entry
    notes.press("Enter")
    expect(ui.selected).to_have_attribute("title", "/notes/_index.md")
    expect(source).to_be_visible()
    expect(page.locator('[role="tab"][title="/notes/_index.md"]')).to_have_count(1)
    ui.item("entry.md").click()
    ui.item("notes/child").click()
    expect(ui.selected).to_have_attribute("title", "/entry.md")
    assert not (content / "notes/child/_index.md").exists()
    open_properties("notes/child")
    expect(dialog).to_contain_text("상위 폴더 설정에 따라 비공개")
    ui.field("순서").fill("20")
    ui.button("초안").click()
    expect(dialog).to_contain_text("404")
    save.click()
    expect(dialog).not_to_be_visible()
    assert 'visibility: "draft"' in (content / "notes/child/_index.md").read_text(encoding="utf8")
    order("notes/child", "notes/before", "notes/example.md", "notes/_index.md")
    expect(ui.item("notes/child/_index.md")).to_be_visible()
    ui.item("entry.md").click()
    ui.item("notes/child").click()
    expect(ui.selected).to_have_attribute("title", "/notes/child/_index.md")
    expect(preview).to_contain_text('visibility: "draft"')
    ui.item("entry.md").click()
    open_properties("notes/before")
    ui.field("순서").fill("20")
    ui.field("표시 이름").fill("ZZZ")
    save.click()
    expect(dialog).not_to_be_visible()
    order("notes/child", "notes/before")
    open_properties("notes/before")
    ui.field("표시 이름").fill("AAA")
    save.click()
    expect(dialog).not_to_be_visible()
    order("notes/before", "notes/child")
    expect(ui.selected).to_have_attribute("title", "/entry.md")
    open_properties("notes")
    expect(ui.field("순서")).to_have_value("-2")
    policy.write_text(text.replace("---\n", "---\naliases: [Former]\n", 1) + "notes\n", encoding="utf8")
    ui.button("공개").click()
    save.click()
    expect(dialog.locator("p[role=alert]")).to_contain_text("바뀌었습니다")
    assert 'visibility: "private"' in policy.read_text(encoding="utf8")
    order("notes", "archive")
    ui.button("다시 불러오기").click()
    expect(ui.button("비공개")).to_have_attribute("aria-pressed", "true")
    ui.button("공개").click()
    save.click()
    expect(dialog).not_to_be_visible()
    result = policy.read_text(encoding="utf8")
    assert 'visibility: "public"' in result and 'aliases: [Former]' in result and result.endswith("notes\n")
    # B189. Source edits and the properties dialog reflect each other.
    source.click()
    expect(ui.selected).to_have_attribute("title", "/notes/_index.md")
    expect(ui.button("사이트 보기")).to_be_disabled()
    expect(ui.button("글 속성")).to_have_count(0)
    expect(preview).to_contain_text("weight: -2")
    source.click(button="right")
    menu = page.locator(".tree-context-menu")
    expect(menu.get_by_role("button", name="삭제")).to_have_count(0)
    expect(menu.get_by_role("button", name="이름 변경")).to_have_count(0)
    menu.get_by_role("button", name="원문 열기").click()
    preview.get_by_text("weight: -2", exact=True).dblclick()
    expect(code).to_be_focused()
    code.press("Control+End")
    page.keyboard.insert_text("raw note")
    expect(page.get_by_text("변경 사항 있음 · 수동 저장", exact=True)).to_be_visible()
    # Deliberately cross one full 5-second autosave interval.
    page.wait_for_timeout(5300)
    assert policy.read_text(encoding="utf8") == result
    ui.button("폴더 속성").click()
    expect(save).to_be_disabled()
    expect(dialog).to_contain_text("원문을 먼저 저장")
    dialog.get_by_role("button", name="취소").click()
    code.press("Control+s")
    ui.button("저장").click()
    expect(preview).to_contain_text("raw note")
    result += "raw note"
    assert policy.read_text(encoding="utf8") == result
    ui.button("폴더 속성").click()
    expect(ui.field("순서")).to_have_value("-2")
    ui.field("순서").fill("-3")
    save.click()
    expect(dialog).not_to_be_visible()
    expect(preview).to_contain_text("weight: -3")
    result = result.replace("weight: -2", "weight: -3")
    assert policy.read_text(encoding="utf8") == result
    if directory:
        expect(page.locator(".toast")).to_have_count(0, timeout=12000)
        page.screenshot(path=directory / "folder-source.png")

    # Switch off visibility, then still reach the source from the folder form.
    def toggle(visible):
        ui.tree.locator(".section-header").first.click(button="right")
        option = menu.get_by_role("menuitemcheckbox", name=re.compile("폴더 설정 파일 표시"))
        expect(option).to_have_attribute("aria-checked", str(not visible).lower())
        option.click()
        assert page.evaluate("localStorage.getItem('inn.tree.folderFiles')") == ("on" if visible else "off")

    toggle(False)
    expect(source).to_have_count(0)
    expect(ui.selected).to_have_attribute("title", "/notes/_index.md")
    ui.item("entry.md").click()
    notes.click()
    expect(ui.selected).to_have_attribute("title", "/entry.md")
    expect(source).to_have_count(0)
    open_properties("notes")
    dialog.get_by_role("button", name="원문 열기").click()
    expect(preview).to_contain_text("raw note")
    ui.item("entry.md").click()
    ui.item("notes").click(button="right")
    ui.button("이름 변경").click()
    # B191. The same folder, settings and article survive an underscore rename.
    ui.field("이름 변경").fill("_renamed")
    ui.field("이름 변경").press("Enter")
    expect(ui.item("_renamed")).to_be_visible()
    assert (content / "_renamed/_index.md").read_text(encoding="utf8") == result
    assert (content / "_renamed/example.md").read_bytes() == original
    assert (content / "_renamed/child/_index.md").is_file()
    order("_renamed", "archive")
    ui.choose("Hugo")
    ui.connected("Hugo")
    # B189. The same view setting applies to Hugo. Its folder file is also a page.
    ui.item("notes").click()
    expect(ui.item("notes/_index.md")).to_have_count(0)
    toggle(True)
    expect(ui.item("notes/_index.md")).to_be_visible()
    order("guide", "notes", "archive")
    order("notes/story.md", "notes/_index.md")
    ui.item("notes/story.md").click()
    expect(ui.selected).to_have_attribute("title", "/notes/story.md")
    ui.item("notes").click()
    expect(ui.selected).to_have_attribute("title", "/notes/_index.md")
    expect(preview).to_contain_text("Hugo introduction")
    ui.check_site("http://127.0.0.1:1313/notes/")
    open_properties("notes")
    expect(ui.field("표시 이름")).to_have_value("Notes")
    expect(ui.button("비공개")).to_have_count(0)
    expect(ui.field("순서")).to_have_value("55")
    ui.field("순서").fill("-4")
    dialog.get_by_role("checkbox", name="초안").check()
    if directory:
        dialog.screenshot(path=directory / "hugo-folder.png")
    save.click()
    expect(dialog).not_to_be_visible()
    expect(preview).to_contain_text("weight: -4")
    order("notes", "guide", "archive")
    hugo = content.parent.parent / "hugo/content"
    assert (hugo / "notes/_index.md").read_bytes() == HUGO.replace("55 #", "-4 #").replace("draft: false", "draft: true").encode()
    open_properties("archive")
    expect(dialog.get_by_role("button", name="원문 열기")).to_have_count(0)
    assert not (hugo / "archive/_index.md").exists()
    ui.field("표시 이름").fill("Archive")
    save.click()
    expect(dialog).not_to_be_visible()
    ui.item("archive").click()
    expect(ui.item("archive/_index.md")).to_be_visible()
    expect(ui.selected).to_have_attribute("title", "/archive/_index.md")
    assert "visibility" not in (hugo / "archive/_index.md").read_text(encoding="utf8")
    assert (content / "_renamed/example.md").read_bytes() == original
    # The section heading owns the content root, including an empty relative path.
    ui.tree.locator(".section-header").first.click(button="right")
    menu.get_by_role("button", name="폴더 속성").click()
    expect(save).to_be_enabled()
    assert not (hugo / "_index.md").exists()
    ui.field("표시 이름").fill("Home")
    save.click()
    expect(dialog).not_to_be_visible()
    expect(ui.item("_index.md")).to_be_visible()
    order("notes", "guide", "archive", "entry.md", "_index.md")
    assert 'title: "Home"' in (hugo / "_index.md").read_text(encoding="utf8")
    toggle(False)
    expect(ui.item("_index.md")).to_have_count(0)
    assert not errors, errors


if __name__ == "__main__":
    binary = Path(sys.argv[1]) if len(sys.argv) > 1 else BINARY
    output = Path(sys.argv[2]) if len(sys.argv) > 2 else None
    with test_workspace() as folder:
        seed(folder, binary=binary)
        hugo = folder / "hugo/content"
        (hugo / "notes/_index.md").write_bytes(HUGO.encode())
        (hugo / "notes/story.md").write_text("Hugo article", encoding="utf8")
        (hugo / "archive").mkdir()
        (hugo / "guide").mkdir()
        (hugo / "guide/_index.md").write_text("---\nweight: 2\n---\n", encoding="utf8")
        content = folder / "innk/content"
        (content / "archive").mkdir()
        (content / "notes/before").mkdir()
        (content / "notes/child").mkdir()
        theme = folder / "innk/themes/sidewalk"
        theme.mkdir(parents=True)
        (theme / "theme.toml").write_text("folder_navigation=true\n", encoding="utf8")
        with (folder / "innk/config.toml").open("a", encoding="utf8") as cfg:
            cfg.write("\ntheme = 'sidewalk'\n")
        with sync_playwright() as pw:
            with editor(pw, folder) as ui:
                exercise(ui, content, output)
            # The presentation choice survives a fresh process. Both controls
            # change only the webview preference, even before saving a site.
            with editor(pw, folder) as ui:
                ui.connected("Hugo")
                expect(ui.item("archive")).to_be_visible()
                expect(ui.item("_index.md")).to_have_count(0)
                ui.button("연결 관리").click()
                ui.button("Hugo 수정").click()
                ui.button("사이트").click()
                option = ui.page.get_by_role("checkbox", name=re.compile("폴더 설정 파일 표시"))
                expect(option).not_to_be_checked()
                option.check()
                expect(ui.item("_index.md")).to_have_count(1)
                assert ui.page.evaluate("localStorage.getItem('inn.tree.folderFiles')") == "on"
    print("B161/B162/B168/B189/B190/B191 INN folders, raw source, inheritance, conflict, visibility and Hugo pages OK")
