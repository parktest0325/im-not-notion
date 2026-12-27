"""B169. Isolated Windows INN, real Markdown and SQLite. Never open an external browser."""
from contextlib import closing
from hashlib import sha256
import json
from pathlib import Path
import shlex
import sqlite3
import subprocess
import sys
import threading

from playwright.sync_api import expect, sync_playwright
from loopback_sftp import Account, fixture
from test_visits import DATABASE, ENTRY, OTHER, REPORT, sample
from windows_dialogs import delay_reply
from windows_editor import BINARY, editor, test_workspace
from windows_visits import include, prepare


def exercise(ui):
    page = ui.page
    ui.connected("innk")
    errors = []
    page.on("pageerror", lambda err: errors.append(str(err)))
    page.set_viewport_size(dict(width=1380, height=940))
    panel = page.get_by_role("region", name="방문 분석")
    table = panel.locator("tbody")
    browser = lambda: page.evaluate("window.siteClicks.splice(0)")
    button = lambda label: panel.get_by_role("button", name=label, exact=True)
    entry = table.locator("td.page button", has_text="Rust와 SQLite").first
    moved = table.locator("td.page button", has_text="서버 관리 노트").first
    target = "/projects/한 글/index.md"

    def visits():
        ui.button("방문 통계").click()
        expect(panel).to_be_visible()
        expect(panel).to_have_attribute("aria-busy", "false")

    def opened(path, text):
        expect(ui.selected).to_have_attribute("title", path)
        expect(page.locator(".preview-body")).to_contain_text(text)
        expect(ui.item(path[1:])).to_have_attribute("aria-current", "page")
        assert not browser()

    visits()
    button("지도 접기").click()
    expect(entry).to_be_visible()
    expect(panel.get_by_test_id("page-views")).to_have_text("23")
    # Passive cells and non-article pages never trigger a filter, an editor or a browser.
    for selector in ("button.event", "td.ip .secondary", ".source .secondary", "td.page button:not([data-visit-link])"):
        table.locator(selector).first.click()
    button("유입 경로 · 이전 기록").first.click()
    expect(panel.locator(".filters")).to_have_count(0)
    expect(panel.get_by_test_id("page-views")).to_have_text("23")
    assert not browser()
    button("192.0.2.1").first.click()
    assert browser() == ["https://ipinfo.io/192.0.2.1"]
    button("Google 검색 · news.example").first.press("Enter")
    assert browser() == ["https://www.google.com/search?q=news.example%2Fa%2Fb"]
    expect(panel.locator(".filters")).to_have_count(0)
    include(page, entry)
    expect(panel.locator(".filters")).to_contain_text("/blog/entry/")
    entry.click()
    opened("/entry.md", "본문 확인")
    visits()
    expect(panel.locator(".filters")).to_contain_text("/blog/entry/")
    entry.click()
    opened("/entry.md", "본문 확인")
    expect(page.get_by_role("tab").and_(page.get_by_title("/entry.md", exact=True))).to_have_count(1)
    visits()
    button("필터 초기화").click()
    # Same historical address now contains a different UUID. Follow the old post across sections.
    moved.click()
    opened(target, "이동한 글의 본문")
    visits()
    button("페이지별").click()
    expect(button("페이지별")).to_have_attribute("aria-pressed", "true")
    entry.click()
    opened("/entry.md", "본문 확인")
    visits()
    button("IP별").click()
    expect(button("IP별")).to_have_attribute("aria-pressed", "true")
    moved.click()
    opened(target, "이동한 글의 본문")
    visits()
    panel.get_by_label("통계 기간").select_option("lifetime")
    table.locator("td.page button", has_text="한글").click()
    opened("/entry.md", "본문 확인")
    # B196. Opening a visited page keeps the other document's local edits.
    page.locator(".preview-body").get_by_text("본문 확인").dblclick()
    code = page.locator(".cm-content")
    code.press("End")
    page.keyboard.insert_text(" 미저장")
    visits()
    table.locator("td.page button", has_text="옮긴 문서").click()
    opened(target, "이동한 글의 본문")
    expect(page.get_by_role("dialog", name="저장하지 않은 변경 사항")).to_have_count(0)
    page.locator('.tab[title="/entry.md"]').click()
    expect(code).to_contain_text("본문 확인 미저장")
    code.press("Escape")
    ui.button("저장 안 함").click()
    visits()
    panel.get_by_label("통계 기간").select_option("1")
    table.locator("td.page button", has_text="삭제된 글").click()
    expect(page.get_by_text("현재 사이트에서 방문 기록과 일치하는 글을 찾을 수 없습니다.")).to_be_visible()
    expect(panel).to_be_visible()
    delay_reply(page, "visitor_post")
    moved.click()
    page.wait_for_function("typeof window.releaseReply === 'function'")
    ui.item("figure.md").click()
    opened("/figure.md", "Alpha alpha")
    page.evaluate("window.releaseReply()")
    page.wait_for_timeout(180)
    opened("/figure.md", "Alpha alpha")
    assert not errors, errors


def ssh_check(folder, ui):
    # B169. Check the same fixed script on the real SSH channel. The loopback
    # host runs only the checked-in file and only with the test site's root.
    root = folder / "remote/site"
    with (root / "config.toml").open("a", encoding="utf8") as config:
        config.write(f"\ndatabase='{DATABASE}'\nvisit_details=true\n[features]\nvisits=true\n")
    db = sample(root)
    original = sha256(db.read_bytes()).digest()
    post = root / "content/notes/옮긴 글.md"
    post.parent.mkdir()
    post.write_text(f"---\nid: {ENTRY}\ntitle: 원격 글\n---\nSSH로 연 글", encoding="utf8")
    requests = []

    class TestAccount(Account):
        def check_channel_exec_request(self, channel, command):
            parts = shlex.split(command.decode("utf8").replace("\r\n", "\n"))
            if parts != ["python3", "-I", "-X", "utf8", "-c", REPORT.read_text(encoding="utf8")]:
                return False

            def handle():
                with channel.makefile("rb") as stream:
                    payload = json.load(stream)
                assert payload["root"] == "/site" and payload["content"] == "content"
                requests.append(payload.copy())
                payload["root"] = str(root)
                result = subprocess.run([sys.executable, "-I", "-X", "utf8", str(REPORT)],
                                        input=json.dumps(payload).encode(), capture_output=True, timeout=10)
                channel.sendall(result.stdout)
                channel.send_exit_status(result.returncode)
                channel.close()

            threading.Thread(target=handle, daemon=True).start()
            return True

    with fixture(folder / "remote", account=TestAccount) as port:
        ui.register("통계 원격", port)
        ui.button("방문 통계").click()
        panel = ui.page.get_by_role("region", name="방문 분석")
        expect(panel.get_by_test_id("page-views")).to_have_text("23")
        panel.locator(".rank", has_text="대한민국").click()
        expect(panel.locator(".rank", has_text="Seoul")).to_be_visible()
        expect(panel.get_by_test_id("page-views")).to_have_text("23")
        panel.locator("td.page button", has_text="Rust와 SQLite").first.click()
        expect(ui.selected).to_have_attribute("title", "/notes/옮긴 글.md")
        expect(ui.page.locator(".preview-body")).to_contain_text("SSH로 연 글")
        expect(ui.item("notes/옮긴 글.md")).to_be_visible()
        assert len(requests) == 3
        assert requests[0]["query"] == requests[1]["query"]
        assert requests[1]["map_country"] == "South Korea"
        assert requests[2]["resolve_post"] == {"paths":["entry.md", "entry/index.md"], "id":ENTRY}
        # B170. Persist the condition locally without rotating the SSH login,
        # changing the server's site settings or issuing any extra SSH command.
        client = folder / "INN.local.client.json"
        before = json.loads(client.read_text(encoding="utf8"))
        remote_config = {p:p.read_bytes() for p in (folder / "remote").rglob("*.json")}
        ui.button("방문 통계").click()
        include(ui.page, panel.get_by_role("button", name="192.0.2.1", exact=True).first)
        expect(panel.get_by_test_id("unique-visitors")).to_have_text("1")
        after = json.loads(client.read_text(encoding="utf8"))
        assert after["servers"] == before["servers"]
        assert after["visit_filters"][after["active_server"]]["filters"] == {"ip":"192.0.2.1"}
        assert len(requests) == 4
        ui.button("방문 통계 탭 닫기").click()
        ui.button("방문 통계").click()
        expect(panel.get_by_test_id("unique-visitors")).to_have_text("1")
        assert requests[-1]["query"]["ip"] == "192.0.2.1" and len(requests) == 5
        assert {p:p.read_bytes() for p in (folder / "remote").rglob("*.json")} == remote_config
        assert original == sha256(db.read_bytes()).digest()
        ui.choose("innk")
        ui.connected("innk")


def check(binary=BINARY):
    with test_workspace() as folder, sync_playwright() as pw:
        db = prepare(folder, binary)
        content = folder / "innk/content"
        moved = content / "projects/한 글/index.md"
        moved.parent.mkdir(parents=True)
        moved.write_text(f"---\nid: {OTHER}\ntitle: 옮긴 문서\nvisibility: private\n---\n이동한 글의 본문", encoding="utf8")
        (content / "notes/guide.md").write_text(
            "---\nid: 6a7e77ea-a8f6-461b-b38f-9ef9a6d354b0\ntitle: 같은 주소의 새 글\n---\n다른 글", encoding="utf8")
        with closing(sqlite3.connect(db)) as con:
            con.executescript("""
            ALTER TABLE visit_log ADD COLUMN client TEXT;
            ALTER TABLE visit_log ADD COLUMN referrer TEXT;
            ALTER TABLE visit_log ADD COLUMN referrer_url TEXT;
            UPDATE visit_log SET client='browser';
            UPDATE visit_log SET referrer='https://news.example:8888',
                referrer_url='https://news.example:8888/a/b?q=private#extra' WHERE id=1;
            UPDATE visit_log SET post_id='b5564571-0012-4daf-8de4-a770da78867c',title='삭제된 글',
                path='/blog/gone/' WHERE id=5;
            """)
        def state():
            return {p: sha256(p.read_bytes()).digest() for p in [db, *content.rglob("*.md")]}
        original = state()
        with editor(pw, folder) as ui:
            exercise(ui)
            ssh_check(folder, ui)
        assert original == state()
    print("B169 OK - browser targets, preserved queries, local/SSH files, moved IDs, deleted post, unsaved and stale results")


if __name__ == "__main__":
    check(*(Path(arg).resolve() for arg in sys.argv[1:]))
