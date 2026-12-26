"""B173–B176. Exercise the real INN editor in a disposable WebView2 profile.

python tests/windows_vim.py [path-to-im_not_notion.exe] [screenshot-directory]
"""
import json
from pathlib import Path
import sys

from playwright.sync_api import expect, sync_playwright

from windows_editor import BINARY, editor, seed, test_workspace
from windows_inserts import paste_image


def ex(ui, command):
    ui.page.keyboard.press(":")
    line = ui.field("Vim 명령")
    expect(line).to_be_focused()
    line.fill(command)
    line.press("Enter")


def capture(page, output, name):
    if output:
        output.mkdir(parents=True, exist_ok=True)
        page.mouse.move(3, 36)
        page.screenshot(path=output / (name + ".png"), animations="disabled")


def check_tabs(ui):
    # B175. Work without Vim, skip key repeats, restore the closed document.
    page = ui.page
    press = page.keyboard.press
    preview = page.locator(".preview-body")
    ui.item("entry.md").click()
    ui.item("move.md").click()
    preview.press("Enter")
    expect(page.locator(".cm-content")).to_be_focused()
    assert not page.evaluate("performance.getEntriesByType('resource').some(r=>r.name.includes('vimEditor-'))")
    press("Control+w")
    expect(ui.selected).to_have_attribute("title", "/entry.md")
    expect(preview).to_be_focused()
    preview.dispatch_event("keydown", {"key": "w", "ctrlKey": True, "repeat": True})
    expect(ui.selected).to_have_attribute("title", "/entry.md")
    press("Control+Shift+t")
    expect(ui.selected).to_have_attribute("title", "/move.md")
    expect(preview).to_be_focused()
    # Both the connection editor and status bar open the same local preferences.
    ui.button("연결 관리").click()
    ui.button("innk 수정").click()
    ui.button("단축키").click()
    ui.button("Vim 설정 · 꺼짐").click()
    ui.field("Vim 모드 사용").check()
    ui.button("취소").click()
    expect(ui.button("Vim 설정 · 꺼짐")).to_be_visible()
    press("Escape")
    expect(page.locator("dialog")).to_have_count(0)


def check_vim(ui, path, output):
    # B173. Modal editing, native and Vim search, IME, Ex and both save paths.
    page = ui.page
    press = page.keyboard.press
    mode = page.locator("#vim-state")
    preview = page.locator(".preview-body")
    code = page.locator(".cm-content")
    position = page.locator(".statusbar .position")
    ui.button("Vim 모드 설정").click()
    ui.field("Vim 모드 사용").check()
    expect(ui.button("Ctrl+W · INN")).to_have_attribute("aria-pressed", "true")
    capture(page, output, "settings")
    ui.button("적용").click()
    expect(page.locator("dialog")).to_have_count(0)
    preview.get_by_text("alpha beta gamma", exact=True).dblclick()
    expect(code).to_be_focused()
    expect(mode).to_have_text("NORMAL")
    expect(position).to_have_text("줄 6, 열 1")
    for key in ("w", "v", "e"):
        press(key)
    expect(mode).to_have_text("VISUAL")
    ui.button("Vim 모드 설정").click()
    ui.button("취소").click()
    expect(code).to_be_focused()
    assert page.evaluate("getSelection().toString()") == "beta"
    press("Escape")
    for key in ("0", "d", "w", "u", "Control+r"):
        press(key)
    expect(page.locator(".cm-activeLine")).to_have_text("beta gamma")
    press("u")
    press("/")
    expect(mode).to_have_text("SEARCH")
    expect(ui.field("Vim 검색")).to_be_focused()
    page.keyboard.type("second")
    press("Enter")
    expect(page.locator(".cm-activeLine")).to_have_text("second line")
    press("Escape")
    ex(ui, "%s/alpha/first/g")
    expect(code).to_contain_text("first beta gamma")
    press("6")
    press("G")
    press("0")
    code.dispatch_event("keydown", {"key": "Process", "code": "KeyI"})
    expect(mode).to_have_text("INSERT")
    cdp = page.context.new_cdp_session(page)
    for text in ["ㅂ", "블", "블로", "블로그"]:
        cdp.send("Input.imeSetComposition", dict(text=text, selectionStart=len(text), selectionEnd=len(text)))
    cdp.send("Input.insertText", {"text": "블로그 "})
    cdp.detach()
    press("Escape")
    expect(mode).to_have_text("NORMAL")
    expect(position).to_have_text("줄 6, 열 4")
    press(":")
    expect(mode).to_have_text("COMMAND")
    ui.field("Vim 명령").fill("w")
    capture(page, output, "write")
    press("Enter")
    expect(preview).to_be_focused()
    expect(ui.selected).to_have_attribute("title", "/move.md")
    assert "블로그 first beta gamma" in path.read_text(encoding="utf8")
    press("i")
    expect(mode).to_have_text("INSERT")
    expect(position).to_have_text("줄 6, 열 4")
    page.keyboard.insert_text(" 글")
    press("Escape")
    ex(ui, "wq")
    expect(ui.selected).to_have_attribute("title", "/entry.md")
    expect(preview).to_be_focused()
    assert "블로그 글 first beta gamma" in path.read_text(encoding="utf8")
    # Frequent saves must not cover the next dialog's controls on a small window.
    viewport = page.viewport_size
    page.set_viewport_size(dict(width=490, height=598))
    ui.button("Vim 모드 설정").click()
    expect(page.locator(".toast-success")).to_have_count(0)
    ui.button("취소").click()
    page.set_viewport_size(viewport)
    press("Control+Shift+t")
    expect(preview).to_be_focused()
    expect(preview).to_contain_text("블로그 글 first beta gamma")
    press(":")
    expect(ui.field("Vim 명령")).to_be_focused()
    press("Escape")
    expect(code).to_be_focused()


def check_shortcuts(ui, path, output):
    # B174, B175. Existing controls still own their keys. Dirty tabs have one decision.
    page = ui.page
    press = page.keyboard.press
    mode = page.locator("#vim-state")
    code = page.locator(".cm-content")
    unsaved = page.get_by_role("dialog", name="저장하지 않은 변경 사항")
    for key, field in (("Control+f", "찾기"), ("Control+h", "바꿀 내용")):
        press(key)
        expect(ui.field(field)).to_be_focused()
        press("Escape")
        expect(code).to_be_focused()
    press("Control+.")
    expect(page.get_by_role("dialog", name="이모지와 특수문자")).to_be_visible()
    press("Escape")
    press("Control+s")
    expect(page.get_by_role("dialog", name="글 저장")).to_be_visible()
    press("Escape")
    before = path.read_bytes()
    press("i")
    page.keyboard.insert_text("미저장 ")
    ui.button("플러그인").click()
    expect(ui.button("플러그인 탭 닫기")).to_be_visible()
    press("Control+w")
    expect(ui.button("플러그인 탭 닫기")).to_have_count(0)
    expect(code).to_be_focused()
    expect(mode).to_have_text("INSERT")
    press("Control+w")
    expect(unsaved).to_be_visible()
    press("Control+w")
    expect(unsaved).to_be_visible()
    capture(page, output, "close")
    ui.button("취소").click()
    expect(code).to_be_focused()
    press("Escape")
    ex(ui, "q")
    expect(unsaved).to_be_visible()
    press("Escape")
    expect(code).to_contain_text("미저장 ")
    ex(ui, "q!")
    expect(ui.selected).to_have_attribute("title", "/entry.md")
    assert path.read_bytes() == before
    press("Control+Shift+t")
    expect(page.locator(".preview-body")).to_be_focused()
    press("i")
    page.keyboard.insert_text("저장 ")
    press("Control+w")
    expect(unsaved).to_be_visible()
    ui.button("저장").click()
    expect(ui.selected).to_have_attribute("title", "/entry.md")
    assert "저장 블로그 글" in path.read_text(encoding="utf8")
    press("Control+w")
    expect(ui.selected).to_have_count(0)


def check_discard_images(ui, folder, path):
    # B173. Discard only the new attachment. Keep the saved post and other assets.
    page = ui.page
    press = page.keyboard.press
    before = path.read_bytes()
    sample = folder / "innk/content/figure.assets/box.png"
    ui.item("move.md").click()
    page.locator(".preview-body").press("Enter")
    code = page.locator(".cm-content")
    expect(code).to_be_focused()
    press("v")
    press("e")
    press("Control+b")
    expect(code).to_contain_text("**저장**")
    press("Escape")
    press("0")
    press("i")
    paste_image(page, sample)
    expect(code.locator(".cm-inline-img")).to_be_visible()
    attachments = path.with_suffix(".assets")
    assert len(list(attachments.glob("*.png"))) == 1
    press("Escape")
    ex(ui, "q!")
    expect(ui.selected).to_have_count(0)
    assert not list(attachments.glob("*.png"))
    assert path.read_bytes() == before and sample.is_file()


def check_pending_save(ui, path):
    # B173. Delay the result of an actual IPC save, not the write itself.
    page = ui.page
    press = page.keyboard.press
    ui.item("move.md").click()
    page.locator(".preview-body").press("i")
    code = page.locator(".cm-content")
    expect(code).to_be_focused()
    page.keyboard.insert_text("one ")
    press("Escape")
    ex(ui, "w unrelated.md")
    expect(page.get_by_text("이 명령은 파일 이름이나 범위", exact=False)).to_be_visible()
    assert not (path.parent / "unrelated.md").exists()
    page.evaluate("""() => {
        const original = window.fetch.bind(window);
        window.fetch = async (resource, init) => {
            const url = new URL(resource instanceof Request ? resource.url : resource, location.href);
            if (url.hostname !== 'ipc.localhost' || url.pathname !== '/workspace_save')
                return original(resource, init);
            window.fetch = original;
            const response = await original(resource, init);
            await new Promise(resolve => { window.finishSave = resolve; });
            return response;
        };
    }""")
    ex(ui, "wq")
    page.wait_for_function("typeof window.finishSave === 'function'")
    press("0")
    press("i")
    page.keyboard.insert_text("two ")
    press("Escape")
    page.evaluate("window.finishSave()")
    expect(page.get_by_text("저장 중 새로 입력", exact=False)).to_be_visible()
    expect(code).to_contain_text("two one 저장 ")
    assert "two one" not in path.read_text(encoding="utf8")
    ex(ui, "w")
    expect(page.locator(".preview-body")).to_be_focused()
    assert "two one 저장" in path.read_text(encoding="utf8")
    press("i")
    expect(code).to_be_focused()
    page.keyboard.insert_text("three ")
    press("Escape")
    external = path.read_text(encoding="utf8") + "external\n"
    path.write_text(external, encoding="utf8")
    ex(ui, "wq")
    expect(ui.button("파일 다시 읽기")).to_be_visible()
    expect(code).to_contain_text("three ")
    assert path.read_text(encoding="utf8") == external
    ex(ui, "q!")
    expect(ui.selected).to_have_count(0)


def check_line_numbers(ui, folder, output):
    # B176. A preceding document with jump history must not own the next jump.
    page = ui.page
    press = page.keyboard.press
    preview = page.locator(".preview-body")
    position = page.locator(".statusbar .position")
    code = page.locator(".cm-content")
    ui.item("entry.md").click()
    preview.press("Enter")
    expect(code).to_be_focused()
    ex(ui, "3")
    ex(ui, "q")
    expect(ui.selected).to_have_count(0)
    path = folder / "innk/content/fences.md"
    source = path.read_text(encoding="utf8").replace("const n = 180;", "    const n = 180;")
    path.write_text(source, encoding="utf8")
    lines = source.split("\n")
    ui.item("fences.md").click()
    expect(preview).to_be_visible()
    preview.focus()
    press(":")
    expect(ui.field("Vim 명령")).to_be_focused()
    page.keyboard.type("908")
    press("Enter")
    expect(position).to_have_text("줄 908, 열 5")
    expect(code).to_be_focused()
    expect(code.locator(".cm-activeLine")).to_have_text(lines[907])
    expect(page.locator(".cm-lineNumbers").get_by_text("908", exact=True)).to_be_visible()
    page.wait_for_function("""() => {
        const row = document.querySelector(".cm-activeLine").getBoundingClientRect()
        const pane = document.querySelector(".cm-scroller").getBoundingClientRect()
        return Math.abs((row.top + row.bottom - pane.top - pane.bottom) / 2) < row.height * 2
    }""")
    # The async syntax highlighter must not shift text away from the block cursor.
    page.wait_for_function("""() => {
        const keyword = document.querySelector(".cm-activeLine span")
        const cursor = document.querySelector(".cm-fat-cursor")
        if (keyword?.textContent !== "const" || !cursor) return false
        return Math.abs(keyword.getBoundingClientRect().left - cursor.getBoundingClientRect().left) < 1
    }""")
    if output:
        expect(page.locator(".toast")).to_have_count(0)
    capture(page, output, "line")
    press("Control+o")
    expect(position).to_have_text("줄 6, 열 1")
    for command, target in [("42", 42), ("+5", 47), ("-5", 42), ("910", 910),
                            ("0", 1), ("1", 1), ("999999", len(lines)), ("$", len(lines))]:
        ex(ui, command)
        expect(position).to_have_text(f"줄 {target}, 열 1")
        expect(code.locator(".cm-activeLine")).to_have_text(lines[target - 1])
    press(":")
    ui.field("Vim 명령").fill("98")
    press("Escape")
    expect(position).to_have_text(f"줄 {len(lines)}, 열 1")
    expect(page.locator(".tab-close.modified")).to_have_count(0)
    press("Control+w")
    expect(ui.selected).to_have_count(0)
    assert path.read_text(encoding="utf8") == source


def check_priorities(ui):
    # B174. Switch handlers live. No recreation, caret jump or lost undo history.
    page = ui.page
    press = page.keyboard.press
    ui.item("move.md").click()
    page.locator(".preview-body").press("Enter")
    mode = page.locator("#vim-state")
    expect(mode).to_have_text("NORMAL")
    press("j")
    press("l")
    position = page.locator(".statusbar .position")
    expect(position).to_have_text("줄 7, 열 2")
    ui.button("Vim 모드 설정").click()
    ui.field("Vim 모드 사용").uncheck()
    ui.button("적용").click()
    # B179. Only the switch label is visible while Vim is off.
    expect(page.get_by_role("switch", name="Vim 모드 전환")).to_have_text("일반 모드")
    expect(mode).to_have_text("")
    expect(position).to_have_text("줄 7, 열 2")
    press("End")
    page.keyboard.insert_text(" word")
    ui.button("Vim 모드 설정").click()
    ui.field("Vim 모드 사용").check()
    for combo, label in [("Control+w", "Ctrl+W · Vim"), ("Control+f", "Ctrl+F · Vim"),
                         ("Control+Shift+k", "Ctrl+Shift+K · INN")]:
        ui.field("단축키 검색").press(combo)
        ui.button(label).click()
    ui.button("적용").click()
    expect(mode).to_have_text("NORMAL")
    press("i")
    press("End")
    press("Control+w")
    expect(page.locator(".cm-content")).not_to_contain_text(" word")
    press("Escape")
    press("Control+z")
    expect(page.locator(".cm-content")).to_contain_text(" word")
    expect(ui.selected).to_have_attribute("title", "/move.md")
    ex(ui, "q!")
    expect(ui.selected).to_have_count(0)
    ui.choose("Hugo")
    ui.connected("Hugo")
    ui.item("entry.md").click()
    page.locator(".preview-body").press("Enter")
    expect(mode).to_have_text("NORMAL")
    press("Control+f")
    expect(page.locator(".cm-content")).to_be_focused()
    expect(ui.field("찾기")).to_have_count(0)
    press("0")
    press("i")
    page.keyboard.insert_text("Hugo ")
    press("Escape")
    ex(ui, "wq")
    expect(ui.selected).to_have_count(0)


def check_restart(ui):
    # B174. Settings survive a full restart, including a recorded custom chord.
    page = ui.page
    ui.connected("Hugo")
    assert json.loads(page.evaluate("localStorage.getItem('inn-vim')")) == {
        "enabled": True, "keys": {"Ctrl+w": "vim", "Ctrl+f": "vim", "Ctrl+Shift+k": "inn"}}
    # B176. Fast input on the first document must survive cold startup.
    ui.item("entry.md").click()
    page.locator(".preview-body").focus()
    page.keyboard.type(":2")
    page.keyboard.press("Enter")
    expect(page.locator(".statusbar .position")).to_have_text("줄 2, 열 1")
    ui.button("Vim 모드 설정").click()
    expect(ui.field("Vim 모드 사용")).to_be_checked()
    expect(ui.button("Ctrl+W · Vim")).to_have_attribute("aria-pressed", "true")
    ui.button("기본값 복원").click()
    ui.button("적용").click()
    expect(ui.page.locator("#vim-state")).to_have_text("NORMAL")
    page.keyboard.press("Control+f")
    expect(ui.field("찾기")).to_be_focused()
    page.keyboard.press("Escape")
    page.keyboard.press("Control+w")
    expect(ui.selected).to_have_count(0)


def main():
    binary = Path(sys.argv[1]) if len(sys.argv) > 1 else BINARY
    output = Path(sys.argv[2]) if len(sys.argv) > 2 else None
    with test_workspace() as folder, sync_playwright() as pw:
        seed(folder, binary=binary)
        path = folder / "innk/content/move.md"
        path.write_text("---\nid: 80551934-8258-4f10-8a09-436bd8f65e77\ntitle: 키보드로 글 편집하기\n"
                        "visibility: draft\n---\nalpha beta gamma\n기술 블로그의 초안입니다.\n"
                        "second line\nthird line\n", encoding="utf8")
        errors = []
        with editor(pw, folder) as ui:
            ui.page.on("pageerror", lambda error: errors.append(str(error)))
            ui.page.set_viewport_size(dict(width=1050, height=750))
            ui.page.emulate_media(color_scheme="dark")
            ui.connected("innk")
            check_tabs(ui)
            check_vim(ui, path, output)
            check_shortcuts(ui, path, output)
            check_discard_images(ui, folder, path)
            check_pending_save(ui, path)
            check_line_numbers(ui, folder, output)
            check_priorities(ui)
        assert "Hugo Hello Hugo" in (folder / "hugo/content/entry.md").read_text(encoding="utf8")
        with editor(pw, folder) as ui:
            ui.page.on("pageerror", lambda error: errors.append(str(error)))
            check_restart(ui)
        assert not errors, errors
    print("B173–B176 Windows OK - Vim, IME, save conflicts, key priority, persistence, tab close and line jumps")


if __name__ == "__main__":
    main()
