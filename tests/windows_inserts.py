"""B58–B60, B66. Exercise the release WebView2 editor on disposable Hugo and innk sites."""
import base64

from playwright.sync_api import expect, sync_playwright

from windows_editor import editor, seed, test_workspace


def paste_image(page, path):
    # A real File object, passed through the same paste handler as the clipboard.
    data = base64.b64encode(path.read_bytes()).decode()
    page.locator(".cm-content").evaluate("""(node, data) => {
        const transfer = new DataTransfer();
        const bytes = Uint8Array.from(atob(data), c => c.charCodeAt(0));
        transfer.items.add(new File([bytes], "paste.png", {type: "image/png"}));
        node.dispatchEvent(new ClipboardEvent("paste", {clipboardData: transfer, bubbles: true}));
    }""", data)


def save(ui):
    ui.page.locator(".cm-content").press("Control+s")
    ui.button("저장").click()
    expect(ui.page.locator(".preview-body")).to_be_visible()


def check_image_tools(ui, folder):
    # B59. Both modes, repeated sources, invalid input, cancel and one-step undo.
    page = ui.page
    ui.item("figure.md").click()
    preview = page.locator(".preview-body")
    code = page.locator(".cm-content")
    tools = page.get_by_role("dialog", name="이미지 편집")
    image = preview.locator(".preview-img").first
    path = folder / "innk/content/figure.md"
    original = path.read_text(encoding="utf8")
    assets = path.with_suffix(".assets")
    sample = assets / "box.png"
    expect(image).to_have_css("width", "72px")
    # B59. A plain click never opens properties in either mode.
    image.click()
    expect(tools).to_have_count(0)
    image.dblclick()
    images = code.locator(".cm-inline-img")
    images.first.click()
    expect(tools).to_have_count(0)
    actions = code.get_by_role("button", name="이미지 속성 편집")
    images.first.hover()
    expect(code.locator(".cm-img-tools").first).to_have_css("opacity", "1")
    code.locator(".cm-img-code-btn").first.click()
    expect(code.locator(".cm-img-code-text")).to_have_count(1)
    code.press("Control+Home")
    images.first.hover()
    actions.first.click()
    expect(ui.field("너비")).to_have_value("72")
    ui.field("대체 문구").fill("discard")
    tools.locator("input[type=file]").set_input_files(sample)
    page.keyboard.press("Escape")
    expect(tools).to_have_count(0)
    expect(code).to_be_focused()
    assert list(assets.iterdir()) == [sample]
    assert path.read_text(encoding="utf8") == original

    images.first.hover()
    actions.first.click()
    ui.field("대체 문구").fill("그림 [1]")
    ui.field("설명").fill('요청 "응답"')
    ui.button("오른쪽 정렬").click()
    ui.button("50%").click()
    ui.field("최대 너비").fill("101")
    expect(ui.button("적용")).to_be_disabled()
    expect(tools.get_by_role("alert")).to_contain_text("1~100")
    ui.field("최대 너비").fill("60")
    ui.button("적용").click()
    expect(code).to_be_focused()
    images = code.locator(".cm-inline-img")
    changed = r'![그림 \[1\]](figure.assets/box.png "요청 \"응답\""){width=72px max-width=60% align=right}'
    expect(images.first).to_have_attribute("data-raw", changed)
    expect(code.locator('.cm-line[data-align="right"]')).to_have_css("text-align", "right")
    expect(images.last).to_have_css("width", "24px")
    images.last.hover()
    actions.last.click()
    expect(ui.field("대체 문구")).to_have_value("작은 그림")
    ui.button("본문에서 제거").click()
    expect(images).to_have_count(1)
    code.press("Control+z")
    expect(images).to_have_count(2)
    expect(images.first).to_have_attribute("data-raw", changed)
    images.last.hover()
    actions.last.click()
    upload = tools.locator("input[type=file]")
    upload.set_input_files({"name": "broken.png", "mimeType": "image/png", "buffer": b"not an image"})
    ui.button("적용").click()
    expect(tools.get_by_role("alert")).to_be_visible()
    assert list(assets.iterdir()) == [sample]
    upload.set_input_files(sample)
    ui.button("적용").click()
    expect(tools).to_have_count(0)
    expect(images.last).to_have_js_property("naturalWidth", 1)
    new_file, = [asset for asset in assets.iterdir() if asset != sample]
    assert new_file.read_bytes() == sample.read_bytes()
    replaced = f"![작은 그림](figure.assets/{new_file.name}){{width=24px}}"
    expect(images.last).to_have_attribute("data-raw", replaced)
    save(ui)
    expected = original.replace("![사각형](figure.assets/box.png){width=72}", changed)
    expected = expected.replace("![작은 그림](figure.assets/box.png){width=24px}", replaced)
    assert path.read_text(encoding="utf8") == expected
    expect(image).to_have_attribute("title", '요청 "응답"')
    print("B59 innk OK - widths, description, one occurrence, replace, remove, cancel, undo, rejected file")


def check_hugo(ui, folder):
    # B58, B59. Paste and edit the same type of image using the Hugo layout.
    ui.choose("Hugo")
    ui.connected("Hugo")
    page = ui.page
    ui.item("entry.md").click()
    page.locator(".preview-body").get_by_text("Hello Hugo").dblclick()
    code = page.locator(".cm-content")
    code.press("Control+End")
    code.press("Enter")
    sample = folder / "innk/content/figure.assets/box.png"
    paste_image(page, sample)
    image = code.locator(".cm-inline-img")
    expect(image).to_have_js_property("naturalWidth", 1)
    file, = (folder / "hugo/static/entry.md").iterdir()
    assert file.read_bytes() == sample.read_bytes()
    expect(image).to_have_attribute("data-raw", f"![](/entry.md/{file.name})")
    # A one-pixel image stays accessible via keyboard.
    code.get_by_role("button", name="이미지 속성 편집").press("Enter")
    ui.field("대체 문구").fill("경로")
    ui.button("가운데 정렬").click()
    ui.field("최대 너비 단위").select_option("%")
    ui.field("최대 너비").fill("60")
    ui.button("적용").click()
    raw = f"![경로](/entry.md/{file.name}#center-w60)"
    expect(image).to_have_attribute("data-raw", raw)
    code.press("Control+End")
    code.press("Enter")
    page.keyboard.type(":rocket:")
    expect(code).to_contain_text("🚀")
    save(ui)
    assert (folder / "hugo/content/entry.md").read_text(encoding="utf8").endswith(raw + "\n🚀")
    ui.drag("entry.md", "notes")
    expect(ui.selected).to_have_attribute("title", "/notes/entry.md")
    updated = raw.replace("/entry.md/", "/notes/entry.md/")
    assert updated in (folder / "hugo/content/notes/entry.md").read_text(encoding="utf8")
    assert (folder / "hugo/static/notes/entry.md" / file.name).read_bytes() == file.read_bytes()
    expect(page.locator(".preview-img")).to_have_js_property("naturalWidth", 1)
    print("B58, B59 Hugo OK - paste, edit, save, move, relink and preview")


def check_preview(ui, folder):
    # B66. Preview in the middle of an actual line without recording a selection or edit.
    page = ui.page
    path = folder / "innk/content/entry.md"
    original = path.read_bytes()
    ui.item("entry.md").click()
    page.locator(".preview-body").get_by_text("본문 확인").dblclick()
    code = page.locator(".cm-content")
    preview = code.locator(".cm-character-preview[data-main]")
    dialog = page.get_by_role("dialog", name="이모지와 특수문자")
    search = dialog.get_by_role("combobox")
    line = code.locator(".cm-line").filter(has_text="본문")
    for key in ("Home", "ArrowRight", "ArrowRight", "Control+."):
        code.press(key)
    expect(ui.button("전체")).to_have_attribute("aria-pressed", "true")
    full_height = dialog.bounding_box()["height"]
    expect(line).to_have_text("본문✅ 확인")
    assert preview.evaluate("""el => {
        const style = getComputedStyle(el);
        return style.backgroundColor !== 'rgba(0, 0, 0, 0)' && style.outlineWidth !== '0px';
    }""")
    search.press("ArrowRight")
    expect(line).to_have_text("본문❌ 확인")
    dialog.locator("#char-bulb").hover()
    expect(line).to_have_text("본문💡 확인")
    search.fill("배포")
    expect(line).to_have_text("본문🚀 확인")
    assert dialog.bounding_box()["height"] < full_height
    search.fill("no-match-1234")
    expect(preview).to_have_count(0)
    expect(line).to_have_text("본문 확인")
    search.fill("")
    expect(line).to_have_text("본문✅ 확인")
    expect(page.locator(".statusbar .saved")).to_contain_text("저장됨")
    search.press("Escape")
    expect(code).to_be_focused()
    expect(line).to_have_text("본문 확인")
    assert path.read_bytes() == original
    assert not page.evaluate("localStorage.getItem('inn.characters.v1')")
    # An autosave with a real pending change must save that change alone.
    page.keyboard.insert_text("에")
    for key in ("Shift+ArrowRight", "Shift+ArrowRight", "Shift+ArrowRight", "Control+."):
        code.press(key)
    search.fill("rocket")
    expect(line).to_have_text("본문에🚀")
    expect(page.locator(".statusbar .saved")).to_contain_text("저장됨", timeout=9000)
    saved = path.read_text(encoding="utf8")
    assert "본문에 확인" in saved and "🚀" not in saved
    page.mouse.click(15, 15)
    expect(preview).to_have_count(0)
    expect(line).to_have_text("본문에 확인")
    assert page.evaluate("getSelection().toString()") == " 확인"
    code.press("Control+z")
    expect(line).to_have_text("본문 확인")
    save(ui)
    print("B66 OK - keyboard, hover, search, clear, cancel, forward selection, autosave and undo")


def check_characters(ui, folder):
    # B60. Check both ways into the palette, keyboard navigation, IME text and literal code.
    page = ui.page
    path = folder / "innk/content/entry.md"
    ui.item("entry.md").click()
    page.locator(".preview-body").get_by_text("본문 확인").dblclick()
    code = page.locator(".cm-content")
    dialog = page.get_by_role("dialog", name="이모지와 특수문자")
    prompt = page.get_by_role("combobox", name="이모지와 특수문자 검색")
    results = dialog.get_by_role("option")
    code.press("Control+End")
    code.press("Control+.")
    expect(prompt).to_be_focused()
    prompt.fill("배포")
    expect(results.first).to_contain_text("🚀")
    ui.button("즐겨찾기 추가").click()
    prompt.press("Enter")
    expect(code).to_be_focused()
    expect(code).to_contain_text("🚀")
    ui.button("이모지와 특수문자").click()
    expect(ui.button("즐겨찾기")).to_have_attribute("aria-pressed", "true")
    expect(code.locator(".cm-character-preview")).to_have_text("🚀")
    ui.button("최근").click()
    expect(results.first).to_contain_text("🚀")
    ui.button("트리").click()
    prompt.press("ArrowRight")
    prompt.press("Enter")
    expect(code).to_contain_text("🚀└─")
    code.press("Control+z")
    expect(code).not_to_contain_text("└─")
    code.press("Control+.")
    prompt.fill("no-match-1234")
    expect(dialog.get_by_role("status")).to_contain_text("없습니다")
    prompt.press("Escape")
    expect(code).to_be_focused()

    tooltip = page.locator(".cm-tooltip-autocomplete")
    page.keyboard.type(" :roc")
    expect(tooltip).to_contain_text(":rocket:")
    code.press("Enter")
    expect(code).to_contain_text("🚀 🚀")
    page.keyboard.type(" :rocket:")
    expect(code).to_contain_text("🚀 🚀 🚀")
    page.keyboard.type(" :bul")
    expect(tooltip).to_be_visible()
    code.press("Escape")
    expect(tooltip).to_have_count(0)
    expect(code).to_be_visible()
    page.keyboard.type(" ` :rocket:`")
    code.press("Enter")
    page.keyboard.type("~~~md")
    code.press("Enter")
    page.keyboard.type(":rocket")
    page.wait_for_timeout(100)
    expect(tooltip).to_have_count(0)
    page.keyboard.type(":")
    code.press("Control+.")
    prompt.fill("tree_last")
    prompt.press("Enter")
    code.press("Enter")
    page.keyboard.type("~~~")
    code.press("Enter")
    # A paste never performs shortcode expansion, even if it matches exactly.
    code.evaluate("""node => {
        const data = new DataTransfer();
        data.setData("text/plain", ":rocket:");
        node.dispatchEvent(new ClipboardEvent("paste", {clipboardData: data, bubbles: true}));
    }""")
    expect(code).to_contain_text(":rocket:")
    save(ui)
    text = path.read_text(encoding="utf8")
    assert text.endswith("🚀 🚀 🚀 :bul ` :rocket:`\n~~~md\n:rocket:└─\n~~~\n:rocket:"), repr(text)
    print("B60 OK - palette, recent, shortcuts, code exclusions, undo, paste, Escape and real Unicode")


def check_favorites(ui):
    ui.item("entry.md").click()
    ui.page.locator(".preview-body").get_by_text("본문 확인").dblclick()
    ui.button("이모지와 특수문자").click()
    expect(ui.button("즐겨찾기")).to_have_attribute("aria-pressed", "true")
    expect(ui.page.get_by_role("option").first).to_contain_text("🚀")
    ui.button("즐겨찾기 해제").click()
    expect(ui.page.get_by_role("option")).to_have_count(0)
    ui.page.keyboard.press("Escape")
    code = ui.page.locator(".cm-content")
    code.press("Control+.")
    expect(ui.button("최근")).to_have_attribute("aria-pressed", "true")
    expect(ui.page.get_by_role("option").first).to_contain_text("└─")
    expect(code.locator(".cm-character-preview")).to_have_text("└─")
    search = ui.page.get_by_role("dialog", name="이모지와 특수문자").get_by_role("combobox")
    search.fill("bulb")
    expect(code.locator(".cm-character-preview")).to_have_text("💡")
    search.fill("")
    expect(ui.button("최근")).to_have_attribute("aria-pressed", "true")
    search.press("Escape")
    print("B60, B66 OK - favorites persist, recent fallback and global search after restart")


def main():
    with test_workspace() as folder, sync_playwright() as pw:
        seed(folder)
        with editor(pw, folder) as ui:
            ui.connected("innk")
            check_image_tools(ui, folder)
            check_preview(ui, folder)
            check_characters(ui, folder)
        with editor(pw, folder) as ui:
            ui.connected("innk")
            check_favorites(ui)
            check_hugo(ui, folder)


if __name__ == "__main__":
    main()
