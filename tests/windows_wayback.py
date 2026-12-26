"""B73. Archive with the local plugin, inspect the served data, then cancel and confirm removal."""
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


def check_archive_access(port, post, archive, image, url):
    """B181. Use only the disposable test copy. Verify real GET, POST, image and RSS responses."""
    from tools.local_preview.sites import fetch

    path = "/blog/archive/notes/testing-notes/"
    original = post.read_bytes()
    assert original.count(b'visibility: "private"') == 1
    offline = base64.b64encode(archive.read_bytes())

    def set_access(fields):
        temp = post.with_name(".test-article.tmp")
        temp.write_bytes(original.replace(b'visibility: "private"', fields))
        temp.replace(post)

    def listing(public):
        for resource in ["/blog/", "/rss.xml"]:
            text = unescape(fetch(port, resource).decode("utf8"))
            assert (path in text) is public and ("Testing & Notes" in text) is public
            assert offline.decode() not in text

    def private_image(html):
        body = unescape(html.decode("utf8"))
        assert url in body and image.name in body and offline.decode() in body
        path, = re.findall(r'<img src="(/images/[^"]+)"', body)
        fetch(port, path, 404)
        return path

    try:
        listing(False)
        private_image(fetch(port, path))
        set_access(b"visibility: public\nprotected: true")
        for html in [fetch(port, path), fetch(port, path, 403, "incorrect")]:
            assert offline not in html and url.encode() not in html and image.name.encode() not in html
        private_image(fetch(port, path, 200, "P@ssw0rd"))
        set_access(b"visibility: draft")
        assert offline not in fetch(port, path, 404)
        listing(False)
        set_access(b"visibility: public")
        public = unescape(fetch(port, path).decode("utf8"))
        src, = re.findall(r'<img src="(/images/[^"]+)"', public)
        assert fetch(port, src) == image.read_bytes()
        listing(True)
    finally:
        post.write_bytes(original)
    listing(False)
    fetch(port, src, 404)
    print("B181 OK - real archive article, permissions, password, image and feed")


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
        wait_for(port, f"/blog/archive/{base}/", base64.b64encode(archive.read_bytes()))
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
