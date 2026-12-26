"""B57. Windows release, two TOML sites and the real Python plugins. No SSH or cron.

Build the editor first. Uses the WebView2 helpers from windows_editor.py.
"""
import argparse
from contextlib import closing
import hashlib
import os
from pathlib import Path
import shutil
import sqlite3
import tarfile

from playwright.sync_api import expect, sync_playwright
from windows_editor import BINARY, ROOT, editor, seed, test_workspace


def prepare(folder, plugins):
    seed(folder)
    for name in ("blog-backup", "verify-image-link"):
        shutil.copytree(plugins / name, folder / "plugins" / name,
                        ignore=shutil.ignore_patterns(".*", "__pycache__"))
    # This legacy SSH manifest must not even offer installation on a PC.
    legacy = folder / "plugins/remote-only"
    legacy.mkdir()
    (legacy / "plugin.json").write_text(
        '{"name":"remote-only","entry":"main.py","description":"","version":"1",'
        '"triggers":[{"type":"manual","content":{"label":"SSH","input":[]}}]}')
    (folder / "hugo/hugo.toml").write_text('staticDir = "media"\n', encoding="utf8")
    (folder / "hugo/media/gallery").mkdir(parents=True)
    (folder / "hugo/media/gallery/한 글.png").write_bytes(b"hugo")
    (folder / "hugo/content/entry.md").write_text(
        "![그림](/gallery/한%20글.png)\n![missing](/bad.png)\n", encoding="utf8")
    (folder / "innk/config.toml").write_text(
        'content_dir="content"\ndatabase="site.sqlite3"\ntheme="test"\n', encoding="utf8")
    for name in ("innk", "hugo"):
        (folder / name / "themes/test").mkdir(parents=True)
        (folder / name / "themes/test/index.html").write_text(name)


def select_directory(ui, path):
    # Replace just the native folder picker. The download command copies the real archive.
    path.mkdir(parents=True)
    ui.page.evaluate("""path => {
        const fetch = window.fetch.bind(window);
        window.fetch = (resource, init) => {
            const url = new URL(resource instanceof Request ? resource.url : resource, location.href);
            if (url.hostname === 'ipc.localhost' && decodeURIComponent(url.pathname) === '/plugin:dialog|open') {
                if (!JSON.parse(init.body).options.directory) throw Error('Expected folder picker');
                window.fetch = fetch;
                return Promise.resolve(new Response(JSON.stringify(path), {
                    headers: {'Content-Type': 'application/json', 'Tauri-Response': 'ok'}
                }));
            }
            return fetch(resource, init);
        };
    }""", str(path))


def card(ui, name):
    return ui.page.locator(".plugin-card").filter(has=ui.page.get_by_text(name, exact=True))


def install(ui, name):
    target = card(ui, name)
    target.get_by_role("button", name="설치", exact=True).click()
    expect(target.get_by_title("사용 중지")).to_be_visible()
    expect(target.locator(".sync-warn")).to_have_count(0)


def open_plugins(ui, name):
    ui.connected(name)
    ui.button("플러그인").click()
    expect(ui.page.locator(".plugin-card")).to_have_count(2)
    expect(ui.page.get_by_text("remote-only", exact=True)).to_have_count(0)
    # B183. Cron controls are local to each plugin. The Vim switch is independent.
    for switch in ui.page.locator(".plugin-card").get_by_role("switch").all():
        expect(switch).to_be_disabled()


def verify(ui, name, expected):
    ui.button("Verify Image Links").click()
    ui.button("실행").click()
    expect(ui.page.locator(".result-body")).to_contain_text(expected)
    print(name, ui.page.locator(".result-body").inner_text().strip().splitlines()[0])
    ui.page.locator(".popup-content").filter(has=ui.page.locator(".result-body")).locator(".popup-close").click()


def backup(ui, folder, name):
    ui.button("Backup Now").click()
    expect(ui.page.locator("#include_git")).to_have_count(int(name == "Hugo"))
    if name == "Hugo":
        ui.page.locator("#include_git").uncheck()
    expect(ui.page.locator("#include_themes")).to_be_checked()
    ui.page.locator("#keep").fill("0")
    ui.button("실행").click()
    item = ui.page.locator(".dl-name")
    expect(item).to_have_count(1, timeout=20000)
    filename = item.inner_text()
    path = folder / "INN.plugins"
    installed = list(path.glob(name.lower() + "-*/data/blog-backup/" + filename))
    assert len(installed) == 1 and installed[0].is_file(), installed
    ui.page.get_by_role("dialog", name="파일 다운로드").get_by_role("button", name="닫기", exact=True).click()
    ui.button("Download Backups").click()
    expect(item).to_have_count(1)
    expect(item).to_have_text(filename)
    downloads = folder / "downloads" / name
    select_directory(ui, downloads)
    ui.button("다운로드 (1)").click()
    expect(ui.page.get_by_text("파일 1개를 다운로드했습니다.", exact=True).last).to_be_visible(timeout=10000)
    # A previous site's success toast can still be on screen. Wait for this batch too.
    expect(ui.page.get_by_role("dialog", name="파일 다운로드")).to_have_count(0, timeout=10000)
    result = downloads / filename
    assert result.read_bytes() == installed[0].read_bytes()
    print(name, "backup downloaded", filename, result.stat().st_size, "bytes")
    return result


def check_archive(folder, name, file):
    dest = folder / "restore" / name
    with tarfile.open(file) as archive:
        archive.extractall(dest, filter="data")
    root = dest if name == "innk" else dest / "hugo"
    assert (root / "themes/test/index.html").read_text() == name.lower()
    assert (root / "content/entry.md").read_bytes() == (folder / name.lower() / "content/entry.md").read_bytes()
    if name == "Hugo":
        assert (root / "media/gallery/한 글.png").read_bytes() == b"hugo"
    else:
        with closing(sqlite3.connect((root / "site.sqlite3").as_uri() + "?mode=ro", uri=True)) as copy:
            assert copy.execute("pragma integrity_check").fetchone() == ("ok",)
            assert copy.execute("select * from comments").fetchall() == [("글", "보존")]


def exercise(ui, folder):
    for name, expected in [("innk", "4 files · ok 2 · missing 0"), ("Hugo", "1 files · ok 1 · missing 1")]:
        if name == "Hugo":
            ui.choose(name)
        open_plugins(ui, name)
        install(ui, "verify-image-link")
        install(ui, "blog-backup")
        expect(ui.page.get_by_role("switch", name="Weekly backup")).to_be_disabled()
        verify(ui, name, expected)
        check_archive(folder, name, backup(ui, folder, name))
        ui.button("플러그인 탭 닫기").click()
    ui.choose("innk")
    open_plugins(ui, "innk")
    plugin = card(ui, "blog-backup")
    plugin.get_by_title("사용 중지").click()
    expect(ui.button("Backup Now")).to_have_count(0)
    plugin.get_by_title("설치본 업데이트").click()
    expect(plugin.get_by_title("사용 설정")).to_be_visible()
    plugin.get_by_title("사용 설정").click()
    expect(ui.button("Backup Now")).to_be_visible()
    plugin.get_by_role("button", name="제거").click()
    modal = ui.page.get_by_role("dialog", name="플러그인 제거")
    expect(modal.get_by_role("button", name="취소")).to_be_focused()
    modal.get_by_role("button", name="제거", exact=True).click()
    expect(plugin.get_by_role("button", name="설치", exact=True)).to_be_visible()
    install(ui, "blog-backup")
    ui.button("Download Backups").click()
    expect(ui.page.locator(".dl-name")).to_have_count(1)
    assert len(list((folder / "INN.plugins").glob("*/data/blog-backup/*.tar.gz"))) == 2


def snapshot(folder):
    return {file: hashlib.sha256(file.read_bytes()).digest()
            for name in ("innk", "hugo") for file in (folder / name).rglob("*")
            if file.is_file() and not file.name.startswith("site.sqlite3")}


def main():
    if os.name != "nt" or not BINARY.is_file():
        raise SystemExit("Build the Windows release first.")
    parser = argparse.ArgumentParser()
    parser.add_argument("--plugins", type=Path, default=ROOT.parent / "im-not-notion-plugins")
    args = parser.parse_args()
    with test_workspace() as folder:
        prepare(folder, args.plugins)
        before = snapshot(folder)
        with closing(sqlite3.connect(folder / "innk/site.sqlite3")) as db, sync_playwright() as pw:
            db.executescript("pragma journal_mode=WAL; create table comments(post, body);"
                             "insert into comments values('글','보존');")
            with editor(pw, folder) as ui:
                exercise(ui, folder)
        assert before == snapshot(folder)
    print("B57 Windows OK - per-site installs, manual checks, live backup, download and restore")


if __name__ == "__main__":
    main()
