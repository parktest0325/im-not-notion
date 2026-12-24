"""B171. Compare real WebView2 gutter boxes and code surfaces in a disposable INN site."""
from pathlib import Path
import sys

from playwright.sync_api import expect, sync_playwright
from windows_editor import BINARY, editor, seed, test_workspace


def gutter_boxes(session, numbers):
    # Measure the CSS-generated numbers themselves. The parent rows should move.
    root = session.send("DOM.getDocument")["root"]["nodeId"]
    boxes = []
    for number in numbers:
        node = session.send("DOM.querySelector", {
            "nodeId": root, "selector": f'.preview-body [data-number="{number}"]'
        })["nodeId"]
        row = session.send("DOM.describeNode", {"nodeId": node, "depth": 1})["node"]
        before = next(p for p in row["pseudoElements"] if p["pseudoType"] == "before")
        boxes.append(session.send("DOM.getBoxModel", {
            "backendNodeId": before["backendNodeId"]
        })["model"]["border"])
    return boxes


def first_ink(row):
    return row.evaluate(r"""element => {
        const walker = document.createTreeWalker(element, NodeFilter.SHOW_TEXT);
        for (let node; (node = walker.nextNode());) {
            const at = node.data.search(/\S/);
            if (at < 0) continue;
            const range = document.createRange();
            range.setStart(node, at);
            range.setEnd(node, at + 1);
            return range.getBoundingClientRect().left;
        }
    }""")


def check_square_corners(edges):
    # The preview paints one surface. CodeMirror paints its top and bottom separately.
    radii = edges.evaluate_all("rows => rows.map(r => getComputedStyle(r, '::before').borderRadius)")
    assert radii and all(radius == "0px" for radius in radii), radii


def check(binary=BINARY, output=None):
    with test_workspace() as folder, sync_playwright() as pw:
        seed(folder, binary=binary)
        path = folder / "innk/content/queue.md"
        source = [
            "---", "id: 80551934-8258-4f10-8a09-436bd8f65e77", "title: 요청 순서 유지하기", "---",
            "## 요청 순서 유지하기",
            "여러 글을 동시에 가져와도 결과는 요청한 순서대로 보여 주고 싶다.",
            "글 번호를 배열에 담아 한 번에 요청해 보자.",
            "~~~js", "async function loadPosts(ids) {",
            "\tconst requests = ids.map(id => fetch('/api/posts/' + id));",
            "    return Promise.all(requests);", "}", "~~~",
            "첫 번째 요청이 가장 늦게 끝나도 첫 번째 글은 그대로 맨 앞에 온다.", "",
            "## 응답 확인하기",
            "개발 중에는 요청별로 필요한 응답 정보를 함께 출력한다.",
            "~~~js", "const rows = await loadPosts(ids);",
            "console.table(rows.map(({ url, status, statusText, ok, redirected, type }) => ({ url, status, statusText, ok, redirected, type })));",
            "const ready = rows.every(row => row.ok);", "~~~",
            "응답이 모두 정상이면 다음 단계로 넘어간다.",
            "~~~", "~~~", "~~~txt", "미완성 블록"
        ]
        contents = "\n".join(source).encode("utf8")
        path.write_bytes(contents)
        with editor(pw, folder) as ui:
            ui.connected("innk")
            page = ui.page
            errors = []
            page.on("pageerror", lambda e: errors.append(str(e)))
            page.set_viewport_size({"width": 1230, "height": 860})
            ui.item("queue.md").click()
            preview = page.locator(".preview-body")
            row = lambda n: preview.locator(f'[data-number="{n}"]')
            frame = preview.locator(".preview-code-frame")
            block = preview.locator(".preview-code-block").nth(1)
            expect(frame).to_have_count(4)
            expect(row(9).locator("span").first).to_be_visible()
            page.evaluate("document.fonts.ready")
            indent = first_ink(row(10))
            assert abs(indent - first_ink(row(11))) < 1
            page.mouse.move(0, 0)
            session = page.context.new_cdp_session(page)
            session.send("DOM.enable")
            h = row(7).bounding_box()["height"]
            top = lambda n: row(n).bounding_box()["y"]
            assert top(9) - top(7) == top(14) - top(12) == 1.5 * h
            assert top(24) - top(23) == 1.5 * h and top(26) - top(24) == 2 * h
            assert top(10) - top(9) == h
            assert block.evaluate("e=>e.scrollWidth-e.clientWidth") > 120
            wrap = ui.button("코드 줄 바꿈")

            def shoot(name):
                if output:
                    output.mkdir(exist_ok=True, parents=True)
                    bounds = preview.bounding_box()
                    page.screenshot(path=str(output / f"{name}.png"), animations="disabled", clip={
                        "x": bounds["x"], "y": top(5) - 6, "width": bounds["width"],
                        "height": top(23) - top(5) + h + 12,
                    })

            for scheme, surface in [("light", "rgb(234, 240, 247)"), ("dark", "rgb(41, 47, 55)")]:
                page.emulate_media(color_scheme=scheme)
                page.wait_for_function("""dark => document.documentElement.classList.contains('dark') === dark""",
                                       arg=scheme == "dark")
                assert frame.first.evaluate("e=>getComputedStyle(e,'::before').backgroundColor") == surface
                check_square_corners(frame)
                numbers = gutter_boxes(session, [19, 20, 21])
                first = row(19).bounding_box()["x"]
                assert numbers[0][0] == numbers[1][0] == numbers[2][0] == first
                if scheme == "light":
                    shoot("light")
                for distance in (100, 100000):
                    block.evaluate("(e,x)=>e.scrollLeft=x", distance)
                    assert row(19).bounding_box()["x"] <= first - 99
                    assert gutter_boxes(session, [19, 20, 21]) == numbers
                    assert top(14) - top(12) == 1.5 * h
                if scheme == "dark":
                    shoot("dark")
                wrap.click()
                expect(row(20)).to_have_css("white-space", "pre-wrap")
                assert abs(indent - first_ink(row(10))) < 1
                assert block.evaluate("e=>e.scrollLeft===0 && e.scrollWidth===e.clientWidth")
                assert row(20).bounding_box()["height"] > h
                assert top(21) == top(20) + row(20).bounding_box()["height"]
                wrap.click()
                expect(row(20)).to_have_css("white-space", "pre")
                block.evaluate("e=>e.scrollLeft=0")

            code = page.locator(".cm-content")
            scroller = page.locator(".cm-scroller")
            focused = code.locator(".cm-activeLine")
            row(14).dblclick()
            expect(focused).to_have_text(source[13])
            expect(code.locator(".cm-code-gap")).to_have_count(8)
            check_square_corners(code.locator(".cm-code-gap"))
            assert code.locator(".cm-code-gap").evaluate_all(
                "(rows,h)=>rows.every(r=>r.offsetHeight===h/2)", h)
            first_code = code.locator(".cm-line").filter(has_text="async function")
            expect(first_code).to_have_css("background-color", surface)
            assert abs(indent - first_ink(code.locator(".cm-line").filter(has_text="const requests"))) < 1
            gutter = page.locator(".cm-lineNumbers").get_by_text("19", exact=True)
            expect(gutter).to_be_visible()
            gutter_box = gutter.bounding_box()
            x = first_code.bounding_box()["x"]
            scroller.evaluate("e=>e.scrollLeft=1e5")
            assert first_code.bounding_box()["x"] < x - 100
            assert gutter.bounding_box() == gutter_box
            scroller.evaluate("e=>e.scrollLeft=0")
            wrap.click()
            expect(first_code).to_have_css("white-space", "pre-wrap")
            first_code.click(position={"x": 20, "y": 10})
            expect(focused).to_have_text(source[8])
            expect(ui.page.locator(".statusbar .position")).to_contain_text("줄 9,")
            page.emulate_media(color_scheme="light")
            expect(focused).to_have_css("background-color", "rgb(220, 231, 244)")
            check_square_corners(code.locator(".cm-code-gap"))
            code.press("Escape")
            expect(row(9)).to_be_visible()
            for y, number in [(2, 9), (frame.first.bounding_box()["height"] - 2, 12)]:
                frame.first.dblclick(position={"x": 130, "y": y})
                expect(focused).to_have_text(source[number - 1])
                code.press("Escape")
                expect(row(9)).to_be_visible()
            # The empty and unfinished examples must still be editable.
            for number in [24, 27]:
                row(number).dblclick()
                expect(focused).to_have_text(source[number - 1])
                expect(page.locator(".statusbar .position")).to_have_text(f"줄 {number}, 열 1")
                code.press("Escape")
                expect(row(number)).to_be_visible()
            assert not errors, errors
        assert path.read_bytes() == contents
    print("B171 OK - light/dark, square corners, half-line spacing, fixed preview/editor numbers, wrap and source")


if __name__ == "__main__":
    check(*(Path(arg).resolve() for arg in sys.argv[1:]))
