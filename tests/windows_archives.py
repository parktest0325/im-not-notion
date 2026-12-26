"""B180–B183. Disposable settings, virtual sections and local Git preferences in WebView2."""
import json
from pathlib import Path
import shutil
import sys

from windows_editor import BINARY, editor, expect, fixture, seed, sync_playwright, test_workspace
from windows_local_plugins import install
from windows_wayback import close_result


def edit(ui, name):
    ui.button("연결 관리").click()
    ui.button(name + " 수정").click()
    ui.button("사이트").click()
    expect(ui.button("섹션 추가")).to_be_enabled()


def save(ui, name):
    ui.button("저장 후 연결").click()
    expect(ui.button("저장 후 연결")).to_have_count(0)
    ui.connected(name)


def add(ui, number, folder, label):
    ui.button("섹션 추가").click()
    ui.field(f"섹션 경로 {number}").fill(folder)
    ui.field(f"섹션 이름 {number}").fill(label)


def seed_archive(site):
    folder = site / "content/archive"
    (folder / "web").mkdir(parents=True)
    (folder / "git").mkdir()
    for path in ["web/page.md", "git/source.md"]:
        (folder / path).write_text(f"---\ntitle: Test\nvisibility: private\n---\n{path}", encoding="utf8")


def groups(ui, name, site, url=None, legacy=False):
    original = {f: f.read_bytes() for f in site.rglob("*") if f.is_file()}
    edit(ui, name)
    # B186. Imported roots are already visible and use the same controls.
    roots = ["blog"] if legacy else ["."] if name == "Hugo" else [".", "projects"]
    for i, path in enumerate(roots, 1):
        expect(ui.field(f"섹션 경로 {i}")).to_have_value(path)
    n = len(roots) + 1
    add(ui, n, "archive/git", "소스 코드")
    add(ui, n + 1, "archive", "아카이브")
    ui.button(f"섹션 위로 {n + 1}").click()
    expect(ui.field(f"섹션 경로 {n}")).to_have_value("archive")
    save(ui, name)
    headers = ui.tree.locator(".section-name")
    expect(ui.button("아카이브")).to_be_visible()
    expect(ui.button("소스 코드")).to_be_visible()
    assert headers.all_inner_texts()[-2:] == ["아카이브", "소스 코드"]
    expect(ui.item("archive")).to_have_count(0)
    ui.button("아카이브").click()
    expect(ui.item("archive/git")).to_have_count(0)
    ui.item("archive/web").click()
    ui.item("archive/web/page.md").click()
    expect(ui.selected).to_have_attribute("title", "/archive/web/page.md")
    if url:
        ui.check_site(url + "archive/web/page/")
    ui.button("소스 코드").click()
    ui.item("archive/git/source.md").click()
    expect(ui.selected).to_have_attribute("title", "/archive/git/source.md")
    if url:
        ui.check_site(url + "archive/git/source/")
    edit(ui, name)
    expect(ui.field(f"섹션 이름 {n}")).to_have_value("아카이브")
    expect(ui.field(f"섹션 경로 {n + 1}")).to_have_value("archive/git")
    ui.button(f"섹션 제거 {n + 1}").click()
    save(ui, name)
    expect(ui.button("소스 코드")).to_have_count(0)
    if ui.button("아카이브").get_attribute("aria-expanded") == "false":
        ui.button("아카이브").click()
    expect(ui.item("archive/git")).to_be_visible()
    assert all(f.read_bytes() == data for f, data in original.items())
    if legacy:
        prefs = json.loads((site.parent / ".inn_server_config.json").read_text(encoding="utf8"))
        assert prefs["cms_config"]["hugo_config"]["content_paths"] == ["blog"]
        assert prefs["cms_config"]["explorer_sections"] == [
            {"folder": "blog", "label": "blog"}, {"folder": "archive", "label": "아카이브"}]
    print("B180 OK", name)


def settings(ui, folder):
    ui.button("플러그인").click()
    install(ui, "wayback")
    url = "git@git.example.org:archives/single.git"
    for first in (True, False):
        ui.button("Git 보관 설정").click()
        dialog = ui.page.get_by_role("dialog", name="보관 저장소 SSH 주소")
        value = dialog.get_by_role("textbox")
        if first:
            value.fill(url)
            dialog.get_by_role("button", name="제출").click()
            close_result(ui, url)
        else:
            expect(value).to_have_value(url)
            dialog.get_by_role("button", name="취소").click()
    cfg, = (folder / "INN.plugins").rglob("repositories.json")
    assert json.loads(cfg.read_text(encoding="utf8")) == {"destination": url, "jobs": []}
    ui.button("Git 저장소 보관").click()
    expect(ui.page.locator("#repository")).to_be_visible()
    expect(ui.page.locator("#folder")).to_be_visible()
    expect(ui.page.locator("#branch")).to_be_visible()
    expect(ui.page.get_by_text("이 PC에서 수집")).to_have_count(0)
    ui.button("취소").click()
    ui.button("플러그인 탭 닫기").click()
    print("B182/B183 OK: SSH target saved without transfer")


def main(binary=BINARY, plugins=Path(__file__).resolve().parents[2] / "im-not-notion-plugins"):
    with test_workspace() as folder, sync_playwright() as pw:
        seed(folder, binary=binary)
        shutil.copytree(plugins / "wayback", folder / "plugins/wayback",
                        ignore=shutil.ignore_patterns(".*", "__pycache__"))
        for name in ("innk", "hugo", "remote/site", "legacy/site"):
            seed_archive(folder / name)
        with fixture(folder / "remote") as port, fixture(folder / "legacy") as old, editor(pw, folder) as ui:
            ui.page.set_default_timeout(7500)
            try:
                ui.connected("innk")
                groups(ui, "innk", folder / "innk", "http://127.0.0.1:8082/blog/")
                settings(ui, folder)
                ui.choose("Hugo")
                ui.connected("Hugo")
                groups(ui, "Hugo", folder / "hugo", "http://127.0.0.1:1313/")
                ui.register("원격", port)
                groups(ui, "원격", folder / "remote/site", "https://remote.example/blog/")
                ui.register("기존 서버", old)
                groups(ui, "기존 서버", folder / "legacy/site", legacy=True)
                ui.choose("innk")
                ui.connected("innk")
                expect(ui.button("아카이브")).to_be_visible()
                expect(ui.button("소스 코드")).to_have_count(0)
            except Exception:
                print(ui.page.locator("body").inner_text()[-780:])
                raise


if __name__ == "__main__":
    main(*(Path(arg).resolve() for arg in sys.argv[1:]))
