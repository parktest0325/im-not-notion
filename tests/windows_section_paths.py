"""B187, B191. Dedicated roots, a nested ordinary archive and a Wayback store in INN."""
import json
from pathlib import Path
import sys

from windows_editor import BINARY, editor, expect, fixture, seed, sync_playwright, test_workspace
from windows_explorer import edit, headers, rows, save


SECTIONS = """
sections = [
 { id="blog", folder="blog", label="블로그", url="/blog/" },
 { id="projects", folder="projects", label="프로젝트", layout="cards" },
 { id="archive", folder="archive", label="아카이브", url="/blog/archive/", layout="blog", menu=false }
]
"""
PAIRS = [("blog", "블로그"), ("projects", "프로젝트"), ("archive", "아카이브")]


def populate(root):
    config = root / "config.toml"
    with config.open("a", encoding="utf8") as handle:
        handle.write(SECTIONS)
    for path in ("blog/index.md", "blog/archive/log/log1.md", "blog/archive/loose.md", "projects/one.md", "archive/web/item/index.md"):
        file = root / "content" / path
        file.parent.mkdir(exist_ok=True, parents=True)
        visibility = "private" if path.startswith("archive/") else "public"
        file.write_text(f"---\nvisibility: {visibility}\ntitle: Test\n---\n{path}", encoding="utf8")
    return {p: p.read_bytes() for p in root.rglob("*") if p.is_file()}


def explore(ui, name, origin, screenshot=None):
    ui.connected(name)
    headers(ui, [label for _, label in PAIRS])
    if screenshot:
        edit(ui, name)
        rows(ui, PAIRS)
        ui.page.set_viewport_size({"width": 1010, "height": 850})
        ui.page.locator(".groups").screenshot(path=screenshot, animations="disabled")
        ui.page.locator(".popup-close").click()
    ui.item("blog/index.md").click()
    ui.check_site(origin + "/blog/index/")
    # B191. Create a normal folder and article inside a configured section.
    ui.button("블로그 새 폴더").click()
    ui.field("폴더 경로").fill("blog/_memo")
    ui.button("만들기").click()
    expect(ui.item("blog/_memo")).to_be_visible()
    # B193, B194. Folder creation adds the index in both the local and remote trees.
    ui.item("blog/_memo").click()
    expect(ui.item("blog/_memo/_index.md")).to_be_visible()
    ui.item("blog/_memo").click(button="right")
    ui.page.locator(".tree-context-menu").get_by_role("button", name="새 글", exact=True).click()
    expect(ui.button("폴더 경로 수정")).to_have_text("blog/_memo/")
    ui.field("파일명").fill("day")
    ui.button("만들기").click()
    expect(ui.selected).to_have_attribute("title", "/blog/_memo/day.md")
    ui.check_site(origin + "/blog/_memo/day/")
    ui.item("blog/index.md").click()
    ui.item("blog/_memo").click(button="right")
    ui.button("삭제").click()
    ui.button("삭제").click()
    expect(ui.item("blog/_memo")).to_have_count(0)
    ui.item("blog/archive").click()
    ui.item("blog/archive/loose.md").click()
    ui.check_site(origin + "/blog/archive/loose/")
    ui.item("blog/archive/log").click()
    ui.item("blog/archive/log/log1.md").click()
    ui.check_site(origin + "/blog/archive/log/log1/")
    ui.button("프로젝트").click()
    ui.item("projects/one.md").click()
    ui.check_site(origin + "/projects/one/")
    ui.button("아카이브").click()
    ui.item("archive/web").click()
    ui.item("archive/web/item").click()
    ui.item("archive/web/item/index.md").click()
    ui.check_site(origin + "/blog/archive/web/item/")
    edit(ui, name)
    rows(ui, PAIRS)
    residual = ui.field("나머지 글을 기본 폴더에 표시")
    expect(residual).not_to_be_checked()
    residual.check()
    rows(ui, [*PAIRS, (".", "기본 폴더")])
    residual.uncheck()
    rows(ui, PAIRS)
    save(ui, name)


def main(binary=BINARY, screenshot=None):
    with test_workspace() as folder, sync_playwright() as pw:
        seed(folder, binary=binary)
        home = folder / "remote"
        config = home / ".inn_server_config.json"
        config.write_text(json.dumps({"custom": 7, "cms_config": {
            "engine": "innk", "innk_config": {"base_path": "/site", "config_path": "config.toml"},
        }}), encoding="utf8")
        files = populate(folder / "innk")
        files.update(populate(home / "site"))
        with fixture(home) as port:
            with editor(pw, folder) as ui:
                explore(ui, "innk", "http://127.0.0.1:8082", screenshot)
                ui.register("기존 서버", port)
                explore(ui, "기존 서버", "https://remote.example")
            remote = json.loads(config.read_bytes())
            assert remote["custom"] == 7
            client = json.loads((folder / "INN.local.client.json").read_bytes())
            local = next(s["local"] for s in client["servers"] if s["name"] == "innk")
            for prefs in (remote["cms_config"], local):
                assert "explorer_root" not in prefs and prefs["explorer_folders_only"] is True
                assert prefs["explorer_sections"] == [dict(folder=f, label=n) for f, n in PAIRS]
            with editor(pw, folder, profile=folder / "restart") as ui:
                ui.connected("기존 서버")
                headers(ui, ["블로그", "프로젝트", "아카이브"])
                edit(ui, "기존 서버")
                rows(ui, PAIRS)
                ui.button("섹션 제거 3").click()
                ui.button("섹션 제거 2").click()
                save(ui, "기존 서버")
                headers(ui, ["블로그"])
                expect(ui.item("blog/index.md")).to_be_visible()
                edit(ui, "기존 서버")
                rows(ui, PAIRS[:1])
                ui.page.locator(".popup-close").click()
        assert all(p.read_bytes() == original for p, original in files.items())
    print("B187/B191 Windows OK: local + SSH, folder-only layout, both archives, real paths, saved views and restart")


if __name__ == "__main__":
    main(*map(Path, sys.argv[1:]))
