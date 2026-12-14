"""CMS-27 / B61. Exercise the Windows WebView2 editor on disposable, local files."""
from playwright.sync_api import expect, sync_playwright
from windows_editor import editor, seed, test_workspace


def setup(folder):
    seed(folder)
    root = folder / "innk/content"
    # An actual attachment, then long wrapped text, including a horizontally scrolling code row.
    body = (root / "figure.md").read_text(encoding="utf-8")
    body += "\n## 도입\n\n~~~js\nconst text = '" + "width" * 60 + "';\n~~~\n"
    body += "".join(f"\n## Chapter {n}\n\n" + "긴 본문 들여쓰기와 Rust " * 12 + "\n" for n in range(32))
    (root / "figure.md").write_text(body, encoding="utf-8")
    return body


def wait_for_position(page, percent):
    page.wait_for_function("""pct => {
        const pane = document.querySelector('.cm-scroller') || document.querySelector('.content-root');
        const bar = document.querySelector('.minimap');
        const max = pane.scrollHeight - pane.clientHeight;
        return max > 0 && Math.abs(pane.scrollTop * 100 / max - pct) <= 1
            && Math.abs(Number(bar.getAttribute('aria-valuenow')) - pct) <= 1;
    }""", arg=percent, timeout=4000)


def check_navigation(ui):
    page = ui.page
    bar = page.get_by_role("scrollbar", name="본문 미니맵")
    ui.item("entry.md").click()
    expect(bar).to_have_attribute("aria-disabled", "true")
    expect(bar.locator(".viewport")).to_have_count(0)
    ui.item("fences.md").click()
    wait_for_position(page, 0)
    # The map reaches the last rows, including text far beyond CM's virtual viewport.
    page.evaluate("""() => {
        window.ink = () => {
            const c = document.querySelector(".minimap canvas");
            const {data} = c.getContext("2d").getImageData(0,0,c.width,c.height);
            const ink = [0,0,0,0];
            for (let i=3; i<data.length; i+=4) if (data[i]) ink[Math.floor(i*4/data.length)]++;
            return ink;
        };
    }""")
    page.wait_for_function("ink().every(n=>n>50)", timeout=4000)
    box = bar.bounding_box()
    assert box["width"] >= 68
    bar.click(position={"x": 10, "y": box["height"] / 2})
    wait_for_position(page, 50)
    page.mouse.wheel(0, 500)
    page.wait_for_function("Number(document.querySelector('.minimap').ariaValueNow)>50", timeout=4000)
    # Keep the grabbed point, then drag outside the track. Pointer capture must survive.
    grip = bar.locator(".viewport").bounding_box()
    page.mouse.move(grip["x"] + 6, grip["y"] + 3)
    page.mouse.down()
    page.mouse.move(grip["x"] - 120, box["y"] + box["height"] - 1, steps=6)
    page.mouse.up()
    wait_for_position(page, 100)
    expect(page.locator('.preview-body [data-number]').last).to_be_in_viewport()
    bar.press("Home")
    wait_for_position(page, 0)
    bar.press("PageDown")
    page.wait_for_function("document.querySelector('.content-root').scrollTop>100")
    bar.press("End")
    wait_for_position(page, 100)
    page.locator(".content-root").evaluate("e => e.scrollTop=0")
    wait_for_position(page, 0)
    page.locator('.preview-body [data-number="6"]').dblclick()
    code = page.locator(".cm-content")
    expect(code).to_be_focused()
    assert page.locator(".cm-line").count() < 240
    page.wait_for_function("ink().every(n=>n>50)", timeout=4000)
    page.keyboard.press("Shift+End")
    original = page.evaluate("window.getSelection().toString()")
    assert original
    bar.click(position={"x": 13, "y": 225})
    expect(code).to_be_focused()
    assert page.evaluate("window.getSelection().toString()") == original
    bar.click(position={"x": 9, "y": box["height"] - 2})
    wait_for_position(page, 100)
    expect(page.get_by_text("sample 239", exact=False).last).to_be_in_viewport()
    page.keyboard.press("Escape")
    expect(page.locator(".preview-body")).to_be_visible()
    wait_for_position(page, 100)
    print("B61 navigation, wheel, drag, keyboard, virtual lines, selection and mode handoff OK")


def check_layout(ui):
    page = ui.page
    bar = page.locator(".minimap")
    ui.item("figure.md").click()
    expect(page.locator(".preview-img").first).to_have_js_property("naturalWidth", 1)
    wait_for_position(page, 0)
    page.wait_for_function("ink()[0] > 200")
    canvas = bar.locator("canvas")
    before = canvas.evaluate("e=>e.toDataURL()")
    page.emulate_media(color_scheme="dark")
    page.wait_for_function("s=>document.querySelector('.minimap canvas').toDataURL()!==s", arg=before)
    row = page.locator(".preview-body [data-number='6']")
    root = page.locator(".content-root")
    long_code = page.locator(".preview-code-block").first
    assert long_code.evaluate("e=>e.scrollWidth>e.clientWidth")
    height = root.evaluate("e=>e.scrollHeight")
    ui.button("코드 줄 바꿈").click()
    page.wait_for_function("h=>document.querySelector('.content-root').scrollHeight>h", arg=height)
    row.dblclick()
    code = page.locator(".cm-content")
    expect(code).to_be_focused()
    scroller = page.locator(".cm-scroller")
    expect(scroller.locator(".cm-inline-img").first).to_be_visible()
    before = canvas.evaluate("e=>e.toDataURL()")
    page.keyboard.insert_text("신규 본문\n" * 16)
    page.wait_for_function("s=>document.querySelector('.minimap canvas').toDataURL()!==s", arg=before)
    page.keyboard.press("Control+z")
    expect(code).not_to_contain_text("신규 본문")
    page.set_viewport_size({"width": 500, "height": 600})
    expect(bar).to_be_hidden()
    assert scroller.evaluate("e=>e.offsetWidth>e.clientWidth")
    page.set_viewport_size({"width": 1150, "height": 720})
    expect(bar).to_be_visible()
    page.wait_for_function("""()=> {
        const el = document.querySelector('.cm-scroller');
        return el.offsetWidth===el.clientWidth;
    }""")
    ui.button("글 속성").click()
    expect(page.locator(".inspector")).to_be_visible()
    assert bar.bounding_box()["x"] < page.locator(".inspector").bounding_box()["x"]
    ui.button("글 속성").click()
    print("B61 image, theme, wrapping, typing, undo, native fallback and property panel OK")


def main():
    with test_workspace() as folder, sync_playwright() as pw:
        original = setup(folder)
        with editor(pw, folder) as ui:
            errors = []
            ui.page.on("pageerror", lambda e: errors.append(str(e)))
            ui.page.set_viewport_size({"width": 1230, "height": 788})
            ui.page.emulate_media(color_scheme="light")
            ui.connected("innk")
            check_navigation(ui)
            check_layout(ui)
            assert not errors, errors
        assert (folder / "innk/content/figure.md").read_text(encoding="utf-8") == original


if __name__ == "__main__":
    main()
