"""B73, B188. Archive with the local plugin, inspect the served data, then cancel and confirm removal."""
import argparse
import base64
from html import unescape
import re
from pathlib import Path
import shutil
import sys
import time
from urllib.error import HTTPError
from urllib.request import urlopen
from urllib.parse import unquote_to_bytes
import zipfile

from playwright.sync_api import expect, sync_playwright

from windows_editor import BINARY, editor, test_workspace
from windows_local_plugins import install


def wait_for(port, path, expected):
    last = ""
    for _ in range(70):
        try:
            with urlopen(f"http://127.0.0.1:{port}" + path, timeout=3) as response:
                data = response.read()
            if expected in data:
                return data
            last = f"{len(data)} bytes"
        except HTTPError as error:
            last = str(error)
        time.sleep(0.2)
    raise AssertionError((path, last))


def close_result(ui, title):
    body = ui.page.locator(".result-body")
    try:
        expect(body).to_contain_text(title, timeout=15000)
    except AssertionError:
        print(ui.page.locator("body").inner_text()[-660:])
        raise
    ui.page.locator(".popup-content").filter(has=body).locator(".popup-close").click()


def check_archive_access(port, post, archive, image, url, *, base="notes/testing-notes", title="Testing & Notes"):
    """B181. Use only the disposable test copy. Verify real GET, POST, image and RSS responses."""
    from tools.local_preview.sites import fetch

    path = f"/blog/archive/{base}/"
    original = post.read_bytes()
    assert original.count(b'visibility: "private"') == 1
    offline = archive.read_bytes()
    marker = "/_inn/snapshot/"

    def set_access(fields):
        temp = post.with_name(".test-article.tmp")
        temp.write_bytes(original.replace(b'visibility: "private"', fields))
        temp.replace(post)

    def listing(public):
        for resource in ["/blog/", "/rss.xml"]:
            text = unescape(fetch(port, resource).decode("utf8"))
            assert (path in text) is public and (title in text) is public
            assert marker not in text and "data:application/octet-stream" not in text

    def attachments(password=None):
        # B188. A real browser would send each ticket only to its own path.
        from http.cookiejar import CookieJar
        from urllib.parse import urlencode
        from urllib.request import build_opener, HTTPCookieProcessor

        client = build_opener(HTTPCookieProcessor(CookieJar()))
        origin = f"http://127.0.0.1:{port}"
        data = urlencode({"password": password}).encode() if password else None
        with client.open(origin + path, data, timeout=5) as response:
            body = unescape(response.read().decode("utf8"))
        assert url in body and image.name in body and "보관본 열기" in body
        assert 'download="snapshot.html"' not in body and "data:application/octet-stream" not in body
        picture, = re.findall(r'<img src="(/images/[^"]+)"', body)
        copy, = re.findall(r'target="_blank" rel="noopener noreferrer" href="(/_inn/snapshot/[^"]+)"', body)
        for endpoint, expected in [(picture, image.read_bytes()), (copy, offline)]:
            fetch(port, endpoint, 404)
            with client.open(origin + endpoint, timeout=5) as response:
                assert response.read() == expected
                if endpoint == copy:
                    assert response.headers.get_content_type() == "text/html"
                    assert response.headers["Content-Disposition"] == "inline"
                    assert "sandbox" in response.headers["Content-Security-Policy"]

    try:
        listing(False)
        attachments()
        set_access(b"visibility: public\nprotected: true")
        for html in [fetch(port, path), fetch(port, path, 403, "incorrect")]:
            assert marker.encode() not in html and url.encode() not in html and image.name.encode() not in html
        attachments("P@ssw0rd")
        set_access(b"visibility: draft")
        assert marker.encode() not in fetch(port, path, 404)
        listing(False)
        set_access(b"visibility: public")
        public = unescape(fetch(port, path).decode("utf8"))
        src, = re.findall(r'<img src="(/images/[^"]+)"', public)
        assert fetch(port, src) == image.read_bytes()
        copy, = re.findall(r'href="(/_inn/snapshot/[^"]+)"', public)
        assert fetch(port, copy) == offline
        listing(True)
    finally:
        post.write_bytes(original)
    listing(False)
    fetch(port, src, 404)
    fetch(port, copy, 404)
    print("B181/B188 OK - article, permissions, password, image, inline HTML and feed")


def b184_authenticated(ui, root, engine, port):
    """B184. Use a disposable account fixture. Never read the user's browser data."""
    from session_fixture import AUTH, COOKIE, HEADER, PIXEL, REQUEST, member_site

    with member_site() as site:
        url = site.url + "/redirect"
        dialog = ui.page.get_by_role("dialog", name="Archive URL")
        optional = dialog.get_by_role("button", name="로그인 정보 (선택)")
        secret = dialog.locator("#document_cookie")
        host = dialog.locator("#cookie_domain")
        run = dialog.get_by_role("button", name="실행", exact=True)
        base = "testing/member-notes"
        if engine == "Hugo":
            post = root / f"content/archive/{base}.md"
            archive = root / f"static/snapshot/{base}/index.html"
        else:
            post = root / f"content/archive/{base}/index.md"
            archive = post.with_name("snapshot.html")

        def open_inputs():
            ui.button("Archive URL").click()
            expect(optional).to_have_attribute("aria-expanded", "false")
            expect(secret).to_have_count(0)
            dialog.locator("#url").fill(url)
            dialog.locator("#category").fill("testing")
            optional.click()
            expect(secret).to_have_value("")
            expect(secret).to_have_css("-webkit-text-security", "disc")

        open_inputs()
        secret.fill(REQUEST)
        host.fill("images.example.org")
        optional.click()
        expect(secret).to_have_count(0)
        optional.click()
        expect(secret).to_have_value("")
        expect(host).to_have_value("")
        expect(dialog.locator("#url")).to_have_value(url)
        if engine == "Hugo":
            secret.fill(REQUEST)
            run.click()
            confirm = ui.page.get_by_role("dialog", name="로그인한 페이지 공개 보관")
            cancel = confirm.get_by_role("button", name="취소")
            expect(cancel).to_be_focused()
            cancel.click()
            expect(dialog).not_to_be_visible()
            assert not site.seen and not post.exists() and not archive.parent.exists()
            open_inputs()
        else:
            secret.fill("sid=expired")
            run.click()
            expect(dialog.locator("p.failure")).to_contain_text("로그인")
            expect(secret).to_have_value("")
            expect(run).to_be_disabled()
            assert not post.exists() and not archive.exists()
            dialog.get_by_role("button", name="취소").click()
            open_inputs()
        secret.fill(REQUEST)
        expect(secret).to_have_value(REQUEST)
        expect(run).to_be_enabled()
        run.click()
        if engine == "Hugo":
            expect(confirm).to_be_visible()
            assert not post.exists() and not archive.parent.exists()
            confirm.get_by_role("button", name="확인").click()
        close_result(ui, "Member notes")
        assert site.third_party and all("cookie" not in h and "authorization" not in h
                                        and "x-article-key" not in h for _, h in site.third_party)
        image, = (archive.parent / "images").glob("web-*.png")
        assert image.read_bytes() == PIXEL and "회원 본문".encode() in archive.read_bytes()
        for path in [post, archive, image]:
            assert not any(key.encode() in path.read_bytes() for key in [COOKIE, AUTH, HEADER])
        if engine == "Hugo":
            wait_for(port, f"/archive/{base}/", f"/snapshot/{base}/".encode())
            wait_for(port, f"/snapshot/{base}/", "회원 본문".encode())
            # B184. Wait for parent-folder events as well as the first successful rebuild.
            time.sleep(1.4)
            with urlopen(f"http://127.0.0.1:{port}/archive/{base}/", timeout=3) as response:
                assert f"/snapshot/{base}/".encode() in response.read()
        else:
            check_archive_access(port, post, archive, image, url, base=base, title="Member notes")
        open_inputs()
        dialog.get_by_role("button", name="취소").click()
    print("B184 OK", engine, "masked request, retry, original, scoped assets, visibility and confirmation")


def exercise(ui, folder, engine, port, url):
    root = folder / engine.lower()
    ui.connected(engine)
    ui.button("플러그인").click()
    install(ui, "wayback")
    ui.button("Archive URL").click()
    ui.page.locator("#url").fill(url)
    ui.page.locator("#category").fill("notes")
    ui.page.locator("#tags").fill("tech, 노트")
    ui.button("실행").click()
    close_result(ui, "Testing & Notes")
    base = "notes/testing-notes"
    if engine == "Hugo":
        post = root / f"content/archive/{base}.md"
        archive = root / f"static/snapshot/{base}/index.html"
        wait_for(port, f"/archive/{base}/", f"/snapshot/{base}/".encode())
        wait_for(port, f"/snapshot/{base}/", b"Offline demo")
    else:
        post = root / f"content/archive/{base}/index.md"
        archive = post.with_name("snapshot.html")
        wait_for(port, f"/blog/archive/{base}/", b"/_inn/snapshot/")
        for path in ["/blog/", "/rss.xml"]:
            with urlopen(f"http://127.0.0.1:{port}" + path, timeout=3) as response:
                assert b"testing-notes" not in response.read()
    # B181. A separate local image and the original link remain usable alongside the offline copy.
    image, = (archive.parent / "images").glob("web-*.png")
    article = post.read_text(encoding="utf8")
    assert f"[원문]({url})" in article and image.name in article and "data:image/" not in article
    assert base64.b64encode(image.read_bytes()) in archive.read_bytes()
    assert b"data:image/png" in archive.read_bytes() and b"#123456" in unquote_to_bytes(archive.read_bytes())
    if engine == "innk":
        check_archive_access(port, post, archive, image, url)
    for confirm in [False, True]:
        ui.button("Manage Archives").click()
        dialog = ui.page.get_by_role("dialog", name="보관본 관리")
        dialog.get_by_role("checkbox").check(timeout=8000)
        dialog.get_by_role("button", name="제출").click()
        modal = ui.page.get_by_role("dialog", name="보관본 1개 삭제")
        expect(modal.get_by_role("button", name="취소")).to_be_focused()
        modal.get_by_role("button", name="확인" if confirm else "취소").click()
        if confirm:
            close_result(ui, base)
        else:
            expect(ui.page.get_by_text("삭제를 취소했습니다.", exact=True).last).to_be_visible()
        assert post.exists() == archive.exists() == image.exists() == (not confirm)
    b184_authenticated(ui, root, engine, port)
    ui.button("플러그인 탭 닫기").click()
    print("B73 OK", engine, "rendered snapshot, cancel and confirm in the desktop application")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("innk", type=Path)
    parser.add_argument("--monolith", type=Path, required=True)
    parser.add_argument("--plugins", type=Path, default=Path(__file__).resolve().parents[2] / "im-not-notion-plugins")
    args = parser.parse_args()
    sys.path[:0] = [str(args.innk.resolve()), str(args.plugins / "tests")]
    from tools.local_preview.check import ARCHIVE, configure, run
    from test_wayback import fixture

    with test_workspace() as folder, fixture() as url:
        with zipfile.ZipFile(ARCHIVE) as file:
            file.extractall(folder)
        shutil.copy2(BINARY, folder / "INN.local.exe")
        shutil.copy2(args.monolith, folder / "bin/monolith.exe")
        hugo, innk, _ = configure(folder)
        try:
            run(folder, "Servers")
            with sync_playwright() as pw, editor(pw, folder) as ui:
                previous = ui.menu.inner_text().strip()
                for engine, port in [("innk", innk), ("Hugo", hugo)]:
                    if engine != previous:
                        ui.choose(engine)
                    exercise(ui, folder, engine, port, url)
                    previous = engine
        finally:
            run(folder, "Stop")


if __name__ == "__main__":
    main()
