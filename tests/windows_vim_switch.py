"""B179. Toggle Vim and inspect the real status bar in a disposable INN profile.

python tests/windows_vim_switch.py [path-to-im_not_notion.exe] [screenshot-directory]
"""
import json
from pathlib import Path
import sys

from playwright.sync_api import expect, sync_playwright
from windows_editor import BINARY, editor, seed, test_workspace
from windows_vim import capture, ex


def switch(page):
    return page.get_by_role("switch", name="Vim 모드 전환", exact=True)


def state(page, enabled, mode=""):
    button = switch(page)
    expect(button).to_have_attribute("aria-checked", str(enabled).lower())
    expect(button).to_have_attribute("aria-busy", "false")
    expect(button.locator(".vim-label")).to_have_text("VIM" if enabled else "일반 모드")
    current = button.locator("#vim-state")
    expect(current).to_have_text(mode)
    if mode:
        expect(current).to_be_visible()
    else:
        expect(current).to_be_hidden()


def stored(page):
    return json.loads(page.evaluate("localStorage.getItem('inn-vim')"))


def keyboard_and_settings(ui):
    page = ui.page
    button = switch(page)
    state(page, False)
    assert not page.evaluate("performance.getEntriesByType('resource').some(r=>r.name.includes('vimEditor-'))")
    button.focus()
    button.press("Space")
    state(page, True)
    expect(button).to_be_focused()
    button.press("Enter")
    state(page, False)
    ui.button("Vim 모드 설정").click()
    ui.field("Vim 모드 사용").check()
    ui.button("취소").click()
    state(page, False)
    ui.button("Vim 모드 설정").click()
    ui.field("Vim 모드 사용").check()
    ui.field("단축키 검색").press("Control+f")
    ui.button("Ctrl+F · Vim").click()
    ui.button("적용").click()
    state(page, True)
    button.click()
    state(page, False)
    assert stored(page) == {"enabled": False, "keys": {"Ctrl+f": "vim"}}


def check_layout(ui, expected):
    page = ui.page
    bar = page.locator(".statusbar")
    state(page, True, expected)
    assert bar.evaluate("""bar => {
        const box = bar.getBoundingClientRect()
        const items = bar.querySelectorAll('button, #vim-state, .position, .saved')
        return box.height === 23 && bar.scrollWidth <= bar.clientWidth &&
          [...items].every(item => {
            const r = item.getBoundingClientRect()
            return r.left >= box.left && r.right <= box.right && r.height > 0 &&
              item.scrollWidth <= item.clientWidth
          })
    }"""), (expected, page.viewport_size, bar.inner_text())
    if page.viewport_size["width"] <= 550:
        expect(bar.locator(".save-label")).to_be_hidden()
        assert bar.locator(".saved").get_attribute("title")
    else:
        expect(bar.locator(".save-label")).to_be_visible()


def check_document(ui, path, output):
    page = ui.page
    button = switch(page)
    press = page.keyboard.press
    position = page.locator(".statusbar .position")
    preview = page.locator(".preview-body")
    content = page.locator(".cm-content")
    ui.item(path.name).click()
    expect(preview).to_be_visible()
    before = path.read_bytes(), path.stat().st_mtime_ns
    state(page, False)
    button.click()
    state(page, True, "READ")
    expect(preview).to_be_focused()
    expect(page.locator("dialog[open]")).to_have_count(0)
    press("j")
    press("l")
    expect(position).to_have_text("줄 7, 열 2")
    press("Shift+v")
    state(page, True, "VISUAL LINE")
    button.locator("#vim-state").click()
    state(page, False)
    expect(preview).to_be_focused()
    expect(position).to_have_count(0)
    expect(page.locator("[data-vim-selected], [data-vim-cursor]")).to_have_count(0)
    button.click()
    state(page, True, "READ")
    expect(position).to_have_text("줄 7, 열 2")
    assert (path.read_bytes(), path.stat().st_mtime_ns) == before

    press("i")
    state(page, True, "INSERT")
    expect(content).to_be_focused()
    capture(page, output, "switch")
    page.keyboard.insert_text("초안")
    expect(content).to_contain_text("기초안술")
    caret = position.inner_text()
    button.click()
    state(page, False)
    expect(content).to_be_focused()
    expect(position).to_have_text(caret)
    expect(content).to_contain_text("기초안술")
    button.click()
    state(page, True, "NORMAL")
    expect(content).to_be_focused()
    expect(position).to_have_text(caret)
    press("u")
    expect(content).to_contain_text("기술")
    expect(content).not_to_contain_text("기초안술")
    assert stored(page) == {"enabled": True, "keys": {"Ctrl+f": "vim"}}

    for key, mode in ((":", "COMMAND"), ("/", "SEARCH")):
        press(key)
        state(page, True, mode)
        page.keyboard.insert_text("q!")
        button.click()
        state(page, False)
        expect(page.locator(".cm-vim-panel")).to_have_count(0)
        expect(content).to_be_focused()
        expect(content).not_to_contain_text("q!")
        button.click()
        state(page, True, "NORMAL")

    press("Control+v")
    press("ArrowDown")
    for theme in ("light", "dark"):
        page.emulate_media(color_scheme=theme, reduced_motion="reduce")
        expect(page.locator("html")).to_have_css("color-scheme", theme)
        for width in (1050, 490, 380, 320):
            page.set_viewport_size(dict(width=width, height=640))
            check_layout(ui, "VISUAL BLOCK")
        color = button.locator(".vim-label").evaluate("el => getComputedStyle(el).backgroundColor")
        red, green, blue = map(int, color.removeprefix("rgb(").removesuffix(")").split(","))
        assert blue > green > red, color
    page.set_viewport_size(dict(width=1050, height=750))
    press("Escape")
    ex(ui, "w")
    state(page, True, "READ")
    assert path.read_bytes() == before[0]


def check_storage_failure(ui):
    page = ui.page
    previous = stored(page)
    page.evaluate("""() => {
        const save = Storage.prototype.setItem
        window.restoreStorage = () => { Storage.prototype.setItem = save }
        Storage.prototype.setItem = function(key, value) {
            if (key === 'inn-vim') throw new DOMException('unavailable', 'QuotaExceededError')
            return save.call(this, key, value)
        }
    }""")
    try:
        switch(page).click()
        expect(page.locator(".toast-error")).to_contain_text("이전 설정을 유지")
        state(page, True, "READ")
        assert stored(page) == previous
    finally:
        page.evaluate("window.restoreStorage()")
    switch(page).click()
    state(page, False)
    switch(page).click()
    state(page, True, "READ")


def main():
    binary = Path(sys.argv[1]) if len(sys.argv) > 1 else BINARY
    output = Path(sys.argv[2]) if len(sys.argv) > 2 else None
    with test_workspace() as folder, sync_playwright() as pw:
        seed(folder, binary=binary)
        path = folder / "innk/content/notes.md"
        path.write_text("---\nid: 8f4df89f-d85a-49e4-8027-c57bd981d9aa\ntitle: 검색 속도 개선\n"
                        "visibility: draft\n---\n# 제목 검색을 더 빠르게 만들기\n"
                        "기술 블로그의 글이 늘면서 제목 검색이 느려졌다.\n\n"
                        "## 인덱스 갱신\n\n~~~ts\nconst updated = posts.filter(post => post.changed)\n~~~\n",
                        encoding="utf8")
        errors = []
        with editor(pw, folder) as ui:
            page = ui.page
            page.on("pageerror", lambda error: errors.append(str(error)))
            page.set_viewport_size(dict(width=1050, height=750))
            page.emulate_media(color_scheme="dark")
            ui.connected("innk")
            keyboard_and_settings(ui)
            check_document(ui, path, output)
            check_storage_failure(ui)
            ui.button("플러그인").click()
            state(page, True)
            ui.button("플러그인 탭 닫기").click()
            state(page, True, "READ")
            ui.choose("Hugo")
            ui.connected("Hugo")
            state(page, True)
            ui.item("entry.md").click()
            state(page, True, "READ")
        with editor(pw, folder) as ui:
            ui.connected("Hugo")
            state(ui.page, True)
            assert stored(ui.page) == {"enabled": True, "keys": {"Ctrl+f": "vim"}}
        assert not errors, errors
    print("B179 Windows OK - switch, focus, mode, undo, key priority, storage, layouts, tool tabs and restart")


if __name__ == "__main__":
    main()
