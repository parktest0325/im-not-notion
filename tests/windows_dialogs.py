"""B64–B66. Isolated Windows release checks for caret placement and editor decisions."""
import ctypes
from playwright.sync_api import expect, sync_playwright
from windows_editor import editor, seed, test_workspace


def caret(page):
    # Measure the active selection endpoint before the palette takes focus.
    return page.evaluate("""() => {
        const selection = window.getSelection();
        const range = document.createRange();
        range.setStart(selection.focusNode, selection.focusOffset);
        range.collapse(true);
        const {left, top, bottom} = range.getBoundingClientRect();
        return {left, top, bottom};
    }""")


def fits(dialog):
    assert dialog.evaluate("""node => {
        const r = node.getBoundingClientRect();
        return r.left >= 4 && r.top >= 4 && r.right <= innerWidth - 4 && r.bottom <= innerHeight - 4
            && node.scrollWidth <= node.clientWidth + 1;
    }"""), dialog.bounding_box()


def palette(ui):
    # B64. Native CodeMirror coordinates, selection, keyboard, status bar, scrolled and resized views.
    page = ui.page
    ui.item("edge.md").click()
    page.locator(".preview-body").get_by_text("이 줄의 끝에서 시작").dblclick()
    code = page.locator(".cm-content")
    code.press("End")
    code.press("Shift+ArrowLeft")
    point = caret(page)
    code.press("Control+.")
    dialog = page.get_by_role("dialog", name="이모지와 특수문자")
    find = dialog.get_by_role("combobox")
    expect(find).to_be_focused()
    rect = dialog.bounding_box()
    assert abs(rect["x"] - point["left"]) < 2 and 1 < rect["y"] - point["bottom"] < 10, (point, rect)
    find.fill("배포")
    find.press("Enter")
    expect(code).to_contain_text("이 줄의 끝에서 시🚀")
    code.press("Control+z")
    expect(code).to_contain_text("이 줄의 끝에서 시작")
    code.press("Control+End")
    page.wait_for_function("document.querySelector('.cm-scroller').scrollTop > 1000")
    point = caret(page)
    ui.button("이모지와 특수문자").click()
    expect(find).to_be_focused()
    rect = dialog.bounding_box()
    assert 1 < point["top"] - rect["y"] - rect["height"] < 10 and rect["x"] < point["left"], (point, rect)
    fits(dialog)
    viewport = page.evaluate("({width:innerWidth,height:innerHeight})")
    for width, height in [(490, 344), (350, 390), (800, 500)]:
        page.set_viewport_size({"width": width, "height": height})
        page.evaluate("new Promise(ok => requestAnimationFrame(() => requestAnimationFrame(ok)))")
        fits(dialog)
        expect(find).to_be_focused()
    find.press("Escape")
    expect(code).to_be_focused()
    page.set_viewport_size(viewport)
    page.locator(".cm-scroller").evaluate("sc => sc.scrollTop = 0")
    code.press("Control+.")
    page.wait_for_function("document.querySelector('.cm-scroller').scrollTop > 1000")
    fits(dialog)
    page.mouse.click(15, 15)
    expect(dialog).to_have_count(0)
    expect(code).to_be_focused()
    assert caret(page)["bottom"] <= viewport["height"]
    code.press("Escape")
    # B196. Undo fully restored the original text. No close decision remains.
    expect(page.locator(".preview-body")).to_contain_text("이 줄의 끝에서 시작")
    expect(page.get_by_role("dialog")).to_have_count(0)
    expect(page.locator(".tab .modified")).to_have_count(0)
    print("B64 OK - selected range, below, above, right edge, resize, off-screen caret, outside click, focus")


def delay_reply(page, command):
    # Pause delivery after the real request has completed, without substituting a response.
    page.evaluate("""command => {
        const request = window.fetch.bind(window);
        delete window.releaseReply;
        let resume;
        const barrier = new Promise(resolve => { resume = resolve; });
        window.fetch = async (resource, init) => {
            const url = new URL(resource instanceof Request ? resource.url : resource, location.href);
            const reply = await request(resource, init);
            if (url.hostname === "ipc.localhost" && decodeURIComponent(url.pathname) === "/" + command) {
                window.releaseReply = () => {
                    window.fetch = request;
                    resume();
                };
                await barrier;
            }
            return reply;
        };
    }""", command)


def late_image(ui):
    # B64, B66. An image can move the preview without resizing the scroll container.
    page = ui.page
    # B95. Hold the initial read, which is shared across the mode switch.
    delay_reply(page, "workspace_image")
    ui.item("figure.md").click()
    page.wait_for_function("typeof window.releaseReply === 'function'")
    page.locator(".preview-body").get_by_text("다음 줄", exact=True).dblclick()
    code = page.locator(".cm-content")
    code.press("End")
    code.press("Control+.")
    preview = code.locator(".cm-character-preview")
    dialog = page.get_by_role("dialog", name="이모지와 특수문자")
    expect(preview).to_be_visible()
    before = preview.bounding_box()["y"]
    page.evaluate("window.releaseReply()")
    expect(code.locator(".cm-inline-img").first).to_have_js_property("naturalWidth", 1)
    page.wait_for_function("""() => {
        const glyph = document.querySelector('.cm-character-preview').getBoundingClientRect();
        const popup = document.querySelector('dialog[open]').getBoundingClientRect();
        return Math.abs(popup.top - glyph.bottom - 5) < 2;
    }""")
    assert preview.bounding_box()["y"] > before + 30
    dialog.get_by_role("combobox").press("Escape")
    expect(code).to_be_focused()
    code.press("Escape")
    expect(page.locator(".preview-body")).to_be_visible()
    print("B64, B66 OK - a late attachment moves the palette with the preview")


def loading(ui):
    # B65. Delay a real read reply so a blank editor cannot be mistaken for a loaded article.
    page = ui.page
    delay_reply(page, "workspace_read")
    ui.item("entry.md").click()
    page.wait_for_function("typeof window.releaseReply === 'function'")
    expect(page.get_by_text("글을 불러오는 중…")).to_be_visible()
    expect(page.locator(".preview-body")).to_have_count(0)
    page.evaluate("window.releaseReply()")
    expect(page.locator(".preview-body")).to_contain_text("본문 확인")
    expect(page.get_by_text("글을 불러오는 중…")).to_have_count(0)
    print("B65 OK - read in progress has no empty clickable preview")


def decisions(ui, folder):
    # B65. Neither the 5 s autosave timer nor global accelerators may bypass an open decision.
    page = ui.page
    doc = folder / "innk/content/entry.md"
    original = doc.read_bytes()
    ui.item("entry.md").click()
    page.locator(".preview-body").get_by_text("본문 확인").dblclick()
    code = page.locator(".cm-content")
    code.press("End")
    page.keyboard.insert_text(" 변경")
    code.press("Control+s")
    save = page.get_by_role("dialog", name="글 저장", exact=True)
    expect(save).to_contain_text("/entry.md")
    expect(ui.button("저장")).to_be_focused()
    ui.button("저장").press("Control+s")
    expect(page.locator("dialog[open]")).to_have_count(1)
    page.wait_for_timeout(5400)
    assert doc.read_bytes() == original
    page.keyboard.press("Escape")
    expect(code).to_be_focused()
    expect(code).to_contain_text("본문 확인 변경")
    ui.item("figure.md").click()
    unsaved = page.get_by_role("dialog", name="저장하지 않은 변경 사항")
    expect(ui.selected).to_have_attribute("title", "/figure.md")
    expect(unsaved).to_have_count(0)
    page.locator('.tab[title="/entry.md"]').click()
    expect(code).to_contain_text("본문 확인 변경")
    expect(ui.selected).to_have_attribute("title", "/entry.md")
    ui.button("한글 탭 닫기").click()
    expect(unsaved).to_contain_text("탭")
    ui.button("닫기").click()
    expect(code).to_contain_text("본문 확인 변경")
    # Post WM_CLOSE to the isolated application and cancel its Tauri close request.
    assert ctypes.windll.user32.PostMessageW(ui.hwnd, 0x10, 0, 0)
    expect(unsaved).to_contain_text("/entry.md")
    ui.button("취소").click()
    ui.choose("Hugo")
    expect(unsaved).to_contain_text("/entry.md")
    ui.button("취소").click()
    ui.connected("innk")
    # Switching from settings opens a confirmation above the settings window.
    ui.button("연결 관리").click()
    page.get_by_title("Hugo 연결", exact=True).click()
    expect(unsaved).to_contain_text("/entry.md")
    ui.button("취소").click()
    expect(ui.button("innk 수정")).to_be_visible()
    page.keyboard.press("Escape")
    ui.connected("innk")
    assert doc.read_bytes() == original
    code.press("Control+s")
    ui.button("저장").press("Enter")
    expect(page.locator(".preview-body")).to_contain_text("본문 확인 변경")
    assert "본문 확인 변경" in doc.read_text(encoding="utf8")
    page.locator(".preview-body").get_by_text("본문 확인 변경").dblclick()
    code.press("End")
    page.keyboard.insert_text(" 버릴 내용")
    ui.button("한글 탭 닫기").click()
    ui.button("저장 안 함").click()
    expect(ui.button("한글 탭 닫기")).to_have_count(0)
    assert "버릴 내용" not in doc.read_text(encoding="utf8")
    print("B65 OK - save timer, Enter, Escape, switch, tab close, WM_CLOSE, connection change, discard")


def conflict(ui, folder):
    page = ui.page
    doc = folder / "innk/content/entry.md"
    ui.item("entry.md").click()
    page.locator(".preview-body").get_by_text("본문 확인 변경").dblclick()
    code = page.locator(".cm-content")
    code.press("End")
    page.keyboard.insert_text(" 편집본")
    doc.write_text(doc.read_text(encoding="utf8") + "외부 변경", encoding="utf8")
    ui.item("figure.md").click()
    expect(ui.selected).to_have_attribute("title", "/figure.md")
    ui.button("한글 탭 닫기").click()
    ui.button("저장").click()
    expect(page.locator('.tab[title="/entry.md"] .warning')).to_be_visible()
    page.locator('.tab[title="/entry.md"]').click()
    expect(code).to_contain_text("편집본")
    expect(ui.selected).to_have_attribute("title", "/entry.md")
    expect(ui.button("파일 다시 읽기")).to_be_visible()
    assert "편집본" not in doc.read_text(encoding="utf8")
    ui.button("파일 다시 읽기").click()
    expect(ui.button("취소")).to_be_focused()
    page.keyboard.press("Escape")
    expect(code).to_contain_text("편집본")
    ui.button("파일 다시 읽기").click()
    ui.button("다시 읽기").click()
    expect(page.locator(".preview-body")).to_contain_text("외부 변경")
    print("B65 OK - save failure preserves the source and edits, explicit reload only")


def delete(ui, folder):
    page = ui.page
    doc = folder / "innk/content/entry.md"
    attachment = doc.with_suffix(".assets") / "sample.png"
    for scheme in ("dark", "light"):
        page.emulate_media(color_scheme=scheme)
        ui.item("entry.md").click(button="right")
        ui.button("삭제").click()
        modal = page.get_by_role("dialog", name="글 삭제")
        expect(modal).to_contain_text("/entry.md")
        expect(ui.button("취소")).to_be_focused()
        fits(modal)
        page.keyboard.press("Enter")
        expect(modal).to_have_count(0)
        assert doc.exists() and attachment.exists()
    ui.button("연결 관리").click()
    ui.button("Hugo 삭제").click()
    expect(page.get_by_role("dialog", name="연결 삭제")).to_contain_text("Hugo")
    page.keyboard.press("Escape")
    expect(ui.button("Hugo 수정")).to_be_visible()
    page.keyboard.press("Escape")
    ui.item("entry.md").click(button="right")
    ui.button("삭제").click()
    ui.button("삭제").click()
    expect(ui.item("entry.md")).to_have_count(0)
    assert not doc.exists() and not attachment.exists()
    print("B65 OK - both themes, nested confirmation, safe default, explicit post and attachment removal")


def main():
    with test_workspace() as folder, sync_playwright() as pw:
        seed(folder)
        (folder / "innk/content/edge.md").write_text(
            "---\ntitle: 테스트\n---\n이 줄의 끝에서 시작\n" + "긴 글 위치 확인\n" * 200 + "x" * 66, encoding="utf8")
        with editor(pw, folder) as ui:
            ui.connected("innk")
            ui.page.set_viewport_size({"width": 1120, "height": 710})
            errors = []
            ui.page.on("pageerror", lambda e: errors.append(str(e)))
            palette(ui)
            late_image(ui)
            loading(ui)
            decisions(ui, folder)
            conflict(ui, folder)
            delete(ui, folder)
            assert not errors, errors


if __name__ == "__main__":
    main()
