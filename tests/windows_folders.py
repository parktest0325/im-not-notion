"""B161, B162, B163. A disposable INN workbench, never a user's active connection."""
from pathlib import Path
import sys
from playwright.sync_api import expect, sync_playwright
from windows_editor import BINARY, editor, seed, test_workspace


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
        ui.button("폴더 속성").click()
        expect(dialog).to_be_visible()
        expect(save).to_be_enabled(timeout=10000)

    # B168. Check the actual order in the WebView, not just what was written to disk.
    def order(*paths):
        rows = ui.tree.locator(", ".join(f'[data-tree-path="/{path}"]' for path in paths))
        expect(rows).to_have_count(len(paths))
        assert rows.evaluate_all("items => items.map(e => e.dataset.treePath)") == ["/" + p for p in paths]

    order("archive", "notes", "entry.md")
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
    ui.item("notes").click()
    expect(ui.item("notes/_index.md")).to_have_count(0)
    order("notes/before", "notes/child", "notes/example.md")
    open_properties("notes/child")
    expect(dialog).to_contain_text("상위 폴더 설정에 따라 비공개")
    ui.field("순서").fill("20")
    ui.button("초안").click()
    expect(dialog).to_contain_text("404")
    save.click()
    expect(dialog).not_to_be_visible()
    assert 'visibility: "draft"' in (content / "notes/child/_index.md").read_text(encoding="utf8")
    order("notes/child", "notes/before", "notes/example.md")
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
    ui.item("notes").click(button="right")
    ui.button("이름 변경").click()
    ui.field("이름 변경").fill("renamed")
    ui.field("이름 변경").press("Enter")
    expect(ui.item("renamed")).to_be_visible()
    assert (content / "renamed/_index.md").read_text(encoding="utf8") == result
    assert (content / "renamed/example.md").read_bytes() == original
    assert (content / "renamed/child/_index.md").is_file()
    order("renamed", "archive")
    ui.choose("Hugo")
    ui.connected("Hugo")
    ui.item("notes").click(button="right")
    expect(ui.button("폴더 속성")).to_have_count(0)
    assert not errors, errors


if __name__ == "__main__":
    binary = Path(sys.argv[1]) if len(sys.argv) > 1 else BINARY
    output = Path(sys.argv[2]) if len(sys.argv) > 2 else None
    with test_workspace() as folder:
        seed(folder, binary=binary)
        content = folder / "innk/content"
        (content / "archive").mkdir()
        (content / "notes/before").mkdir()
        (content / "notes/child").mkdir()
        theme = folder / "innk/themes/sidewalk"
        theme.mkdir(parents=True)
        (theme / "theme.toml").write_text("folder_navigation=true\n", encoding="utf8")
        with (folder / "innk/config.toml").open("a", encoding="utf8") as cfg:
            cfg.write("\ntheme = 'sidewalk'\n")
        with sync_playwright() as pw, editor(pw, folder) as ui:
            exercise(ui, content, output)
    print("B161/B162 INN folder settings, inheritance, conflict, rename, Hugo separation OK")
