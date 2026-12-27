"""B196/B197. Exercise the real Windows tab strip, disk and Tauri WM_CLOSE."""
import ctypes
import json
from pathlib import Path
import sys

from windows_autosave import open_interval
from windows_dialogs import delay_reply
from windows_vim import ex
from windows_editor import BINARY, editor, expect, seed, sync_playwright, test_workspace


def settings(ui, old, seconds, on_exit, *, previous=False, output=None):
    dialog, field = open_interval(ui, old)
    switch = dialog.get_by_role("checkbox", name="닫을 때 자동 저장")
    expect(switch).to_be_checked(checked=previous)
    expect(dialog.get_by_role("checkbox")).to_have_count(1)
    field.fill(str(seconds))
    switch.set_checked(on_exit)
    if output:
        dialog.screenshot(path=output / "save-settings.png", animations="disabled")
    ui.button("적용").click()
    expect(dialog).to_have_count(0)


def edit(ui, text):
    page = ui.page
    page.locator(".preview-body").press("Enter")
    code = page.locator(".cm-content")
    expect(code).to_be_focused()
    code.press("Control+End")
    page.keyboard.insert_text(text)
    expect(code).to_contain_text(text)


def watch_writes(page):
    page.evaluate("""() => {
        const original = window.fetch.bind(window);
        window.writes = [];
        window.reads = [];
        window.fetch = (resource, init) => {
            const url = new URL(resource instanceof Request ? resource.url : resource, location.href);
            if (url.hostname === 'ipc.localhost') {
                if (url.pathname === '/workspace_save') window.writes.push(JSON.parse(init.body));
                if (url.pathname === '/workspace_read') window.reads.push(JSON.parse(init.body).path);
            }
            return original(resource, init);
        };
    }""")


def edits(ui, folder, output):
    page = ui.page
    ui.connected("innk")
    page.set_viewport_size(dict(width=1160, height=740))
    page.emulate_media(color_scheme="dark")
    code = page.locator(".cm-content")
    unsaved = page.get_by_role("dialog", name="저장하지 않은 변경 사항")
    tab = lambda name: page.locator(f'.tab[title="/{name}"]')
    entry, figure = tab("entry.md"), tab("figure.md")
    modified = page.locator(".tab .tab-close.modified")
    content = folder / "innk/content"
    post, other = content / "entry.md", content / "figure.md"
    initial = post.read_bytes(), other.read_bytes()
    watch_writes(page)
    ui.item("entry.md").click()
    settings(ui, 5, 120, False)
    edit(ui, "첫 번째 초안")
    cursor = page.locator(".statusbar .position").inner_text()
    ui.item("figure.md").click()
    expect(ui.selected).to_have_attribute("title", "/figure.md")
    expect(unsaved).to_have_count(0)
    edit(ui, "두 번째 초안")
    expect(modified).to_have_count(2)
    if output:
        page.mouse.move(2, 2)
        page.screenshot(path=output / "modified-tabs.png", clip=dict(x=0, y=0, width=1160, height=222))
    entry.click()
    expect(code).to_be_focused()
    expect(code).to_contain_text("첫 번째 초안")
    expect(page.locator(".statusbar .position")).to_have_text(cursor)
    code.press("Control+z")
    expect(code).not_to_contain_text("첫 번째 초안")
    expect(modified).to_have_count(1)
    code.press("Control+y")
    expect(code).to_contain_text("첫 번째 초안")
    figure.click()
    expect(code).to_contain_text("두 번째 초안")
    assert page.evaluate("window.reads") == ["entry.md", "figure.md"]
    assert not page.evaluate("window.writes")
    assert initial == (post.read_bytes(), other.read_bytes())

    # Closing a background tab only prompts for its own text. Closing the
    # workspace also includes documents hidden by tools and clean previews.
    entry.get_by_role("button").click()
    expect(unsaved.locator(".target")).to_have_text("/entry.md")
    ui.button("취소").click()
    expect(ui.selected).to_have_attribute("title", "/figure.md")
    ui.button("플러그인").click()
    assert ctypes.windll.user32.PostMessageW(ui.hwnd, 0x10, 0, 0)
    expect(unsaved.locator(".target")).to_contain_text("/entry.md")
    expect(unsaved.locator(".target")).to_contain_text("/figure.md")
    if output:
        unsaved.screenshot(path=output / "close-list.png", animations="disabled")
    ui.button("취소").click()
    ui.button("플러그인 탭 닫기").click()
    ui.choose("Hugo")
    expect(unsaved.locator(".target")).to_contain_text("/entry.md")
    expect(unsaved.locator(".target")).to_contain_text("/figure.md")
    ui.button("취소").click()
    ui.connected("innk")
    expect(modified).to_have_count(2)
    assert not page.evaluate("window.writes")
    print("B196/B197 OK - prompt-free switches, two drafts, cursor and undo, cancel one or all")

    # One timer covers both drafts even while a third (clean) preview is active.
    ui.item("fences.md").click()
    expect(page.locator(".preview-body")).to_be_visible()
    settings(ui, 120, 1, False)
    expect(modified).to_have_count(0, timeout=3800)
    expect(ui.selected).to_have_attribute("title", "/fences.md")
    page.wait_for_timeout(1150)
    calls = page.evaluate("window.writes")
    assert sorted(c["path"] for c in calls) == ["entry.md", "figure.md"]
    assert all(not c["manual"] and len(json.dumps(c["edits"])) < 180 for c in calls)
    assert "첫 번째 초안" in post.read_text(encoding="utf8")
    assert "두 번째 초안" in other.read_text(encoding="utf8")
    assert "두 번째 초안" not in post.read_text(encoding="utf8")
    print("B196 OK - two small revision-checked writes with a clean foreground, no idle writes")

    # A delayed save result must be applied to the owner alone. A later edit
    # to that same tab is based on the acknowledged revision on the next tick.
    delay_reply(page, "workspace_save")
    entry.click()
    expect(code).to_be_focused()
    code.press("Control+End")
    page.keyboard.insert_text(" 지연")
    page.wait_for_function("typeof window.releaseReply === 'function'")
    page.keyboard.insert_text(" 추가")
    figure.click()
    expect(ui.selected).to_have_attribute("title", "/figure.md")
    expect(code).to_contain_text("두 번째 초안")
    page.evaluate("window.releaseReply()")
    expect(modified).to_have_count(0, timeout=4000)
    expect(ui.selected).to_have_attribute("title", "/figure.md")
    expect(code).not_to_contain_text("지연")
    assert "지연 추가" in post.read_text(encoding="utf8")
    calls = page.evaluate("window.writes.slice(-2)")
    assert calls[0]["revision"] != calls[1]["revision"]
    assert [c["path"] for c in calls] == ["entry.md", "entry.md"]
    print("B196 OK - delayed reply, typing during save and non-blocking switch")

    settings(ui, 1, 120, True, output=output)
    code.press("Control+End")
    page.keyboard.insert_text(" 탭 닫기")
    entry.click()
    expect(code).to_contain_text("지연 추가")
    code.press("Control+End")
    page.keyboard.insert_text(" 그대로")
    figure.get_by_role("button").click()
    expect(figure).to_have_count(0)
    expect(unsaved).to_have_count(0)
    expect(modified).to_have_count(1)
    assert "탭 닫기" in other.read_text(encoding="utf8")
    assert "그대로" not in post.read_text(encoding="utf8")
    expect(ui.selected).to_have_attribute("title", "/entry.md")

    # A folder policy requires explicit confirmation even on automatic exit.
    ui.item("notes").click()
    expect(ui.selected).to_have_attribute("title", "/notes/_index.md")
    edit(ui, "범위 확인")
    entry.click()
    tab("notes/_index.md").get_by_role("button").click()
    expect(unsaved).to_contain_text("하위 글")
    ui.button("저장 안 함").click()
    expect(tab("notes/_index.md")).to_have_count(0)
    assert "범위 확인" not in (content / "notes/_index.md").read_text(encoding="utf8")
    expect(modified).to_have_count(1)
    print("B197 OK - one preference, inactive tab close and manual-only policy")

    # A conflict on a background close leaves both text versions available.
    ui.item("figure.md").click()
    edit(ui, "충돌하는 초안")
    other.write_bytes(other.read_bytes() + b"\nexternal-change")
    entry.click()
    figure.get_by_role("button").click()
    expect(figure.locator(".warning")).to_be_visible()
    expect(ui.selected).to_have_attribute("title", "/entry.md")
    figure.click()
    expect(code).to_contain_text("충돌하는 초안")
    expect(ui.button("파일 다시 읽기")).to_be_visible()
    assert "충돌하는 초안" not in other.read_text(encoding="utf8")
    ui.button("파일 다시 읽기").click()
    ui.button("다시 읽기").click()
    expect(page.locator(".preview-body")).to_contain_text("external-change")
    expect(modified).to_have_count(1)
    # No active draft here. The connection change still saves the other tab.
    ui.choose("Hugo")
    ui.connected("Hugo")
    assert "그대로" in post.read_text(encoding="utf8")
    assert "그대로" not in (folder / "hugo/content/entry.md").read_text(encoding="utf8")
    assert json.loads((folder / "INN.local.client.json").read_bytes())["save_on_exit"] is True
    print("B197 OK - conflict leaves inactive tab open, connection change saves hidden edits")


def close_during_save(ui, folder):
    page = ui.page
    ui.connected("innk")
    page.set_viewport_size(dict(width=1020, height=680))
    watch_writes(page)
    code = page.locator(".cm-content")
    ui.item("entry.md").click()
    settings(ui, 5, 1, True)
    delay_reply(page, "workspace_save")
    edit(ui, "write-once")
    page.wait_for_function("typeof window.releaseReply === 'function'")
    code.press("Control+w")
    expect(ui.selected).to_have_attribute("title", "/entry.md")
    page.evaluate("window.releaseReply()")
    expect(page.get_by_role("tab")).to_have_count(0)
    assert len(page.evaluate("window.writes")) == 1
    assert "write-once" in (folder / "innk/content/entry.md").read_text(encoding="utf8")

    # Escape still means "finish editing", not "close a tab".
    ui.item("entry.md").click()
    settings(ui, 1, 120, True, previous=True)
    edit(ui, "discard-escape")
    code.press("Escape")
    ui.button("저장 안 함").click()
    expect(page.locator(".preview-body")).not_to_contain_text("discard-escape")
    edit(ui, "save-on-ctrl-w")
    code.press("Control+w")
    expect(page.get_by_role("tab")).to_have_count(0)
    calls = page.evaluate("window.writes")
    assert len(calls) == 2 and all(not c["manual"] for c in calls)
    saved = (folder / "innk/content/entry.md").read_text(encoding="utf8")
    assert "discard-escape" not in saved and "save-on-ctrl-w" in saved

    # Vim's explicit discard must not flow through the automatic save path.
    ui.item("entry.md").click()
    vim = page.get_by_role("switch", name="Vim 모드 전환")
    vim.click()
    expect(vim).to_be_checked()
    expect(page.locator("#vim-state")).to_have_text("READ")
    page.locator(".preview-body").press("i")
    expect(code).to_be_focused()
    page.keyboard.insert_text("discard-vim")
    code.press("Escape")
    ex(ui, "q!")
    expect(page.get_by_role("tab")).to_have_count(0)
    assert page.evaluate("window.writes") == calls
    assert saved == (folder / "innk/content/entry.md").read_text(encoding="utf8")
    vim.click()
    expect(vim).not_to_be_checked()
    print("B197 OK - Ctrl+W during a write, no double submit, Escape and :q! discard")

    # Scroll and selection belong to the editor, even after switching twice.
    ui.item("fences.md").click()
    settings(ui, 120, 120, False, previous=True)
    edit(ui, "long-text")
    scroller = page.locator(".cm-scroller")
    page.wait_for_function("document.querySelector('.cm-scroller').scrollTop > 300")
    # Restore the reading viewport even when the cursor was at EOF. Let
    # CodeMirror perform its layout before measuring the visible scroll.
    scroller.evaluate("node => node.scrollTop = node.scrollHeight / 2")
    page.wait_for_function("document.querySelector('.cm-line').innerText !== '---'")
    anchor = scroller.evaluate("node => node.scrollTop")
    before = page.locator(".statusbar .position").inner_text()
    ui.button("플러그인").click()
    expect(ui.button("플러그인 탭 닫기")).to_be_visible()
    expect(scroller).not_to_be_visible()
    ui.item("entry.md").click()
    edit(ui, "manual-batch")
    page.locator('.tab[title="/fences.md"]').click()
    expect(code).to_be_focused()
    expect(code).to_contain_text("long-text")
    expect(page.locator(".statusbar .position")).to_have_text(before)
    page.wait_for_function("y => Math.abs(document.querySelector('.cm-scroller').scrollTop - y) < 60", arg=anchor)
    ui.choose("Hugo")
    decision = page.get_by_role("dialog", name="저장하지 않은 변경 사항")
    expect(decision.locator(".target")).to_contain_text("/fences.md")
    expect(decision.locator(".target")).to_contain_text("/entry.md")
    ui.button("저장").click()
    ui.connected("Hugo")
    assert "long-text" in (folder / "innk/content/fences.md").read_text(encoding="utf8")
    assert "manual-batch" in (folder / "innk/content/entry.md").read_text(encoding="utf8")
    calls = page.evaluate("window.writes.slice(2)")
    assert len(calls) == 2 and all(c["manual"] for c in calls)
    print("B196/B197 OK - long editor scroll and cursor, manual save all with one dialog")


def main(binary=BINARY, output=None):
    if output:
        output.mkdir(parents=True, exist_ok=True)
    with test_workspace() as folder, sync_playwright() as pw:
        seed(folder, binary=binary)
        (folder / "innk/content/notes/_index.md").write_text("---\nvisibility: private\n---\n", encoding="utf8")
        server = folder / "innk/config.toml"
        original = server.read_bytes()
        errors = []
        with editor(pw, folder) as ui:
            ui.page.on("pageerror", lambda error: errors.append(str(error)))
            edits(ui, folder, output)
            assert not errors, errors
        assert server.read_bytes() == original

        # Start with a brand new WebView profile, then quit with two edited
        # Hugo tabs. The preference is in the client JSON, not localStorage.
        second = folder / "hugo/content/second.md"
        second.write_text("Second\n", encoding="utf8")
        with editor(pw, folder, profile=folder / "restart") as ui:
            ui.connected("Hugo")
            page = ui.page
            ui.item("entry.md").click()
            settings(ui, 120, 120, True, previous=True)
            edit(ui, "persist-one")
            ui.item("second.md").click()
            edit(ui, "persist-two")
            with page.expect_event("close", timeout=7500):
                assert ctypes.windll.user32.PostMessageW(ui.hwnd, 0x10, 0, 0)
        assert "persist-one" in (folder / "hugo/content/entry.md").read_text(encoding="utf8")
        assert "persist-two" in second.read_text(encoding="utf8")
        assert server.read_bytes() == original
        print("B197 Windows OK - fresh profile, two real Hugo writes on WM_CLOSE, untouched server config")

    with test_workspace() as folder, sync_playwright() as pw:
        seed(folder, binary=binary)
        with editor(pw, folder) as ui:
            ui.page.on("pageerror", lambda error: errors.append(str(error)))
            close_during_save(ui, folder)
            assert not errors, errors


if __name__ == "__main__":
    main(*map(Path, sys.argv[1:]))
