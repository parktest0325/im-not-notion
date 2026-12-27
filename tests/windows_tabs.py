"""B185. Exercise actual INN tabs in a disposable WebView2 profile, on local files and a loopback SFTP server.

python tests/windows_tabs.py [path-to-im_not_notion.exe] [screenshot-directory]
"""
from pathlib import Path
import shutil
import sys
import uuid

from playwright.sync_api import expect, sync_playwright

from loopback_sftp import fixture
from windows_dialogs import delay_reply
from windows_editor import BINARY, editor, seed, test_workspace
from windows_vim_reader import reading


def add_posts(folder):
    content = folder / "innk/content"
    for section in ["Backend", "Frontend", "Network"]:
        directory = content / section
        directory.mkdir()
        text = f"---\nid: {uuid.uuid4()}\ntitle: 비동기 요청 처리\nvisibility: draft\n---\n"
        text += f"# {section}\n\n"
        if section == "Frontend":
            text += (
                "## 늦게 도착한 검색 결과 처리하기\n\n"
                "검색어를 빠르게 바꾸면 첫 번째 요청이 나중에 도착할 수 있다. "
                "마지막으로 보낸 요청의 결과만 화면에 표시한다.\n\n"
                "```js\nlet latest = 0;\n\nasync function search(query) {\n"
                "  const id = ++latest;\n  const items = await findPosts(query);\n"
                "  if (id === latest) render(items);\n}\n```\n\n"
                "## 응답 시간 비교\n\n"
            )
        for i in range(1, 101):
            text += f"실험 {i}   {section}의 요청과 응답 시간을 기록한다. " + "서버에서 기다린 시간을 포함한다. " * 2 + "\n"
            if i == 18:
                text += "```js\nconst result = await fetch(url);\n```\n"
        (directory / "intro.md").write_text(text, encoding="utf8")
    (folder / "hugo/content/toml.md").write_text("+++\ntitle = '문서 제목'\n+++\n본문", encoding="utf8")
    return content


def tab(page, path):
    return page.locator(f'.tab[title="/{path}"]')


def position(page):
    return page.locator("#inn-document").evaluate("""pane => {
        const start = pane.getBoundingClientRect().top;
        const row = [...pane.querySelectorAll('[data-number]')].find(e => e.getBoundingClientRect().bottom > start);
        return [Number(row.dataset.number), row.getBoundingClientRect().top - start, pane.scrollTop];
    }""")


def go(ui, path, *, tree=False):
    page = ui.page
    (ui.item(path) if tree else tab(page, path)).click()
    expect(ui.selected).to_have_attribute("title", "/" + path)
    expect(page.locator(".preview-body")).to_be_visible()


def check(ui, content, output):
    page = ui.page
    ui.connected("innk")
    pane = page.locator("#inn-document")
    preview = pane.locator(".preview-body")
    first, second = "Backend/intro.md", "Frontend/intro.md"
    page.evaluate("""() => {
        const original = window.fetch;
        window.reads = [];
        window.fetch = (resource, init) => {
            const url = new URL(resource instanceof Request ? resource.url : resource, location.href);
            if (url.hostname === 'ipc.localhost' && url.pathname === '/workspace_read')
                window.reads.push(JSON.parse(init.body).path);
            return original(resource, init);
        }
    }""")
    ui.item("Backend").click()
    ui.item("Frontend").click()
    go(ui, first, tree=True)
    expect(ui.selected).to_have_accessible_name("비동기 요청 처리")
    pane.evaluate("e => e.scrollTop = 1452")
    a = position(page)
    go(ui, second, tree=True)
    expect(tab(page, first).locator(".tab-detail")).to_have_text("Backend")
    expect(ui.selected).to_have_accessible_name("비동기 요청 처리 Frontend")
    expect(ui.selected.locator(".tab-name")).to_have_attribute("title", "비동기 요청 처리\n/" + second)
    if output:
        output.mkdir(exist_ok=True, parents=True)
        page.mouse.move(4, 4)
        page.screenshot(path=output / "tabs-light.png", clip={"x": 0, "y": 0, "width": 1024, "height": 331})
    pane.evaluate("e => e.scrollTop = 638")
    b = position(page)
    assert a[0] != b[0] and b[2] > 0
    go(ui, first)
    assert position(page) == a
    go(ui, second)
    assert position(page) == b
    assert page.evaluate("window.reads") == [first, second, first, second]

    # A hidden document has no layout while a tool is active.
    ui.button("플러그인").click()
    expect(pane).not_to_be_visible()
    go(ui, first)
    assert position(page) == a
    go(ui, second)
    assert position(page) == b
    ui.button("플러그인 탭 닫기").click()

    # Line anchors must survive wrapping at another width, including after the code fence.
    before = page.viewport_size or page.evaluate('() => ({ width: innerWidth, height: innerHeight })')
    page.set_viewport_size({"width": 1740, "height": 730})
    go(ui, first)
    after = position(page)
    assert after[0] == a[0] and after[2] != a[2], (a, after)
    page.set_viewport_size(before)
    go(ui, "entry.md", tree=True)
    go(ui, "figure.md", tree=True)
    ui.item("notes").click()
    go(ui, "notes/example.md", tree=True)
    expect(ui.selected).to_have_accessible_name("example.md")
    if output:
        for _ in range(2):
            page.locator('button[aria-label^="테마 변경"]').click()
    ui.button("열린 글 목록").click()
    options = page.get_by_role("listbox")
    expect(options.get_by_role("option")).to_have_count(5)
    if output:
        page.mouse.move(4, 4)
        page.screenshot(path=output / "tabs-dark.png", clip={"x": 0, "y": 0, "width": 1024, "height": 229})
    options.get_by_role("button", name="비동기 요청 처리 Backend", exact=True).click()
    expect(ui.selected).to_have_attribute("title", "/" + first)
    expect(preview).to_be_visible()
    tab(page, second).get_by_role("button").click()
    expect(ui.selected).to_have_accessible_name("비동기 요청 처리")
    expect(ui.selected.locator(".tab-detail")).to_have_count(0)
    print("B185 OK - one read per visit, separate scroll anchors, resize, tools, labels, overflow")

    # B196. An unconfirmed title waits in the inactive tab until it is saved.
    go(ui, "entry.md")
    preview.locator('[data-number="3"]').dblclick()
    code = page.locator(".cm-content")
    code.press("End")
    page.keyboard.insert_text(" 글")
    expect(ui.selected).to_have_accessible_name("한글")
    ui.item("Network").click()
    ui.item("Network/intro.md").click()
    expect(ui.selected).to_have_attribute("title", "/Network/intro.md")
    expect(tab(page, "entry.md").locator(".modified")).to_have_count(1)
    expect(page.get_by_role("dialog")).to_have_count(0)
    tab(page, "entry.md").click()
    expect(code).to_be_focused()
    expect(code).to_contain_text("한글 글")
    code.press("Control+s")
    ui.button("저장").click()
    expect(preview).to_be_visible()
    expect(ui.selected).to_have_accessible_name("한글 글")
    assert "title: 한글 글" in (content / "entry.md").read_text(encoding="utf8")
    preview.press("Control+f")
    box = ui.field("본문 검색")
    box.fill("실험 88   Backend")
    box.press("Enter")
    page.locator(".result-line").click()
    expect(ui.selected).to_have_attribute("title", "/" + first)
    hit = preview.locator(".highlight-line")
    expect(hit).to_contain_text("실험 88")
    expect(hit).to_be_in_viewport()
    ui.button("탐색기").click()
    print("B185/B196 OK - background draft, committed title, explicit search over a remembered location")

    # Vim's read cursor and viewport have independent positions.
    page.get_by_role("switch", name="Vim 모드 전환").click()
    preview.locator('[data-number="63"]').click()
    page.keyboard.press("Home")
    page.keyboard.press("l")
    reading(ui, 63, 2)
    anchor = position(page)
    go(ui, "entry.md")
    go(ui, first)
    reading(ui, 63, 2)
    assert position(page) == anchor
    page.keyboard.press("i")
    expect(code).to_be_focused()
    expect(page.locator(".statusbar .position")).to_have_text("줄 63, 열 2")
    go(ui, "entry.md")
    go(ui, first)
    reading(ui, 63, 2)
    page.get_by_role("switch", name="Vim 모드 전환").click()
    go(ui, "entry.md")
    source = content / first
    source.write_text(source.read_text(encoding="utf8").replace("비동기 요청 처리", "다른 글"), encoding="utf8")
    go(ui, first)
    expect(ui.selected).to_have_accessible_name("다른 글")
    assert position(page)[2] == 0
    ui.choose("Hugo")
    ui.connected("Hugo")
    go(ui, "entry.md", tree=True)
    expect(ui.selected).to_have_accessible_name("Hugo")
    expect(page.get_by_role("tab")).to_have_count(1)
    go(ui, "toml.md", tree=True)
    expect(ui.selected).to_have_accessible_name("문서 제목")
    print("B185 Windows OK - Vim cursor, clean editor, revision guard and site isolation")


def check_ssh(ui, folder, port):
    # Delay delivery of real SFTP replies. Do not mock out the path or image handling.
    root = folder / "remote/site/content"
    (root / "pic.assets").mkdir()
    shutil.copy2(folder / "innk/content/figure.assets/box.png", root / "pic.assets/box.png")
    text = f"---\ntitle: 그림과 설명\nid: {uuid.uuid4()}\nvisibility: draft\n---\n"
    text += "![그림](pic.assets/box.png){width=240}\n"
    (root / "pic.md").write_text(text + "".join(f"기록 {i}\n" for i in range(160)), encoding="utf8")

    page = ui.page
    ui.register("테스트 서버", port)
    pane = page.locator("#inn-document")
    image = pane.locator(".preview-img")
    go(ui, "pic.md", tree=True)
    expect(image).to_have_js_property("naturalWidth", 1)
    pane.evaluate("e => e.scrollTop = 1073")
    anchor = position(page)
    go(ui, "remote.md", tree=True)
    delay_reply(page, "workspace_image")
    go(ui, "pic.md")
    page.wait_for_function("typeof window.releaseReply === 'function'")
    interim = position(page)
    assert interim[:2] == anchor[:2] and interim[2] != anchor[2]
    page.evaluate("window.releaseReply()")
    expect(image).to_have_js_property("naturalWidth", 1)
    assert position(page) == anchor

    # A search reply arrives after a second tab has already loaded.
    page.keyboard.press("Control+f")
    box = ui.field("본문 검색")
    box.fill("Remote innk")
    box.press("Enter")
    expect(page.locator(".result-line")).to_have_count(1)
    page.evaluate("window.tabsFetch = window.fetch")
    delay_reply(page, "workspace_read")
    page.locator(".result-line").click()
    page.wait_for_function("typeof window.releaseReply === 'function'")
    page.evaluate("window.fetch = window.tabsFetch")
    go(ui, "pic.md")
    expect(image).to_have_js_property("naturalWidth", 1)
    page.evaluate("window.releaseReply()")
    ui.button("탐색기").click()
    expect(ui.selected).to_have_accessible_name("그림과 설명")
    expect(pane.locator(".highlight-line")).to_have_count(0)
    assert position(page) == anchor

    # INN renames the asset directory and edits the link in the post.
    ui.item("pic.md").click(button="right")
    ui.button("이름 변경").click()
    ui.field("이름 변경").fill("moved")
    ui.field("이름 변경").press("Enter")
    expect(ui.selected).to_have_attribute("title", "/moved.md")
    expect(image).to_have_js_property("naturalWidth", 1)
    expect(ui.selected).to_have_accessible_name("그림과 설명")
    assert "moved.assets/box.png" in (root / "moved.md").read_text(encoding="utf8")
    assert position(page) == anchor
    ui.choose("innk")
    ui.connected("innk")
    print("B185 SSH OK - delayed image, out-of-order search and rename with rewritten link")


if __name__ == "__main__":
    binary = Path(sys.argv[1]) if len(sys.argv) > 1 else BINARY
    output = Path(sys.argv[2]) if len(sys.argv) > 2 else None
    with test_workspace() as folder, sync_playwright() as pw:
        seed(folder, binary=binary)
        content = add_posts(folder)
        with fixture(folder / "remote") as port, editor(pw, folder) as ui:
            check(ui, content, output)
            check_ssh(ui, folder, port)
