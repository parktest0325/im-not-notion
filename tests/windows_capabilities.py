"""B54, CMS-21. Use only disposable content and loopback in the release WebView."""
from contextlib import suppress
import json
import os
import re
import threading

from playwright.sync_api import expect, sync_playwright

from loopback_sftp import Account, fixture
from windows_editor import BINARY, editor, seed, test_workspace


class Tools:
    """Respond to known fixture messages only. Never start a shell or Hugo server."""

    def __init__(self, root):
        self.root = root
        self.created = []
        self.terminal_closed = threading.Event()
        self.errors = []

    def account(self):
        test = self

        class Site(Account):
            def check_channel_pty_request(self, channel, term, width, height, *rest):
                return term == b"xterm-256color" and width > 0 and height > 0

            def check_channel_shell_request(self, channel):
                threading.Thread(target=test.terminal, args=(channel,), daemon=True).start()
                return True

            def check_channel_exec_request(self, channel, command):
                if command == b"echo $HOME":
                    reply = b"/site\n"
                else:
                    names = ("blog/new_file.md", "blog/new_file_1.md", "blog/new_folder/_index.md")
                    allowed = {f"cd '/site' ; hugo new '{name}'".encode(): name for name in names}
                    if command not in allowed:
                        return False
                    name = allowed[command]
                    target = test.root / "site/content" / name
                    target.parent.mkdir(parents=True, exist_ok=True)
                    with target.open("x", encoding="utf8") as file:
                        file.write("---\ntitle: Fixture\ndraft: true\n---\nSection file\n")
                    test.created.append(name)
                    reply = b"created\n"
                threading.Thread(target=test.reply, args=(channel, reply), daemon=True).start()
                return True

        return Site()

    def reply(self, channel, data):
        try:
            channel.sendall(data)
            channel.send_exit_status(0)
        except Exception as error:
            self.errors.append(error)
        finally:
            channel.close()

    def terminal(self, channel):
        try:
            channel.settimeout(10)
            channel.sendall(b"INN-test-terminal\r\n")
            while data := channel.recv(128):
                if b"\x04" in data:
                    break
            self.terminal_closed.set()
        except Exception as error:
            self.errors.append(error)
        finally:
            # The client may close the dedicated SSH transport together with its terminal tab.
            with suppress(EOFError):
                channel.close()


def buttons(ui, remote=False, hugo=False):
    for name, enabled in (("터미널", remote), ("원격 파일 탐색기", remote),
                          ("플러그인", True), (("Hugo" if hugo else "innk") + " 재시작", remote)):
        expect(ui.button(name)).to_be_enabled(enabled=enabled)


def tool_marker(ui, name, state):
    # B78. Check the rendered icon and the inset stripe, including while hovered.
    button = ui.button(name)
    expect(button).to_have_attribute("aria-pressed", "true" if state == "active" else "false")
    if state == "closed":
        expect(button).to_have_css("box-shadow", "none")
        return
    expect(button).to_have_attribute("title", name + (" · 열려 있음" if state == "background" else ""))
    icon, stripe = button.evaluate("b => [getComputedStyle(b).color, getComputedStyle(b).boxShadow]")
    assert "inset" in stripe and "2px" in stripe, (name, stripe)
    for color in (icon, stripe):
        r, g, b = map(int, re.search(r"rgb\((\d+), (\d+), (\d+)\)", color).groups())
        if state == "background":
            assert r == g == b, (name, color)
        else:
            assert b > g > r, (name, color)


def check_tool_markers(ui):
    # B78. A mounted plugin panel may have no tab. Closed tools have no stripe.
    tool_marker(ui, "플러그인", "closed")
    tool_marker(ui, "터미널", "closed")
    ui.button("방문 통계").click()
    ui.button("플러그인").click()
    for theme in ("light", "dark"):
        ui.page.emulate_media(color_scheme=theme)
        expect(ui.page.locator("html")).to_have_css("color-scheme", theme)
        tool_marker(ui, "플러그인", "active")
        ui.button("방문 통계").hover()
        tool_marker(ui, "방문 통계", "background")
    ui.item("entry.md").click()
    tool_marker(ui, "플러그인", "background")
    tool_marker(ui, "방문 통계", "background")
    ui.page.locator(".tab[title='방문 통계']").click()
    tool_marker(ui, "방문 통계", "active")
    ui.page.locator(".tab[title='플러그인']").click(button="middle")
    tool_marker(ui, "플러그인", "closed")
    tool_marker(ui, "방문 통계", "active")
    ui.button("플러그인").click()
    ui.button("플러그인 탭 닫기").click()
    tool_marker(ui, "방문 통계", "active")
    ui.button("방문 통계 탭 닫기").click()
    tool_marker(ui, "방문 통계", "closed")


def properties(ui, kind):
    ui.button("글 속성").click()
    panel = ui.page.locator("aside[aria-label='글 속성']")
    expect(panel).to_be_visible()
    expect(panel.get_by_label("작성일", exact=True)).to_have_attribute("type", "text" if kind == "hugo" else "date")
    expect(panel.get_by_label("초안", exact=True)).to_have_count(int(kind == "hugo"))
    expect(panel.get_by_label("시리즈", exact=True)).to_have_count(int(kind == "post"))
    expect(panel.get_by_role("combobox", name="공개 범위", exact=True)).to_have_count(int(kind != "hugo"))
    ui.button("글 속성").click()
    ui.page.locator(".cm-content").press("Escape")
    expect(ui.page.locator(".preview-body")).to_be_visible()


def switch_during_restart(ui):
    """Mock only the two process commands. No server is restarted by this test."""
    ui.page.evaluate("""() => {
        const original = window.fetch.bind(window);
        window.rebootRequests = [];
        window.fetch = (resource, init) => {
            const url = new URL(resource instanceof Request ? resource.url : resource, location.href);
            if (url.hostname === 'ipc.localhost' && ['/restart_server', '/check_server'].includes(url.pathname)) {
                window.rebootRequests.push({name: url.pathname, scoped: !!JSON.parse(init.body).id});
                return Promise.resolve(new Response("null", {
                    headers: {'Content-Type': 'application/json', 'Tauri-Response': 'ok'}
                }));
            }
            return original(resource, init);
        };
    }""")
    ui.button("Hugo 재시작").click()
    ui.button("재시작").click()
    expect(ui.page.get_by_text("Hugo 시작을 확인하고 있습니다.", exact=True)).to_be_visible()
    ui.choose("innk")
    ui.connected("innk")
    buttons(ui)
    # Let the old 3 s status timer expire so we can detect a stray follow-up.
    ui.page.wait_for_timeout(3150)
    assert ui.page.evaluate("window.rebootRequests") == [{"name": "/restart_server", "scoped": True}]


def check(ui, folder, port, legacy_port, remote, legacy):
    ui.connected("innk")
    buttons(ui)
    ui.item("entry.md").click()
    properties(ui, "post")
    check_tool_markers(ui)
    ui.button("프로젝트").click()
    ui.item("projects/tool.md").click()
    properties(ui, "project")
    ui.choose("Hugo")
    ui.connected("Hugo")
    buttons(ui, hugo=True)
    ui.item("entry.md").click()
    properties(ui, "hugo")
    expect(ui.tree.get_by_role("button", name="이동·이름 변경")).to_be_visible()
    ui.register("개발 서버", port)
    buttons(ui, remote=True)
    # B67. Hiding a tool keeps the PTY and the unsaved editor alive.
    ui.item("remote.md").click()
    ui.page.locator(".preview-body").get_by_text("Remote innk").dblclick()
    code = ui.page.locator(".cm-content")
    code.press("Control+End")
    ui.page.keyboard.insert_text(" unsaved switch")
    expect(ui.page.locator(".tab-close.modified")).to_have_count(1)
    ui.button("터미널").click()
    term = ui.page.get_by_role("tabpanel", name="터미널")
    expect(term.locator(".xterm-rows")).to_contain_text("INN-test-terminal")
    # B175. Close the active PTY from its own input, leaving the draft editor intact.
    term.locator("textarea.xterm-helper-textarea").press("Control+w")
    expect(term.locator(".terminal-container")).to_have_count(0)
    expect(code).to_be_focused()
    expect(code).to_contain_text("unsaved switch")
    assert remote.terminal_closed.wait(timeout=2)
    remote.terminal_closed.clear()
    ui.button("터미널").click()
    expect(term.locator(".xterm-rows")).to_contain_text("INN-test-terminal")
    expect(code).to_be_hidden()
    ui.button("원격 파일 탐색기").click()
    expect(ui.page.get_by_role("tabpanel", name="원격 파일 탐색기")).to_be_visible()
    tool_marker(ui, "터미널", "background")
    tool_marker(ui, "원격 파일 탐색기", "active")
    expect(ui.page.get_by_role("dialog")).to_have_count(0)
    ui.page.locator(".tab[title='터미널']").click()
    expect(term.locator(".xterm-rows")).to_contain_text("INN-test-terminal")
    tool_marker(ui, "터미널", "active")
    tool_marker(ui, "원격 파일 탐색기", "background")
    assert not remote.terminal_closed.is_set()
    ui.item("remote.md").click()
    expect(code).to_be_visible()
    expect(code).to_contain_text("unsaved switch")
    code.press("Control+z")
    expect(ui.page.locator(".tab-close.modified")).to_have_count(0)
    ui.button("터미널").click()
    expect(ui.page.locator(".tab[title='터미널']")).to_have_count(1)
    # The first instance must not close this new terminal.
    ui.page.wait_for_timeout(1150)
    expect(term.locator(".terminal-container")).to_be_visible()
    ui.button("터미널 탭 닫기").click()
    expect(term.locator(".terminal-container")).to_have_count(0)
    assert remote.terminal_closed.wait(timeout=2)
    ui.button("원격 파일 탐색기").click()
    explorer = ui.page.get_by_role("tabpanel", name="원격 파일 탐색기")
    # B65, B67. The menu stays in the explorer. Escape closes only the topmost decision.
    row = explorer.get_by_role("row").filter(has_text="config.toml")
    expect(row).to_be_visible()
    row.click(button="right")
    ui.button("삭제").click()
    decision = ui.page.get_by_role("dialog", name="원격 파일 삭제")
    expect(decision).to_contain_text("/site/config.toml")
    expect(ui.button("취소")).to_be_focused()
    ui.page.keyboard.press("Escape")
    expect(row).to_be_visible()
    assert (folder / "remote/site/config.toml").is_file()
    row.click(button="right")
    explorer.get_by_role("button", name="새 폴더", exact=True).click()
    expect(ui.field("폴더 이름")).to_be_focused()
    ui.page.keyboard.press("Escape")
    explorer.get_by_role("button", name="다운로드 폴더").click()
    expect(ui.field("저장 경로")).to_be_focused()
    ui.button("취소").click()
    ui.button("원격 파일 탐색기 탭 닫기").click()
    tool_marker(ui, "터미널", "closed")
    tool_marker(ui, "원격 파일 탐색기", "closed")
    ui.button("새 글").click()
    dialog = ui.page.get_by_role("dialog", name="새 글")
    dialog.get_by_label("제목").fill("원격 생성")
    dialog.get_by_label("파일 경로").fill("made")
    ui.button("만들기").click()
    expect(ui.selected).to_have_attribute("title", "/made.md")
    post = folder / "remote/site/content/made.md"
    assert "visibility: draft" in post.read_text(encoding="utf8")
    ui.register("기존 서버", legacy_port)
    buttons(ui, remote=True, hugo=True)
    ui.button("플러그인").click()
    expect(ui.page.get_by_role("heading", name="플러그인")).to_be_visible()
    ui.button("플러그인 탭 닫기").click()
    expect(ui.tree.get_by_role("button", name="이동·이름 변경")).to_have_count(0)
    for path in ("blog/new_file.md", "blog/new_file_1.md", "blog/new_folder/_index.md"):
        ui.button("새 폴더" if path.endswith("_index.md") else "새 글").click()
        expect(ui.selected).to_have_attribute("title", "/" + path)
        expect(ui.page.locator(".preview-body")).to_contain_text("Section file")
        assert legacy.created[-1] == path
    expect(ui.button("숨기기")).to_have_count(0)
    ui.item("blog/new_file_1.md").click(button="right")
    ui.button("삭제").click()
    ui.button("삭제").click()
    expect(ui.item("blog/new_file_1.md")).to_have_count(0)
    assert not (legacy.root / "site/content/blog/new_file_1.md").exists()
    assert (legacy.root / "site/content/blog/new_file.md").is_file()
    switch_during_restart(ui)


def main():
    if os.name != "nt" or not BINARY.is_file():
        raise SystemExit("Build the Windows release first.")
    with test_workspace() as folder:
        seed(folder)
        project = folder / "innk/content/projects/tool.md"
        project.parent.mkdir()
        project.write_text("---\ntitle: Project\nvisibility: draft\n---\nTool", encoding="utf8")
        remote, legacy = Tools(folder / "remote"), Tools(folder / "legacy")
        binding = legacy.root / ".inn_server_config.json"
        data = json.loads(binding.read_text(encoding="utf8"))
        data["cms_config"]["hugo_config"]["hugo_cmd_path"] = "hugo"
        binding.write_text(json.dumps(data), encoding="utf8")
        with fixture(remote.root, account=remote.account) as port, \
                fixture(legacy.root, account=legacy.account) as legacy_port, sync_playwright() as pw:
            with editor(pw, folder) as ui:
                check(ui, folder, port, legacy_port, remote, legacy)
            assert not remote.errors and not legacy.errors, (remote.errors, legacy.errors)
    print("B54, B78 Windows OK - fields, tool markers, connection tools, terminal I/O, remote listing, creation, sections, timer cleanup")


if __name__ == "__main__":
    main()
