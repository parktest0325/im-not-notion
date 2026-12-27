"""B43, B45–B52, B77. Windows-only release check with isolated content, settings and two loopback SFTP homes.

Run 'npm run tauri build -- --no-bundle' first. Requires Python playwright and paramiko.
Uses the application's own WebView2 runtime. No separate browser installation or real login.
"""
from contextlib import contextmanager
import base64
import ctypes
from ctypes import wintypes
import json
import os
from pathlib import Path
import re
import shutil
import socket
import subprocess
import tempfile
import time

from playwright.sync_api import expect, sync_playwright

from loopback_sftp import fixture

ROOT = Path(__file__).resolve().parents[1]
BINARY = ROOT / "src-tauri/target/release/im_not_notion.exe"


def editor_binary(binary):
    # B198. A portable test app needs the embedded image, not a launcher without its pointer.
    binary = Path(binary)
    pointer = binary.parent / "current.txt"
    if binary.parent.name != "standalone-debug" or binary.name != BINARY.name or not pointer.exists():
        return binary
    build = pointer.read_text(encoding="ascii").strip()
    if not re.fullmatch(r"[0-9]{13}", build):
        raise ValueError(f"Invalid INN debug pointer: {pointer}")
    return binary.parent / "payloads" / build / binary.name


def seed(folder, *, binary=BINARY, link_binary=False):
    app = editor_binary(binary)
    (os.link if link_binary else shutil.copy2)(app, folder / "INN.local.exe")
    sites = [
        dict(id="hugo", name="Hugo", root="hugo", config="hugo.toml", port=1313),
        dict(id="innk", name="innk", root="innk", config="config.toml", port=8082),
    ]
    (folder / "INN.local.json").write_text(json.dumps({"sites": sites}), encoding="utf8")
    for site in sites:
        root = folder / site["root"]
        (root / "content/notes").mkdir(parents=True)
        config = ("baseURL='https://hugo.example/'" if site["id"] == "hugo" else
                  "content_dir='content'\nbase_url='https://innk.example/'")
        (root / site["config"]).write_text(config, encoding="utf8")
    (folder / "hugo/content/entry.md").write_text("---\ntitle: Hugo\n---\nHello Hugo", encoding="utf8")
    content = folder / "innk/content"
    (content / "entry.md").write_text(
        "---\nid: 9b596637-349e-4d35-8948-3c2c85bc2980\ntitle: 한글\n"
        "tags: [Rust, 작업]\nvisibility: draft\n---\n본문 확인\n", encoding="utf8")
    # B39/B43/B51. A real local PNG and a known source layout, with no network images.
    (content / "figure.assets").mkdir()
    (content / "figure.assets/box.png").write_bytes(base64.b64decode(
        "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII="))
    (content / "figure.md").write_text(
        "---\nid: 5ea017b8-b98e-4e62-8de5-499784bc8114\ntitle: 그림\nvisibility: draft\n---\n"
        "Alpha alpha alphabet\n둘째 ALPHA\n앞 줄\n![사각형](figure.assets/box.png){width=72}\n"
        "다음 줄\n앞 ![작은 그림](figure.assets/box.png){width=24px} 뒤\n", encoding="utf8")
    # B52. A long article with literal Markdown image syntax inside code.
    chunks = ["---\nid: 2eea1df5-46e1-4466-b33b-dbb0cf75f0b6\ntitle: 코드\nvisibility: draft\n---\n"]
    for i in range(240):
        marker = "~~~" if i % 2 else "```"
        sample = "![예시](figure.assets/box.png){width=72}" if i == 180 else f"// sample {i}"
        chunks.append(f"section-{i}\n{marker}js\nconst n = {i};\n{sample}\n{marker}\n")
    (content / "fences.md").write_text("".join(chunks), encoding="utf8")
    (content / "entry.assets").mkdir()
    (content / "entry.assets/sample.png").write_bytes(b"\x89PNG\r\n\x1a\n")
    (content / "notes/example.md").write_text("---\ntags: [작업]\n---\n예제\n", encoding="utf8")
    (folder / "markdown").mkdir()
    (folder / "markdown/일지.md").write_text("# 일반 문서\n```js\nconst n = 1;\n```\n", encoding="utf8")
    (folder / "remote/site/content").mkdir(parents=True)
    (folder / "remote/site/config.toml").write_text(
        "content_dir='content'\nbase_url='https://remote.example/'", encoding="utf8")
    (folder / "remote/site/content/remote.md").write_text("---\ntitle: test\n---\nRemote innk\n", encoding="utf8")
    (folder / "legacy/site/content/blog/notes").mkdir(parents=True)
    (folder / "legacy/site/content/unlisted/blog").mkdir(parents=True)
    (folder / "legacy/site/content/blog/old.md").write_text("---\ntitle: old\n---\nLegacy Hugo\n", encoding="utf8")
    (folder / "legacy/site/content/unlisted/blog/hidden.md").write_text("Hugo hidden\n", encoding="utf8")
    (folder / "legacy/.inn_server_config.json").write_text(json.dumps({
        "cms_config": {"hugo_config": {"base_path": "/site", "content_path": "blog", "hidden_path": "unlisted",
                                         "url": "https://hugo.example/Base/"}}
    }), encoding="utf8")


def app_window(pid):
    """Find only the top-level window of the test process, never the user's editor."""
    windows = []
    @ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
    def check(hwnd, _):
        owner = wintypes.DWORD()
        ctypes.windll.user32.GetWindowThreadProcessId(hwnd, ctypes.byref(owner))
        if owner.value == pid and ctypes.windll.user32.IsWindowVisible(hwnd):
            windows.append(hwnd)
        return True

    ctypes.windll.user32.EnumWindows(check, 0)
    return windows[0] if windows else None


@contextmanager
def editor(pw, folder, *, profile=None):
    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0))
        port = listener.getsockname()[1]
    env = dict(os.environ, WEBVIEW2_USER_DATA_FOLDER=str(profile or folder / "test-webview"),
               WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=f"--remote-debugging-port={port} --remote-debugging-address=127.0.0.1")
    startup = subprocess.STARTUPINFO()
    startup.dwFlags |= subprocess.STARTF_USESHOWWINDOW
    startup.wShowWindow = subprocess.SW_HIDE
    proc = subprocess.Popen([folder / "INN.local.exe"], cwd=folder, env=env, startupinfo=startup)
    try:
        deadline = time.monotonic() + 15
        while True:
            assert proc.poll() is None, "editor closed during launch"
            assert time.monotonic() < deadline, "WebView2 startup timeout"
            if hwnd := app_window(proc.pid):
                ctypes.windll.user32.SetWindowPos(hwnd, 0, -17000, 0, 0, 0, 0x15)
                try:
                    with socket.create_connection(("127.0.0.1", port), timeout=0.1):
                        break
                except OSError:
                    pass
            time.sleep(0.1)
        browser = pw.chromium.connect_over_cdp(f"http://127.0.0.1:{port}", timeout=5000)
        context = browser.contexts[0]
        page = context.pages[0] if context.pages else context.wait_for_event("page", timeout=5000)
        page.wait_for_url(re.compile(r"^https?://tauri\.localhost/"), timeout=5000)
        page.set_default_timeout(5000)
        yield Editor(page, hwnd)
    finally:
        if proc.poll() is None:
            if hwnd := app_window(proc.pid):
                ctypes.windll.user32.PostMessageW(hwnd, 0x10, 0, 0)
            try:
                proc.wait(timeout=4)
            except subprocess.TimeoutExpired:
                proc.terminate()
                proc.wait(timeout=5)


# B48. Capture just the outbound browser-open call. Do not launch a browser during a test.
def capture_site_clicks(page):
    """Record the real site button's open request inside this test WebView only."""
    page.evaluate("""() => {
        const fetch = window.fetch.bind(window);
        window.siteClicks = [];
        window.fetch = (resource, init) => {
            const address = new URL(resource instanceof Request ? resource.url : resource, location.href);
            if (address.hostname === 'ipc.localhost' && decodeURIComponent(address.pathname) === '/plugin:shell|open') {
                window.siteClicks.push(JSON.parse(init.body).path);
                return Promise.resolve(new Response("null", {
                    headers: {'Content-Type': 'application/json', 'Tauri-Response': 'ok'}
                }));
            }
            return fetch(resource, init);
        };
    }""")


class Editor:
    def __init__(self, page, hwnd=None):
        self.page = page
        self.hwnd = hwnd  # B65. Test the window close request on this disposable process only.
        capture_site_clicks(page)
        self.menu = page.get_by_role("button", name=re.compile("^연결 메뉴"))
        self.tree = page.get_by_role("group", name="글 목록")
        self.selected = page.get_by_role("tab", selected=True)

    def button(self, label):
        return self.page.get_by_role("button", name=label, exact=True)

    def check_site(self, expected):
        button = self.button("사이트 보기")
        expect(button).to_have_attribute("data-hint", expected)
        expect(button).to_be_enabled()
        button.click()
        self.page.wait_for_function("window.siteClicks.length > 0", timeout=10000)
        assert self.page.evaluate("window.siteClicks.splice(0)") == [expected], expected

    def field(self, label):
        return self.page.get_by_label(label, exact=True)

    def item(self, path):
        return self.tree.get_by_title("/" + path, exact=True)

    def connected(self, name):
        expect(self.menu).to_have_text(name)
        expect(self.menu).to_be_enabled()
        expect(self.tree).to_be_visible()

    def choose(self, name):
        self.menu.click()
        self.page.get_by_role("group", name="연결 목록").get_by_role("button", name=name, exact=True).click()

    def register(self, name, port, *, agent=False):
        self.choose("연결 추가")
        for field, value in (("연결 이름", name), ("호스트", "127.0.0.1"), ("포트", str(port)),
                             ("사용자 이름", "editor"), ("비밀번호", "test-only")):
            self.field(field).fill(value)
        if name == "기존 서버":
            self.button("연결 정보만 저장").click()
            self.page.get_by_title(name + " 연결", exact=True).click()
        else:
            self.button("사이트 설정").click()
            self.page.get_by_role("combobox", name="블로그 서버").select_option(label="innk")
            self.field("서버 실행 폴더").fill("/site")
            option = self.page.get_by_role("checkbox", name="inn-agent로 변경분 저장 및 검색")
            expect(option).not_to_be_checked()
            if agent:
                option.check()
                expect(self.page.get_by_text("/site/inn-agent", exact=True)).to_be_visible()
            self.button("저장 후 연결").click()
        self.connected(name)

    def find(self, text):
        # B172. Run the same shortcut on local, folder and SSH connections.
        self.page.keyboard.press("Control+f")
        search = self.field("본문 검색")
        expect(search).to_be_focused()
        search.fill(text)
        search.press("Enter")
        self.page.locator(".result-line").first.click()
        expect(self.page.locator(".highlight-line")).to_contain_text(text)
        self.button("검색 닫기").click()

    def drag(self, src, dst):
        source = self.item(src).bounding_box()
        target = (self.item(dst) if dst else self.tree.locator(".section-content")).bounding_box()
        mouse = self.page.mouse
        mouse.move(source["x"] + 30, source["y"] + source["height"] / 2)
        mouse.down()
        mouse.move(source["x"] + 15, source["y"] + 6, steps=3)
        mouse.move(target["x"] + 24, target["y"] + (target["height"] / 2 if dst else target["height"] - 10), steps=6)
        mouse.up()


def check_find_scope(ui, folder):
    # B172. Only submitting a workspace query should read other articles.
    page = ui.page
    original = (folder / "innk/content/entry.md").read_bytes()
    page.evaluate("""() => {
        const fetch = window.fetch;
        window.queries = [];
        window.fetch = (resource, init) => {
            const url = new URL(resource instanceof Request ? resource.url : resource, location.href);
            if (url.hostname === 'ipc.localhost' && url.pathname === '/workspace_search')
                window.queries.push(JSON.parse(init.body).query);
            return fetch(resource, init);
        };
        window.restoreSearch = () => { window.fetch = fetch; };
    }""")
    box = ui.field("본문 검색")
    panel = page.get_by_role("search", name="현재 글 검색")
    find = panel.get_by_role("textbox", name="찾기")
    preview = page.locator(".preview-body")
    code = page.locator(".cm-content")
    # No open document and a collapsed sidebar. The match only occurs in the title.
    ui.button("탐색기").click()
    page.keyboard.press("Control+f")
    expect(box).to_be_focused()
    box.fill("한글")
    assert page.evaluate("window.queries") == []
    box.press("Enter")
    expect(page.locator(".result-line")).to_have_count(1)
    page.locator(".result-line").click()
    expect(preview.locator(".highlight-line")).to_contain_text("title: 한글")
    for toggle in [False, True]:
        if toggle:
            ui.button("검색 보기").click()
            expect(box).not_to_be_visible()
        preview.press("Control+f")
        expect(box).to_be_focused()
        assert box.evaluate("e => e.value.slice(e.selectionStart, e.selectionEnd)") == "한글"
        expect(panel).to_have_count(0)

    # Keep the workspace results even when Ctrl+F is pressed outside CodeMirror.
    preview.get_by_text("본문 확인", exact=True).dblclick()
    expect(code).to_be_focused()
    box.press("Control+f")
    expect(find).to_be_focused()
    find.fill("본문 확인")
    expect(panel.get_by_role("status")).to_have_text("1 / 1")
    expect(box).to_have_value("한글")
    find.press("Escape")
    expect(code).to_be_focused()
    code.press("Control+End")
    page.keyboard.insert_text("임시 문장")
    code.press("Shift+Home")
    code.press("Control+f")
    expect(find).to_have_value("임시 문장")
    find.press("Escape")
    code.press("Escape")
    ui.button("저장 안 함").click()
    expect(preview).to_be_visible()
    assert (folder / "innk/content/entry.md").read_bytes() == original

    # The compact sidebar can reopen the same results without a second request.
    viewport = page.evaluate("() => ({width: innerWidth, height: innerHeight})")
    page.set_viewport_size({"width": 620, "height": 480})
    expect(box).not_to_be_visible()
    preview.press("Enter")
    expect(code).to_be_focused()
    ui.button("검색 보기").click()
    expect(box).to_be_focused()
    box.press("Control+f")
    expect(box).not_to_be_visible()
    expect(find).to_be_focused()
    find.press("Escape")
    code.press("Escape")
    expect(preview).to_be_visible()
    preview.press("Control+f")
    expect(box).to_be_focused()
    expect(page.locator(".result-line mark")).to_have_text("한글")
    assert page.evaluate("window.queries") == ["한글"]
    page.evaluate("window.restoreSearch()")
    box.press("Escape")
    page.set_viewport_size(viewport)
    expect(ui.tree).to_be_visible()


def check_theme(ui):
    # B50. The rail stays reachable when collapsed. Both views keep the same session.
    files, search = ui.button("탐색기"), ui.button("검색 보기")
    expect(files).to_have_attribute("aria-pressed", "true")
    files.click()
    expect(ui.tree).not_to_be_visible()
    expect(ui.button("연결 관리")).to_be_visible()
    search.click()
    box = ui.field("본문 검색")
    expect(box).to_be_focused()
    box.fill("본문 확인")
    box.press("Enter")
    expect(ui.page.locator(".result-line")).to_have_count(1)
    expect(ui.page.locator(".result-line mark")).to_have_text("본문 확인")
    expect(ui.page.locator(".result-file .filename")).to_have_text("entry.md")
    ui.page.locator(".result-file").click()
    expect(ui.page.locator(".result-line")).to_have_count(0)
    ui.button("검색 결과 모두 펼치기").click()
    expect(ui.page.locator(".result-line")).to_have_count(1)
    files.click()
    expect(ui.tree).to_be_visible()
    search.click()
    expect(box).to_have_value("본문 확인")
    expect(ui.page.locator(".result-line")).to_have_count(1)
    box.press("Escape")
    expect(ui.tree).to_be_visible()
    # A narrow overlay closes when a file opens. Returning to the wide layout restores the panel.
    viewport = ui.page.evaluate("() => ({width: window.innerWidth, height: window.innerHeight})")
    ui.page.set_viewport_size({"width": 620, "height": 480})
    expect(ui.tree).not_to_be_visible()
    files.click()
    ui.item("entry.md").click()
    expect(ui.tree).not_to_be_visible()
    expect(ui.selected).to_have_attribute("title", "/entry.md")
    ui.page.set_viewport_size(viewport)
    expect(ui.tree).to_be_visible()
    # Existing theme choices work immediately, without reloading or dropping the selected file.
    ui.page.emulate_media(color_scheme="dark")
    expect(ui.page.locator("body")).to_have_css("background-color", "rgb(30, 30, 30)")
    ui.page.emulate_media(color_scheme="light")
    expect(ui.page.locator("body")).to_have_css("background-color", "rgb(255, 255, 255)")
    ui.button("테마 변경 · 시스템").click()
    ui.page.emulate_media(color_scheme="dark")
    expect(ui.page.locator("body")).to_have_css("background-color", "rgb(255, 255, 255)")
    ui.button("테마 변경 · 밝게").click()
    ui.page.emulate_media(color_scheme="light")
    expect(ui.page.locator("body")).to_have_css("background-color", "rgb(30, 30, 30)")
    expect(ui.selected).to_have_attribute("title", "/entry.md")
    expect(ui.page.locator(".preview-body [data-number]").first).to_have_attribute("data-number", "1")


def check_find_and_images(ui, folder):
    # B39/B43. Measure the actual image vs its line and the next line, not just the Markdown.
    page = ui.page
    viewport = page.evaluate("() => ({width: window.innerWidth, height: window.innerHeight})")
    page.set_viewport_size({"width": 1280, "height": 800})
    # B95. Count real WebView file reads across both viewport sizes and mode switches.
    page.evaluate("""() => {
        const fetch = window.fetch.bind(window);
        window.attachmentReads = 0;
        window.fetch = (resource, init) => {
            const url = new URL(resource instanceof Request ? resource.url : resource, location.href);
            if (url.hostname === 'ipc.localhost' && url.pathname === '/workspace_image') {
                window.attachmentReads++;
            }
            return fetch(resource, init);
        };
        window.restoreFetch = () => { window.fetch = fetch; };
    }""")
    ui.item("figure.md").click()
    code = page.locator(".cm-content")
    preview = page.locator(".preview-body")
    file = folder / "innk/content/figure.md"
    original = file.read_bytes()

    def check_layout(images):
        expect(images).to_have_count(2)
        for index, width in enumerate([72, 24]):
            image = images.nth(index)
            expect(image).to_have_js_property("naturalWidth", 1)
            expect(image).to_have_css("width", f"{width}px")
            y, lead, extra = image.evaluate("""img => {
                const row = img.closest('[data-number],.cm-line');
                const box = img.getBoundingClientRect();
                const line = row.getBoundingClientRect();
                return [box.top, box.top - line.top, row.nextElementSibling.getBoundingClientRect().top - box.bottom];
            }""")
            assert abs(lead) < 1 and abs(extra) < 1, (index, lead, extra)
            if not index:
                first_top = y
        return first_top

    for width in [1280, 500]:
        page.set_viewport_size({"width": width, "height": 800})
        # Wait for the sidebar's media query before measuring wrapped source lines.
        expect(ui.tree).to_be_visible(visible=width > 660)
        before = check_layout(preview.locator(".preview-img"))
        preview.locator(".preview-img").first.dblclick()
        after = check_layout(code.locator(".cm-inline-img"))
        assert abs(before - after) < 1, (width, before, after)
        expect(page.locator(".statusbar .position")).to_contain_text("줄 9,")
        # Reveal the full Markdown including width, then move the caret off that source.
        code.locator(".cm-inline-img-wrap").first.hover()
        code.locator(".cm-img-code-btn").first.click()
        expect(code).to_contain_text("![사각형](figure.assets/box.png){width=72}")
        code.press("Control+Home")
        expect(code.locator(".cm-img-code-text")).to_have_count(0)
        expect(page.locator(".statusbar .position")).to_contain_text("줄 1,")
        code.press("Escape")
        expect(preview).to_be_visible()
    expect(preview.locator(".preview-img").last).to_have_js_property("naturalWidth", 1)
    assert page.evaluate("window.attachmentReads") == 1
    page.evaluate("window.restoreFetch()")
    assert file.read_bytes() == original

    # B51. The panel fits a narrow editor without obscuring the top of the document.
    preview.get_by_text("Alpha alpha alphabet", exact=True).dblclick()
    code.press("Control+h")
    panel = page.get_by_role("search", name="현재 글 검색")
    find = panel.get_by_role("textbox", name="찾기")
    replace = panel.get_by_role("textbox", name="바꿀 내용")
    count = panel.get_by_role("status")
    expect(replace).to_be_focused()
    assert panel.evaluate("e => e.scrollWidth <= e.clientWidth")
    top = panel.bounding_box()
    assert top["y"] + top["height"] <= code.bounding_box()["y"] + 1
    replace.press("Escape")
    expect(panel).to_have_count(0)
    expect(code).to_be_focused()
    page.set_viewport_size(viewport)
    code.press("Control+Home")
    code.press("Control+f")
    expect(find).to_be_focused()
    expect(replace).to_have_count(0)
    editor = page.locator(".cm-editor").bounding_box()
    top = panel.bounding_box()
    assert top["x"] > editor["x"] and top["y"] <= editor["y"] + 2
    find.fill("alpha")
    expect(count).to_have_text("1 / 4")
    find.press("Enter")
    expect(count).to_have_text("2 / 4")
    find.press("Shift+Enter")
    expect(count).to_have_text("1 / 4")
    find.press("Shift+F3")
    expect(count).to_have_text("4 / 4")
    find.press("F3")
    expect(count).to_have_text("1 / 4")
    ui.button("단어 단위로 찾기").click()
    expect(count).to_have_text("1 / 3")
    ui.button("대소문자 구분").click()
    expect(count).to_have_text("1 / 1")
    ui.button("대소문자 구분").click()
    ui.button("단어 단위로 찾기").click()
    ui.button("정규식 사용").click()
    find.fill("[")
    expect(count).to_have_text("정규식 오류")
    expect(ui.button("다음 일치 항목")).to_be_disabled()
    find.fill(r"alp.a\b")
    expect(count).to_contain_text("/ 3")
    ui.button("일치 항목 모두 선택").click()
    expect(page.locator(".cm-selectionBackground")).to_have_count(3)
    code.press("Escape")
    expect(panel).to_have_count(0)
    expect(code).to_be_visible()
    code.press("Control+Home")
    code.press("Control+f")
    ui.button("정규식 사용").click()
    find.fill("사각형")
    expect(code.locator(".cm-searchMatch-selected")).to_have_text("사각형")
    expect(code.locator(".cm-inline-img")).to_have_count(1)
    find.press("Escape")
    expect(code.locator(".cm-inline-img")).to_have_count(2)
    assert file.read_bytes() == original

    # Change only the disposable document. Save, reopen, and confirm no image or newline changes.
    code.press("Control+Home")
    code.press("Control+f")
    find.fill("alpha")
    ui.button("단어 단위로 찾기").click()
    find.press("Control+h")
    replace.fill("교체")
    replace.press("Enter")
    expect(code).to_contain_text("교체 alpha alphabet")
    ui.button("모두 바꾸기").click()
    expect(count).to_have_text("결과 없음")
    ui.button("찾기 닫기").click()
    expect(panel).to_have_count(0)
    code.press("Control+s")
    ui.button("저장").click()
    expect(preview).to_be_visible()
    assert file.read_bytes() == re.sub(rb"\balpha\b", "교체".encode(), original, flags=re.I)
    ui.button("그림 탭 닫기").click()
    expect(ui.selected).to_have_attribute("title", "/entry.md")


def check_code_fences(ui, folder):
    # CMS-19 · B52. Check actual pixel positions after WebView2 and CodeMirror settle.
    page = ui.page
    viewport = page.evaluate("() => ({width: window.innerWidth, height: window.innerHeight})")
    page.set_viewport_size({"width": 1280, "height": 800})
    file = folder / "innk/content/fences.md"
    original = file.read_bytes()
    ui.item("fences.md").click()
    preview = page.locator(".preview-body")
    code = page.locator(".cm-content")
    active = code.locator(".cm-activeLine")
    markers = code.locator(".cm-line").filter(has_text=re.compile("^(?:```|~~~)"))
    position = page.locator(".statusbar .position")
    expect(preview.locator(".preview-code-block")).to_have_count(240)
    expect(preview.locator("img")).to_have_count(0)
    height = page.locator(".content-root").evaluate("e => e.scrollHeight")

    def top(row):
        return row.evaluate("""async e => {
            await new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done)));
            return e.getBoundingClientRect().top;
        }""")

    def enter(number, text):
        row = preview.locator(f'[data-number="{number}"]')
        row.evaluate("e => e.scrollIntoView({block:'center'})")
        y = top(row)
        row.dblclick()
        expect(active).to_have_text(text)
        expect(position).to_have_text(f"줄 {number}, 열 1")
        assert abs(top(active) - y) < 1, (number, y, top(active))

    def code_row(text):
        return code.locator(".cm-line").filter(has_text=re.compile("^" + re.escape(text) + "$"))

    def click(text, expected):
        code_row(text).click()
        expect(active).to_have_text(text)
        expect(markers).to_have_text(expected)

    enter(906, "section-180")
    expect(markers).to_have_count(0)
    scroller = page.locator(".cm-scroller")
    assert scroller.evaluate("e => e.scrollHeight") == height
    first, second = "const n = 180;", "const n = 181;"
    first_y, second_y = top(code_row(first)), top(code_row(second))
    scroll = scroller.evaluate("e => e.scrollTop")

    def at_origin():
        # B52. Holding the clicked paragraph still used to scroll the code by
        # one row per round trip. Check both the source row and the scroll offset.
        expect(markers).to_have_count(0)
        y = top(code_row(first))
        current = scroller.evaluate("e => e.scrollTop")
        assert abs(y - first_y) < 1 and abs(current - scroll) < 1, (y, first_y, current, scroll)

    for outside in ("section-180", "section-181"):
        for _ in range(3):
            click(first, ["```js", "```"])
            assert abs(top(active) - first_y) < 1
            click(outside, [])
            at_origin()

    # Enter and leave the same boundary with vertical arrows, then with two
    # horizontal keys in one frame, directly onto a hidden delimiter and back.
    for enter_key, leave_key in (("ArrowUp", "ArrowDown"), ("ArrowDown", "ArrowUp")):
        click("section-181", [])
        for _ in range(3):
            code.press(enter_key)
            expect(markers).to_have_count(2)
            code.press(leave_key)
            code.press(leave_key)
            expect(active).to_have_text("section-181")
            at_origin()
    code.press("Home")
    code.press("Shift+ArrowDown")
    expect(markers).to_have_count(2)
    assert abs(top(code_row(second)) - second_y) < 1
    code.press("ArrowUp")
    expect(active).to_have_text("section-181")
    at_origin()

    for end, into, out, marker in (("Home", "ArrowLeft", "ArrowRight", "```"),
                                   ("End", "ArrowRight", "ArrowLeft", "~~~js")):
        code.press(end)
        rows = code.evaluate("""(node, keys) => {
            return keys.map(key => {
                node.dispatchEvent(new KeyboardEvent("keydown", {
                    key, code: key, bubbles: true, cancelable: true
                }));
                return node.querySelector(".cm-activeLine").textContent;
            });
        }""", [into, out])
        assert rows == [marker, "section-181"], rows
        expect(active).to_have_text("section-181")
        at_origin()

    click(first, ["```js", "```"])
    expect(code.locator("img")).to_have_count(0)
    expect(code).to_contain_text("![예시](figure.assets/box.png){width=72}")
    assert scroller.evaluate("e => e.scrollHeight") == height + 2 * active.bounding_box()["height"]
    click(second, ["~~~js", "~~~"])
    assert abs(top(active) - second_y) < 1
    click("section-182", [])
    at_origin()

    # At the bottom edge, the next code row is only two pixels visible. Let
    # CodeMirror reveal the cursor once, then keep that position on later trips.
    code.press("Home")
    code_row("const n = 182;").evaluate("""row => {
        const pane = row.closest(".cm-scroller");
        pane.scrollTop += row.getBoundingClientRect().top - pane.getBoundingClientRect().bottom + 2;
    }""")
    edge_y = None
    for _ in range(3):
        code.press("ArrowDown")
        expect(active).to_have_text("const n = 182;")
        current_y = top(active)
        assert scroller.evaluate("""pane => pane.querySelector(".cm-cursor").getBoundingClientRect().bottom
            <= pane.getBoundingClientRect().bottom""")
        if edge_y is not None:
            assert abs(current_y - edge_y) < 1, (current_y, edge_y)
        edge_y = current_y
        code.press("ArrowUp")
        code.press("ArrowUp")
        expect(active).to_have_text("section-182")

    code.press("Backspace")
    expect(active).to_have_text("~~~")
    code.press("ArrowRight")
    code.press("End")
    code.press("Delete")
    expect(active).to_have_text("```js")
    code.press("ArrowLeft")
    expect(active).to_have_text("section-182")
    code.press("Control+f")
    find = ui.field("찾기")
    find.fill("~~~js")
    expect(code.locator(".cm-searchMatch-selected")).to_have_text("~~~js")
    expect(markers).to_have_text(["~~~js", "~~~"])
    find.press("Escape")
    code.press("Control+a")
    expect(markers).to_have_count(0)
    code.press("Escape")
    expect(preview).to_be_visible()
    assert file.read_bytes() == original

    enter(908, "const n = 180;")
    expect(markers).to_have_text(["```js", "```"])
    y = top(active)
    code.press("ArrowUp")
    expect(active).to_have_text("```js")
    code.press("Escape")
    expect(preview).to_be_visible()
    assert abs(top(preview.locator('[data-number="908"]')) - y) < 1
    enter(908, "const n = 180;")
    code.press("End")
    page.keyboard.insert_text(" // changed")
    code.press("Control+s")
    ui.button("저장").click()
    expect(preview).to_be_visible()
    assert file.read_bytes() == original.replace(b"const n = 180;", b"const n = 180; // changed")
    ui.button("코드 탭 닫기").click()
    expect(ui.selected).to_have_attribute("title", "/entry.md")
    page.set_viewport_size(viewport)


def check_editor(ui, folder, port):
    # B46. A collapsed folder survives OR filtering and vanishes under AND.
    ui.connected("innk")
    ui.check_site("http://127.0.0.1:8082/")
    check_find_scope(ui, folder)
    check_theme(ui)
    check_find_and_images(ui, folder)
    check_code_fences(ui, folder)
    ui.find("본문 확인")
    ui.check_site("http://127.0.0.1:8082/blog/entry/")
    expect(ui.selected).to_have_attribute("title", "/entry.md")
    ui.choose("연결 추가")
    ui.page.locator(".popup-close").click()
    expect(ui.selected).to_have_attribute("title", "/entry.md")
    for tag in ("Rust", "작업"):
        ui.field("태그 필터").fill(tag)
        ui.field("태그 필터").press("Enter")
    expect(ui.item("notes")).to_be_visible()
    ui.button("OR").click()
    expect(ui.item("notes")).to_have_count(0)
    ui.button("태그 모두 지우기").click()
    expect(ui.item("notes")).to_be_visible()
    # B77. The folder icon and name share the open, collapse and reopen sequence.
    ui.item("notes").locator(".folder").click()
    expect(ui.item("notes/example.md")).to_be_visible()
    ui.item("notes").click()
    expect(ui.item("notes")).to_have_attribute("aria-expanded", "false")
    expect(ui.item("notes/example.md")).to_have_count(0)
    ui.item("notes").click()
    expect(ui.item("notes/example.md")).to_be_visible()
    expect(ui.selected).to_have_attribute("title", "/entry.md")
    ui.button("notes 접기").click()
    expect(ui.item("notes/example.md")).to_have_count(0)
    # B47. Test the actual pointer path, document, tabs and backing files together.
    content = folder / "innk/content"
    ui.drag("entry.md", "notes")
    expect(ui.item("notes/entry.md")).to_have_attribute("aria-current", "page")
    expect(ui.selected).to_have_attribute("title", "/notes/entry.md")
    expect(ui.page.get_by_role("tab")).to_have_count(1)
    assert (content / "notes/entry.assets/sample.png").is_file()
    ui.check_site("http://127.0.0.1:8082/blog/notes/entry/")
    ui.item("notes/example.md").click()
    ui.check_site("http://127.0.0.1:8082/blog/notes/example/")
    ui.page.get_by_role("tab").and_(ui.page.get_by_title("/notes/entry.md", exact=True)).click()
    ui.check_site("http://127.0.0.1:8082/blog/notes/entry/")
    # B49/B79. One compact row of icons in both preview and edit mode.
    top = ui.page.locator(".topbar-row")
    body = ui.page.locator(".document-body")
    props = ui.button("글 속성")
    panel = ui.page.locator("aside[aria-label='글 속성']")
    initial_top = body.bounding_box()["y"]
    expect(ui.page.locator(".document-actions")).to_have_count(0)
    expect(top.locator(".actions button")).to_have_count(4)  # properties, visibility, lock and site link
    expect(ui.button("비밀번호 보호")).to_have_attribute("aria-pressed", "false")
    expect(top.locator(".actions button")).to_have_text(["", "", "", ""])
    expect(top.locator(".actions button svg")).to_have_count(4)
    expect(props).to_have_attribute("aria-pressed", "false")
    props.click()
    expect(panel).to_be_visible()
    expect(props).to_have_attribute("aria-pressed", "true")
    title = panel.get_by_label("제목", exact=True)
    expect(title).to_have_value("한글")
    expect(top.locator(".actions button")).to_have_count(4)
    expect(top.locator('input[type="file"]')).to_have_count(0)
    for action in ("편집", "저장", "이미지", "이미지 추가"):
        expect(ui.button(action)).to_have_count(0)
    assert body.bounding_box()["y"] == initial_top
    props.click()
    expect(panel).to_have_count(0)
    expect(props).to_have_attribute("aria-pressed", "false")
    ui.check_site("http://127.0.0.1:8082/blog/notes/entry/")
    code = ui.page.locator(".cm-content")
    expect(ui.page.locator(".cm-lineNumbers")).to_be_visible()
    expect(ui.page.locator(".cm-activeLine")).to_have_count(1)
    code.press("Control+End")
    expect(ui.page.locator(".statusbar .position")).to_contain_text("열 1")
    ui.page.keyboard.insert_text("이동 후 저장")
    expect(ui.page.locator(".tab-close.modified")).to_have_count(1)
    status = ui.page.locator(".statusbar")
    expect(status).to_contain_text("변경 사항 있음")
    # B50. Do not recreate the editor or lose unsaved text and the caret on a theme switch.
    # B67. Both edge surfaces use the chosen theme, even when a file is dirty.
    rail = ui.page.locator(".activity-bar")
    caret = status.locator(".position").inner_text()
    ui.button("테마 변경 · 어둡게").click()
    expect(ui.page.locator("body")).to_have_css("background-color", "rgb(255, 255, 255)")
    expect(rail).to_have_css("background-color", "rgb(246, 246, 246)")
    expect(status).to_have_css("background-color", "rgb(248, 248, 248)")
    expect(code).to_contain_text("이동 후 저장")
    expect(status.locator(".position")).to_have_text(caret)
    expect(ui.page.locator(".tab-close.modified")).to_have_count(1)
    ui.button("테마 변경 · 시스템").click()
    ui.button("테마 변경 · 밝게").click()
    expect(ui.page.locator("body")).to_have_css("background-color", "rgb(30, 30, 30)")
    expect(rail).to_have_css("background-color", "rgb(34, 34, 36)")
    expect(status).to_have_css("background-color", "rgb(34, 34, 36)")
    # Paste an actual PNG through CodeMirror without replacing the user's system clipboard.
    code.evaluate("""async editor => {
        const png = await new Promise(resolve => document.createElement('canvas').toBlob(resolve));
        const clipboardData = new DataTransfer();
        clipboardData.items.add(new File([png], 'paste.png', {type: 'image/png'}));
        editor.dispatchEvent(new ClipboardEvent('paste', {clipboardData, bubbles:true, cancelable:true}));
    }""")
    # B43. Pasted images have no width suffix. They must stay beside existing text too.
    pasted = code.locator("img.cm-inline-img")
    expect(pasted).to_have_js_property("naturalWidth", 300)
    assert pasted.evaluate("""img => {
        const row = img.closest('.cm-line');
        return row.textContent.includes('이동 후 저장') &&
               Math.abs(row.getBoundingClientRect().top - img.getBoundingClientRect().top) < 1 &&
               Math.abs(row.offsetHeight - img.offsetHeight) < 1;
    }""")
    attached = list((content / "notes/entry.assets").glob("*.png"))
    assert len(attached) == 2 and any(p.stat().st_size > 8 for p in attached)
    props.click()
    title.fill("속성 저장 확인")
    title.press("Enter")
    expect(code).to_contain_text("속성 저장 확인")
    code.press("Control+s")
    ui.button("저장").click()
    expect(body.locator(".preview-body")).to_be_visible()
    expect(props).to_have_attribute("aria-pressed", "false")
    expect(panel).to_have_count(0)
    expect(status.get_by_text("저장됨", exact=True)).to_be_visible()
    expect(ui.page.locator(".tab-close.modified")).to_have_count(0)
    saved = (content / "notes/entry.md").read_text(encoding="utf8")
    assert "속성 저장 확인" in saved and "이동 후 저장" in saved and "entry.assets/" in saved
    assert not (content / "entry.md").exists()
    ui.drag("notes/entry.md", "")
    expect(ui.selected).to_have_attribute("title", "/entry.md")
    assert (content / "entry.assets/sample.png").is_file()
    ui.check_site("http://127.0.0.1:8082/blog/entry/")
    # B50. Switching to Explorer directly must reveal a result in a collapsed folder.
    if ui.item("notes/example.md").is_visible():
        ui.button("notes 접기").click()
    expect(ui.item("notes/example.md")).not_to_be_visible()
    ui.button("검색 보기").click()
    ui.field("본문 검색").fill("예제")
    ui.field("본문 검색").press("Enter")
    ui.page.locator(".result-line").first.click()
    expect(ui.selected).to_have_attribute("title", "/notes/example.md")
    ui.button("탐색기").click()
    expect(ui.item("notes/example.md")).to_be_visible()
    expect(ui.item("notes/example.md")).to_have_attribute("aria-current", "page")
    ui.button("새 폴더").click()
    ui.field("폴더 경로").fill("새폴더")
    ui.button("만들기").click()
    ui.item("새폴더").click(button="right")
    ui.button("이름 변경").click()
    ui.field("이름 변경").fill("정리")
    ui.field("이름 변경").press("Enter")
    ui.item("정리").click(button="right")
    ui.button("삭제").click()
    ui.button("삭제").click()
    expect(ui.item("정리")).to_have_count(0)
    assert not (content / "정리").exists()
    ui.choose("Hugo")
    ui.connected("Hugo")
    ui.find("Hello Hugo")
    expect(ui.button("비밀번호 보호")).to_have_count(0)
    ui.check_site("http://127.0.0.1:1313/entry/")
    ui.drag("entry.md", "notes")
    expect(ui.selected).to_have_attribute("title", "/notes/entry.md")
    ui.check_site("http://127.0.0.1:1313/notes/entry/")
    # B49. The previous keyboard and double-click workflow works from the same document.
    hugo = folder / "hugo/content/notes/entry.md"
    body.get_by_text("Hello Hugo", exact=True).first.dblclick()
    expect(props).to_be_enabled()
    expect(panel).to_have_count(0)
    expect(code).to_be_visible()
    code.press("Control+End")
    ui.page.keyboard.insert_text("\nAutosave")
    expect(status).to_contain_text("변경 사항 있음")
    expect(status).to_contain_text("저장됨", timeout=8000)
    assert "Autosave" in hugo.read_text(encoding="utf8")
    code.press("Control+End")
    ui.page.keyboard.insert_text("\nManual save")
    code.press("Control+s")
    ui.button("저장").click()
    expect(body.locator(".preview-body")).to_be_visible()
    assert "Manual save" in hugo.read_text(encoding="utf8")
    ui.page.locator(".tab-close").click()
    expect(status.locator(".saved")).to_have_count(0)
    expect(props).to_have_count(0)
    ui.check_site("http://127.0.0.1:1313/")
    # B45. A folder and an SSH server share one menu. Both reopen without a start screen.
    ui.choose("연결 추가")
    ui.page.get_by_role("combobox", name="연결 방식").select_option("folder")
    ui.field("연결 이름").fill("기술 노트")
    ui.field("폴더").fill(str(folder / "markdown"))
    ui.button("저장 후 연결").click()
    ui.connected("기술 노트")
    ui.find("일반 문서")
    expect(ui.button("비밀번호 보호")).to_have_count(0)
    expect(ui.button("사이트 보기")).to_have_count(0)
    # B49/B50. Markdown has no post properties. Wrapping stays reachable in the status bar.
    expect(top.locator(".actions button")).to_have_count(0)
    wrap = status.get_by_role("button", name="코드 줄 바꿈")
    expect(wrap).to_have_attribute("aria-pressed", "false")
    wrap.click()
    expect(body.locator(".preview-code-block > div").first).to_have_css("white-space", "pre-wrap")
    body.locator(".preview-body").press("Enter")
    expect(code).to_be_visible()
    expect(top.locator(".actions button")).to_have_count(0)
    expect(body.locator(".cm-codeblock-line").first).to_have_css("white-space", "pre-wrap")
    wrap.click()
    expect(body.locator(".cm-codeblock-line").first).to_have_css("white-space", "pre")
    code.press("Escape")
    expect(body.locator(".preview-body")).to_be_visible()
    ui.register("개발 서버", port)
    expect(ui.page.locator(".transport")).to_have_text("SFTP")
    ui.find("Remote innk")
    ui.check_site("https://remote.example/blog/remote/")


def check_section_folder(ui):
    # B77. Expanding the section must not dismiss the narrow sidebar before choosing a child.
    viewport = ui.page.evaluate("() => ({width: window.innerWidth, height: window.innerHeight})")
    ui.page.set_viewport_size({"width": 620, "height": 480})
    ui.button("탐색기").click()
    folder = ui.item("blog/notes")
    child = ui.item("blog/notes/chapter")
    post = ui.item("blog/notes/chapter/child.md")
    expect(folder).to_have_attribute("aria-expanded", "false")
    folder.click()
    expect(ui.selected).to_have_attribute("title", "/blog/notes/_index.md")
    expect(ui.page.locator(".preview-body")).to_contain_text("Notes introduction")
    expect(child).to_be_visible()
    expect(post).to_have_count(0)
    folder.press("Space")
    expect(child).to_have_count(0)
    expect(ui.selected).to_have_attribute("title", "/blog/notes/_index.md")
    folder.press("Enter")
    expect(child).to_be_visible()
    child.press("Space")
    expect(post).to_be_visible()
    expect(ui.selected).to_have_attribute("title", "/blog/notes/_index.md")
    post.click()
    expect(ui.tree).not_to_be_visible()
    expect(ui.selected).to_have_attribute("title", "/blog/notes/chapter/child.md")
    ui.page.set_viewport_size(viewport)
    expect(ui.tree).to_be_visible()
    ui.button("notes 접기").click()
    ui.button("notes 펼치기").click()
    expect(post).to_be_visible()
    expect(ui.selected).to_have_attribute("title", "/blog/notes/chapter/child.md")
    # Selecting an expanded folder from a different row keeps its children visible.
    child.click()
    expect(post).to_be_visible()
    child.click()
    expect(post).to_have_count(0)
    expect(ui.selected).to_have_attribute("title", "/blog/notes/chapter/child.md")


@contextmanager
def test_workspace():
    tmp = tempfile.TemporaryDirectory(dir=ROOT / "src-tauri/target", prefix="editor-ui-")
    folder = Path(tmp.name).resolve()
    assert folder.parent == BINARY.parents[1].resolve()
    try:
        yield folder
    finally:
        # WebView2 may still finish writing its isolated profile after the app has exited.
        deadline = time.monotonic() + 5
        while True:
            try:
                tmp.cleanup()
                break
            except OSError as error:
                if error.winerror not in (5, 32, 145) or time.monotonic() >= deadline:
                    raise
                time.sleep(0.1)


def main():
    if os.name != "nt" or not BINARY.is_file():
        raise SystemExit("Build the Windows release first (npm run tauri build -- --no-bundle).")
    with test_workspace() as folder:
        seed(folder)
        notes = folder / "legacy/site/content/blog/notes"
        (notes / "_index.md").write_text("---\ntitle: Notes\n---\nNotes introduction", encoding="utf8")
        (notes / "chapter").mkdir()
        (notes / "chapter/child.md").write_text("Child article", encoding="utf8")
        with fixture(folder / "remote") as port, fixture(folder / "legacy") as legacy, sync_playwright() as pw:
            with editor(pw, folder) as ui:
                check_editor(ui, folder, port)
            with editor(pw, folder) as ui:
                ui.connected("개발 서버")
                expect(ui.button("테마 변경 · 어둡게")).to_be_visible()
                ui.button("테마 변경 · 어둡게").click()
                expect(ui.button("테마 변경 · 시스템")).to_be_visible()
                ui.find("Remote innk")
                expect(ui.button("원격 파일 탐색기")).to_be_enabled()
                ui.register("기존 서버", legacy)
                expect(ui.button("플러그인")).to_be_enabled()
                check_section_folder(ui)
                ui.find("Hugo hidden")
                ui.check_site("https://hugo.example/Base/unlisted/blog/hidden/")
                ui.button("숨김 해제").click()
                ui.check_site("https://hugo.example/Base/blog/hidden/")
                ui.button("숨기기").click()
                ui.check_site("https://hugo.example/Base/unlisted/blog/hidden/")
                ui.find("Legacy Hugo")
                ui.check_site("https://hugo.example/Base/blog/old/")
                ui.drag("blog/old.md", "blog/notes")
                expect(ui.selected).to_have_attribute("title", "/blog/notes/old.md")
                ui.check_site("https://hugo.example/Base/blog/notes/old/")
                assert (folder / "legacy/site/content/blog/notes/old.md").is_file()
                ui.choose("기술 노트")
                ui.connected("기술 노트")
            with editor(pw, folder) as ui:
                ui.connected("기술 노트")
                ui.find("일반 문서")
    print("B43, B45-B52, B77, B172 Windows OK - connections, sidebar, folder activation, find scope, find/replace, inline images, code fences, moves, URLs, tabs, saves and theme")


if __name__ == "__main__":
    main()
