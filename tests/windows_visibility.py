"""B69. Check the real INN editor against local, SFTP and optional live innk rendering."""
import argparse
import contextlib
import http.client
import html
import json
import shutil
import socket
import subprocess
import time
import tomllib
from pathlib import Path
from urllib.parse import urlencode

from playwright.sync_api import expect, sync_playwright

from loopback_sftp import fixture
from windows_editor import editor, seed, test_workspace

SOURCE = ("---\r\nid: 5ed94156-a9d1-40a9-8a0c-0432425404c1\r\ntitle: VisibilityNeedle\r\n"
          "date: 2026-12-10\r\nvisibility: public # keep\r\n---\r\nLocalFixtureBody\r\n")


@contextlib.contextmanager
def live(root, repo):
    if not repo:
        yield None
        return
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    shutil.copytree(repo / "themes/default", root / "themes/default")
    preview = tomllib.loads((repo / "docs/preview.toml").read_text(encoding="utf8"))
    (root / "config.toml").write_text(
        f'listen="127.0.0.1:{port}"\nbase_url="http://127.0.0.1:{port}"\n'
        'content_dir="published"\nsite_title="INN QA"\ntheme="default"\nhot_reload=true\n'
        'post_password_hash=' + json.dumps(preview["post_password_hash"]) + '\n', encoding="utf8")
    with subprocess.Popen([repo / "target/release/innk.exe", "serve", "--config", "config.toml"],
                          cwd=root, creationflags=subprocess.CREATE_NO_WINDOW) as process:
        try:
            for _ in range(100):
                if process.poll() is not None:
                    raise RuntimeError("innk exited during startup")
                try:
                    with socket.create_connection(("127.0.0.1", port), timeout=0.5):
                        break
                except OSError:
                    time.sleep(0.1)
            yield port
        finally:
            process.terminate()
            process.wait(timeout=10)


def rendered(port, hidden, protected):
    if not port:
        return

    def request(path, password=None, status=200):
        conn = http.client.HTTPConnection("127.0.0.1", port, timeout=8)
        try:
            if password is None:
                conn.request("GET", path)
            else:
                conn.request("POST", path, urlencode({"password": password}),
                             {"Content-Type": "application/x-www-form-urlencoded"})
            reply = conn.getresponse()
            assert reply.status == status, (path, reply.status)
            text = reply.read().decode("utf8")
            assert "$argon2" not in text
            return html.unescape(text)
        finally:
            conn.close()

    url = "/blog/sample/"
    for _ in range(50):
        if ("VisibilityNeedle" in request("/blog/")) != hidden:
            break
        time.sleep(0.1)
    for path in ("/blog/", "/blog/?q=VisibilityNeedle", "/rss.xml", "/sitemap.xml"):
        listing = request(path)
        listed = not hidden and not (protected and path == "/sitemap.xml")
        assert (url in listing) == listed, (path, hidden)
        if hidden or protected:
            assert "LocalFixtureBody" not in listing
    assert ("LocalFixtureBody" in request(url)) != protected
    if protected:
        assert "LocalFixtureBody" not in request(url, "bad", 403)
        assert "LocalFixtureBody" in request(url, "P@ssw0rd")
        assert "LocalFixtureBody" not in request(url)


def exercise(ui, file, port, protected):
    row = ui.item("sample.md")
    expect(row).not_to_contain_text("숨김")
    row.click()
    before = file.read_bytes()
    rendered(port, False, protected)
    ui.button("숨기기").click()
    expect(row).to_contain_text("숨김")
    expect(ui.button("숨김 해제")).to_be_enabled()
    assert file.read_bytes() == before.replace(b"public #", b'"private" #')
    rendered(port, True, protected)
    ui.button("목록 새로고침").click()
    expect(row).to_contain_text("숨김")
    ui.button("검색 보기").click()
    box = ui.field("본문 검색")
    box.fill("LocalFixtureBody")
    box.press("Enter")
    expect(ui.page.locator(".result-file")).to_contain_text("숨김")
    ui.button("검색 닫기").click()
    ui.page.locator(".preview-body").get_by_text("LocalFixtureBody").dblclick()
    code = ui.page.locator(".cm-content")
    expect(code).to_contain_text('"private"')
    ui.button("숨김 해제").click()
    expect(code).to_contain_text('"public"')
    expect(row).not_to_contain_text("숨김")
    assert file.read_bytes() == before.replace(b"public #", b'"public" #')
    rendered(port, False, protected)
    code.press("Escape")
    ui.item("draft.md").click()
    expect(ui.item("draft.md")).to_contain_text("초안")
    expect(ui.button("초안")).to_be_disabled()
    ui.button("글 속성").click()
    ui.page.get_by_role("combobox", name="공개 범위").select_option("private")
    expect(ui.item("draft.md")).to_contain_text("숨김", timeout=8500)
    expect(ui.button("숨김 해제")).to_be_enabled()
    ui.button("글 속성").click()
    ui.page.locator(".cm-content").press("Escape")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--innk", type=Path, help="innk checkout with target/release/innk.exe")
    repo = parser.parse_args().innk
    with test_workspace() as folder:
        seed(folder)
        root = folder / "innk"
        (root / "published").mkdir()
        (root / "config.toml").write_text('content_dir="published"\nbase_url="https://innk.example/"')
        local = root / "published/sample.md"
        remote = folder / "remote/site/content/sample.md"
        for file in (local, remote):
            file.write_bytes(SOURCE.encode())
            file.with_name("draft.md").write_bytes(SOURCE.replace("public", "draft").replace(
                "VisibilityNeedle", "Draft").replace("5ed94156", "1ed94156").replace(
                "LocalFixtureBody", "NotYetPublished").encode())
        with fixture(folder / "remote") as ssh, sync_playwright() as pw:
            with live(root, repo) as port, editor(pw, folder) as ui:
                ui.connected("innk")
                exercise(ui, local, port, False)
                if repo:
                    local.write_bytes(SOURCE.replace("date: ", "protected: true\r\ndate: ").encode())
                    ui.item("sample.md").click()
                    expect(ui.page.locator(".preview-body")).to_contain_text("protected: true")
                    local.with_name("draft.md").write_bytes(local.with_name("draft.md").read_bytes().replace(
                        b'"private"', b'"draft"'))
                    ui.button("목록 새로고침").click()
                    exercise(ui, local, port, True)
                ui.register("개발 서버", ssh)
                exercise(ui, remote, None, False)
        print("B69 OK - local and SFTP state, search, revision, drafts, properties" +
              (", live GET / POST / search / RSS / sitemap" if repo else ""))


if __name__ == "__main__":
    main()
