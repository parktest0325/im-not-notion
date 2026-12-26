"""B177. Read-mode Vim cursor in the real WebView2 preview and editor.

python tests/windows_vim_reader.py [path-to-im_not_notion.exe] [screenshot-directory]
"""
from pathlib import Path
import sys

from playwright.sync_api import expect, sync_playwright

from windows_editor import BINARY, editor, seed, test_workspace
from windows_vim import capture, ex


def reading(ui, line, column):
    page = ui.page
    expect(page.locator(".preview-body")).to_be_focused()
    expect(page.locator(".cm-content, .edit-badge")).to_have_count(0)
    expect(ui.button("이모지와 특수문자")).to_have_count(0)
    expect(ui.page.locator("#vim-state")).to_have_text("READ")
    expect(page.locator(".statusbar .position")).to_have_text(f"줄 {line}, 열 {column}")
    expect(page.locator("[data-vim-cursor]")).to_have_attribute("data-number", str(line))
    page.wait_for_function("""() => {
        const row = document.querySelector('[data-vim-cursor]')
        const rect = row.getBoundingClientRect()
        const pane = document.querySelector('#inn-document').getBoundingClientRect()
        const cell = getComputedStyle(row, '::after')
        const x = rect.left + parseFloat(cell.left), y = rect.top + parseFloat(cell.top)
        return cell.content !== 'none' && parseFloat(cell.width) > 0 && parseFloat(cell.height) > 0
            && x >= pane.left + 55 && x + parseFloat(cell.width) <= pane.right + 1
            && y >= pane.top - 1 && y + parseFloat(cell.height) <= pane.bottom + 1
    }""", timeout=3000)


def write(ui, text):
    page = ui.page
    expect(page.locator(".cm-content")).to_be_focused()
    expect(ui.page.locator("#vim-state")).to_have_text("INSERT")
    page.keyboard.insert_text(text)
    page.keyboard.press("Escape")
    ex(ui, "w")
    expect(page.locator(".preview-body")).to_be_focused()


def check_body(ui, path, output):
    page = ui.page
    preview = page.locator(".preview-body")
    press, keys = page.keyboard.press, page.keyboard.type
    before = path.read_bytes(), path.stat().st_mtime_ns
    ui.item(path.name).click()
    expect(preview).to_be_visible()
    preview.press("a")
    expect(page.locator(".cm-content, [data-vim-cursor], .statusbar .position")).to_have_count(0)
    ui.button("Vim 모드 설정").click()
    ui.field("Vim 모드 사용").check()
    ui.button("적용").click()
    reading(ui, 6, 1)
    keys("2l")
    press("ArrowDown")
    reading(ui, 7, 1)  # Empty rows have a cursor but do not erase the desired column.
    press("j")
    reading(ui, 8, 3)
    press("ArrowLeft")
    press("ArrowRight")
    keys("0w")
    reading(ui, 8, 4)
    capture(page, output, "reader")
    keys("eb")
    reading(ui, 8, 4)
    keys("gg")
    reading(ui, 1, 1)
    press("G")
    reading(ui, 17, 1)
    keys("8G")
    # Pick the right half of a glyph. Dragging a selection must still support copying.
    line = preview.locator('[data-number="8"]')

    def point(index):
        return line.evaluate("""(row, index) => {
            const r = document.createRange()
            r.setStart(row.firstChild, index)
            r.setEnd(row.firstChild, index + 1)
            const rect = r.getBoundingClientRect()
            return [rect.left + rect.width * .85, rect.top + rect.height / 2]
        }""", index)

    page.mouse.click(*point(4))
    reading(ui, 8, 5)
    page.mouse.move(*point(1))
    page.mouse.down()
    page.mouse.move(*point(10), steps=5)
    page.mouse.up()
    assert page.evaluate("getSelection().toString().length") > 4
    reading(ui, 8, 5)
    page.mouse.click(*point(3))
    reading(ui, 8, 4)
    assert (path.read_bytes(), path.stat().st_mtime_ns) == before
    preview.dispatch_event("keydown", {"key": "Process", "code": "KeyI", "isComposing": True})
    reading(ui, 8, 4)
    preview.dispatch_event("keydown", {"key": "Process", "code": "KeyI"})
    write(ui, "평균 ")
    reading(ui, 8, 6)
    assert "응답 평균 시간이" in path.read_text(encoding="utf8")
    keys("15G2l")
    reading(ui, 15, 3)
    press("a")
    write(ui, "추가")
    reading(ui, 15, 5)
    assert "가족👨‍👩‍👧‍👦추가와" in path.read_text(encoding="utf8")
    keys("le")
    press("Control+f")
    search = ui.field("본문 검색")
    expect(search).to_be_focused()
    search.fill("응답 평균")
    search.press("Enter")
    page.locator(".result-line").first.click()
    reading(ui, 8, 1)
    ui.button("검색 닫기").click()
    preview.focus()
    keys("10G")  # A collapsed opening marker maps to the first code row.
    reading(ui, 11, 1)
    keys("jw")
    reading(ui, 12, 7)
    press("Enter")
    expect(ui.page.locator("#vim-state")).to_have_text("NORMAL")
    expect(page.locator(".statusbar .position")).to_have_text("줄 12, 열 7")
    ex(ui, "w")
    reading(ui, 12, 7)
    press("Control+w")
    expect(ui.selected).to_have_count(0)


def check_media(ui, root):
    page = ui.page
    press = page.keyboard.press
    ui.item("figure.md").click()
    reading(ui, 6, 1)
    image = page.locator(".preview-img").last
    image.click()
    reading(ui, 11, 3)
    expect(page.locator("[data-vim-cursor]")).to_have_attribute("data-vim-cursor", "image")
    raw = image.get_attribute("data-raw")
    press("l")
    reading(ui, 11, len(raw) + 3)
    press("h")
    press("a")
    write(ui, "바깥")
    image.click()
    press("i")
    write(ui, "왼쪽")
    assert f"앞 왼쪽{raw}바깥 뒤" in (root / "figure.md").read_text(encoding="utf8")
    ui.item("fences.md").click()
    reading(ui, 6, 1)
    page.keyboard.type("908G")
    reading(ui, 908, 1)
    press("k")
    reading(ui, 906, 1)
    press("j")
    reading(ui, 908, 1)
    y = page.locator("[data-vim-cursor]").bounding_box()["y"]
    press("a")
    write(ui, "X")
    reading(ui, 908, 2)
    assert abs(page.locator("[data-vim-cursor]").bounding_box()["y"] - y) < 5
    assert "cXonst n = 180;" in (root / "fences.md").read_text(encoding="utf8")


def check_layout(ui, path):
    page = ui.page
    press, keys = page.keyboard.press, page.keyboard.type
    ui.item(path.name).click()
    reading(ui, 7, 1)
    press("j")
    reading(ui, 9, 1)  # Empty fenced block
    press("a")
    write(ui, "test")
    assert "~~~js\ntest\n~~~" in path.read_text(encoding="utf8")
    press("j")
    press("End")
    reading(ui, 13, 365)  # One tab, 360 ASCII letters and a semicolon.
    press("a")
    write(ui, "끝")
    reading(ui, 13, 366)
    press("Home")
    reading(ui, 13, 1)
    keys("j$")
    reading(ui, 15, 5101)
    press("i")
    write(ui, "글")
    reading(ui, 15, 5101)
    ui.button("Vim 모드 설정").click()
    ui.field("Vim 모드 사용").uncheck()
    ui.button("적용").click()
    expect(page.locator("[data-vim-cursor], .statusbar .position")).to_have_count(0)
    preview = page.locator(".preview-body")
    preview.press("i")
    expect(page.locator(".cm-content")).to_have_count(0)
    preview.press("Enter")
    expect(page.locator(".cm-content")).to_be_focused()


def main():
    binary = Path(sys.argv[1]) if len(sys.argv) > 1 else BINARY
    output = Path(sys.argv[2]) if len(sys.argv) > 2 else None
    with test_workspace() as folder, sync_playwright() as pw:
        seed(folder, binary=binary)
        root = folder / "innk/content"
        note, layout = root / "latency.md", root / "layout.md"
        note.write_text("---\nid: ac51dea0-dd77-47fa-97f2-33065c79df89\ntitle: API 응답 시간 기록하기\n"
                        "visibility: draft\n---\n## 느린 요청 찾기\n\n응답 시간이 150ms를 넘긴 요청을 로그에서 찾습니다.\n\n"
                        "~~~ts\nconst limit = 150;\nconst slow = logs.filter(item => item.ms > limit);\n~~~\n\n"
                        "가족👨‍👩‍👧‍👦와 함께 쓰는 앱의 API를 점검했습니다.\n\n", encoding="utf8")
        layout.write_text("---\nid: 7e528967-7ea8-45e0-8d7d-77803fc48670\ntitle: 줄 바꿈\nvisibility: draft\n---\n"
                          "~~~plain\n\n~~~\n~~~js\n~~~\n~~~ts\n\t" + "a" * 360 + ";\n~~~\n"
                          + "ABC 가나다   " * 510 + "끝\n", encoding="utf8")
        errors = []
        with editor(pw, folder) as ui:
            ui.page.on("pageerror", lambda error: errors.append(str(error)))
            ui.page.set_viewport_size(dict(width=1050, height=750))
            ui.page.emulate_media(color_scheme="dark")
            ui.connected("innk")
            check_body(ui, note, output)
            check_media(ui, root)
            ui.page.emulate_media(color_scheme="light")
            check_layout(ui, layout)
        assert not errors, errors
    print("B177 Windows OK - reading cursor, insert/append, search, Unicode, pictures, folds, scroll, opt-out")


if __name__ == "__main__":
    main()
