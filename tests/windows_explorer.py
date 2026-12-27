"""B186. Verify the complete section editor in disposable INN sessions and SFTP roots."""
import json
from pathlib import Path
import shutil
import sys

from windows_editor import BINARY, editor, editor_binary, expect, fixture, seed, sync_playwright, test_workspace
from windows_archives import add, edit, save, seed_archive


def rows(ui, pairs):
    expect(ui.page.locator('.groups .row input')).to_have_count(2 * len(pairs))
    for i, (path, label) in enumerate(pairs, 1):
        expect(ui.field(f"섹션 경로 {i}")).to_have_value(path)
        expect(ui.field(f"섹션 이름 {i}")).to_have_value(label)


def headers(ui, labels):
    expect(ui.tree.locator(".section-name")).to_have_text(labels)


def root_and_project(site):
    seed_archive(site)
    project = site / "content/projects"
    project.mkdir()
    (project / "example.md").write_text("---\ntitle: Example\n---\nProject article", encoding="utf8")
    return {p: p.read_bytes() for p in site.rglob("*") if p.is_file()}


def remote(ui, port, home, screenshot):
    path = home / ".inn_server_config.json"
    before = path.read_bytes()
    name = "기존 서버"
    ui.register(name, port)
    headers(ui, ["블로그", "프로젝트", "아카이브"])
    edit(ui, name)
    rows(ui, [(".", "블로그"), ("projects", "프로젝트"), ("archive", "아카이브")])
    expect(ui.button("섹션 제거 1")).to_be_disabled()
    if screenshot:
        ui.page.set_viewport_size({"width": 1010, "height": 850})
        ui.page.locator(".groups").screenshot(path=screenshot, animations="disabled")
    ui.page.locator(".popup-close").click()
    assert path.read_bytes() == before

    # Materialize the same layout as the existing connection. No other keys change.
    edit(ui, name)
    save(ui, name)
    expected = json.loads(before)
    expected["cms_config"]["explorer_root"] = {"label": "블로그", "position": 0}
    expected["cms_config"]["explorer_sections"].insert(0, {"folder": "projects", "label": "프로젝트"})
    assert json.loads(path.read_bytes()) == expected
    headers(ui, ["블로그", "프로젝트", "아카이브"])
    return path.read_bytes()


def reorder(ui):
    name = "기존 서버"
    edit(ui, name)
    ui.field("섹션 이름 1").fill("글 모음")
    ui.field("섹션 이름 3").fill("Web Archive")
    ui.button("섹션 위로 3").click()
    ui.button("섹션 위로 2").click()
    ui.button("섹션 제거 3").click()
    rows(ui, [("archive", "Web Archive"), (".", "글 모음")])
    save(ui, name)
    headers(ui, ["Web Archive", "글 모음"])
    ui.button("글 모음").click()
    ui.item("projects").click()
    ui.item("projects/example.md").click()
    ui.check_site("https://remote.example/projects/example/")
    ui.item("remote.md").click()
    ui.check_site("https://remote.example/blog/remote/")
    edit(ui, name)
    rows(ui, [("archive", "Web Archive"), (".", "글 모음")])
    ui.button("섹션 제거 1").click()
    save(ui, name)
    headers(ui, ["글 모음"])
    expect(ui.item("archive")).to_be_visible()
    expect(ui.item("projects")).to_be_visible()


def local(ui, folder):
    # Opening an inactive site and validation failures must leave the current document alone.
    edit(ui, "innk")
    rows(ui, [(".", "블로그"), ("projects", "프로젝트")])
    add(ui, 3, "PROJECTS", "중복")
    ui.button("저장 후 연결").click()
    expect(ui.page.get_by_text("탐색기 섹션 경로가 중복되었습니다.", exact=True)).to_be_visible()
    expect(ui.menu).to_have_text("기존 서버")
    ui.field("섹션 경로 3").fill("notes")
    ui.field("섹션 이름 3").fill("Notes")
    ui.field("섹션 이름 1").fill("기술 일지")
    ui.button("섹션 아래로 1").click()
    ui.button("연결").click()
    ui.button("사이트").click()
    rows(ui, [("projects", "프로젝트"), (".", "기술 일지"), ("notes", "Notes")])
    save(ui, "innk")
    headers(ui, ["프로젝트", "기술 일지", "Notes"])
    edit(ui, "innk")
    ui.field("섹션 이름 1").fill("작업물")
    save(ui, "innk")
    headers(ui, ["작업물", "기술 일지", "Notes"])
    client = json.loads((folder / "INN.local.client.json").read_text(encoding="utf8"))
    prefs = next(s["local"] for s in client["servers"] if s["name"] == "innk")
    assert prefs["explorer_root"] == {"label": "기술 일지", "position": 1}
    assert [item["folder"] for item in prefs["explorer_sections"]] == ["projects", "notes"]


def hugo(ui, port, home):
    ui.choose("연결 추가")
    for key, value in [("연결 이름", "원격 Hugo"), ("호스트", "127.0.0.1"), ("포트", str(port)),
                       ("사용자 이름", "editor"), ("비밀번호", "test-only")]:
        ui.field(key).fill(value)
    ui.button("사이트 설정").click()
    original = [("blog", "blog"), ("projects", "projects"), ("guestbook", "guestbook"), ("archive", "archive")]
    rows(ui, original)
    ui.field("섹션 이름 2").fill("Side Projects")
    ui.button("섹션 위로 2").click()
    ui.button("섹션 제거 3").click()
    add(ui, 4, "blog/notes", "개발 노트")
    ui.button("섹션 위로 4").click()
    save(ui, "원격 Hugo")
    headers(ui, ["Side Projects", "blog", "개발 노트", "archive"])
    edit(ui, "원격 Hugo")
    rows(ui, [("projects", "Side Projects"), ("blog", "blog"), ("blog/notes", "개발 노트"), ("archive", "archive")])
    add(ui, 5, "privatemirror/blog", "비공개")
    ui.button("저장 후 연결").click()
    expect(ui.page.get_by_text("Hugo 숨김 경로와 탐색기 섹션이 겹칩니다.", exact=True)).to_be_visible()
    ui.page.locator(".popup-close").click()
    config = json.loads((home / ".inn_server_config.json").read_bytes())["cms_config"]
    assert config["hugo_config"]["content_paths"] == ["projects", "blog", "archive"]
    assert config["hugo_config"]["hidden_path"] == "PrivateMirror"
    assert (home / "site/content/PrivateMirror/blog").is_dir()
    assert "explorer_root" not in config
    assert (home / "site/content/guestbook").exists()


def nested_legacy(ui):
    """A single SFTP scan must still expose nested legacy paths in their saved order."""
    ui.choose("원격 Hugo")
    ui.connected("원격 Hugo")
    headers(ui, ["blog/notes", "blog", "projects"])
    ui.item("blog/notes/demo.md").click()
    expect(ui.selected).to_have_attribute("title", "/blog/notes/demo.md")
    ui.button("blog").click()
    expect(ui.item("blog/notes")).to_have_count(0)
    expect(ui.item("blog/old.md")).to_be_visible()
    edit(ui, "원격 Hugo")
    rows(ui, [(path, path) for path in ("blog/notes", "blog", "projects")])
    ui.page.locator(".popup-close").click()


def main(binary=BINARY, screenshot=None, old=None):
    with test_workspace() as folder, sync_playwright() as pw:
        seed(folder, binary=binary)
        home = folder / "remote"
        legacy = folder / "legacy"
        originals = root_and_project(home / "site")
        originals.update(root_and_project(folder / "innk"))
        (home / ".inn_server_config.json").write_text(json.dumps({
            "cms_config": {
                "engine": "innk", "innk_config": {"base_path": "/site", "config_path": "config.toml"},
                "explorer_sections": [{"folder": "archive", "label": "아카이브"}], "custom": ["keep"]},
            "shortcuts": {"save": ["Ctrl+S"]}, "other": True}), encoding="utf8")
        hugo_path = legacy / ".inn_server_config.json"
        config = json.loads(hugo_path.read_bytes())
        config["cms_config"]["hugo_config"]["content_paths"] = ["blog", "projects", "guestbook", "archive"]
        config["cms_config"]["hugo_config"]["hidden_path"] = "PrivateMirror"
        (legacy / "site/content/PrivateMirror/blog").mkdir(parents=True)
        hugo_path.write_text(json.dumps(config), encoding="utf8")
        for group in ("projects", "guestbook", "archive"):
            (legacy / "site/content" / group).mkdir()
        with fixture(home) as port, fixture(legacy) as other:
            with editor(pw, folder) as ui:
                ui.connected("innk")
                snapshot = remote(ui, port, home, screenshot)
            if old:
                shutil.copy2(editor_binary(old), folder / "INN.local.exe")
                with editor(pw, folder, profile=folder / "old") as ui:
                    ui.connected("기존 서버")
                    headers(ui, ["블로그", "프로젝트", "아카이브"])
                assert (home / ".inn_server_config.json").read_bytes() == snapshot
                shutil.copy2(editor_binary(binary), folder / "INN.local.exe")
            with editor(pw, folder, profile=folder / "again") as ui:
                ui.connected("기존 서버")
                reorder(ui)
                local(ui, folder)
                hugo(ui, other, legacy)
            with editor(pw, folder, profile=folder / "final") as ui:
                ui.connected("원격 Hugo")
                headers(ui, ["Side Projects", "blog", "개발 노트", "archive"])
                ui.choose("기존 서버")
                ui.connected("기존 서버")
                headers(ui, ["글 모음"])
                ui.choose("innk")
                ui.connected("innk")
                headers(ui, ["작업물", "기술 일지", "Notes"])
            config["cms_config"]["hugo_config"]["content_paths"] = ["blog/notes", "blog", "projects"]
            hugo_path.write_text(json.dumps(config), encoding="utf8")
            (legacy / "site/content/blog/notes/demo.md").write_text("---\ntitle: Test\n---\nDemo", encoding="utf8")
            with editor(pw, folder, profile=folder / "nested") as ui:
                ui.connected("innk")
                nested_legacy(ui)
        assert all(path.read_bytes() == data for path, data in originals.items())
        print("B186 Windows OK: full layout, reorder, remove, root, validation, restart, routes and unchanged files")


if __name__ == "__main__":
    main(*(Path(arg).resolve() for arg in sys.argv[1:]))
