"""B156. Exercise the release WebView with disposable local and SSH workspaces."""
from pathlib import Path
import sys

from windows_editor import BINARY, editor, expect, fixture, seed, sync_playwright, test_workspace


def configure(site, label, first=False):
    blog = '{id="blog", label="블로그"},'
    with (site / "config.toml").open("a", encoding="utf8") as config:
        config.write(f"""
sections = [
  {"" if first else blog}
  {{id="research", label="{label}", layout="list"}},
  {blog if first else ""}
  {{id="projects", label="프로젝트", layout="cards"}},
  {{id="talks", label="발표 자료", layout="list"}},
]
""")
    for path, name in [("research/rust.md", "Rust 메모"), ("project/old.md", "이전 글"),
                       ("research-news/topic.md", "일반 글"), ("projects/one.md", "프로젝트 소개")]:
        file = site / "content" / path
        file.parent.mkdir(exist_ok=True)
        file.write_text(f"---\ntitle: {name}\nvisibility: public\n---\n{name} 본문\n", encoding="utf8")


def check(ui, site, label, base, screenshot=None, first=False):
    page = ui.page
    order = [label, "블로그"] if first else ["블로그", label]
    expect(ui.tree.locator(".section-name")).to_have_text(order + ["프로젝트", "발표 자료"])
    expect(ui.button(order[0])).to_have_attribute("aria-expanded", "true")
    if not first:
        ui.button(label).click()
    ui.item("research/rust.md").click()
    expect(ui.selected).to_have_attribute("title", "/research/rust.md")
    if screenshot:
        page.set_viewport_size(dict(width=976, height=512))
        expect(page.locator(".preview-body")).to_contain_text("Rust 메모 본문")
        page.screenshot(path=screenshot)
    ui.check_site(base + "research/rust/")
    ui.button("블로그").click()
    expect(ui.item("research")).to_have_count(0)
    expect(ui.item("research-news")).to_be_visible()
    ui.item("project").click()
    ui.item("project/old.md").click()
    ui.check_site(base + "blog/project/old/")
    ui.button("프로젝트").click()
    ui.item("projects/one.md").click()
    ui.check_site(base + "projects/one/")
    ui.find("Rust 메모 본문")
    expect(ui.button(label)).to_have_attribute("aria-expanded", "true")
    expect(ui.item("research/rust.md")).to_be_visible()
    # An empty declared folder is virtual until its first file is created.
    assert not (site / "content/talks").exists()
    ui.button("새 발표 자료").click()
    dialog = page.get_by_role("dialog")
    # B193. Only a deliberate change to the prefix can target another section.
    field = dialog.get_by_label("파일명", exact=True)
    prefix = dialog.get_by_role("button", name="폴더 경로 수정")
    expect(field).to_be_focused()
    expect(field).to_have_value("")
    expect(prefix).to_have_text("talks/")
    dialog.get_by_label("제목", exact=True).fill("첫 발표")
    field.fill("wrong.md")
    prefix.click()
    folder = dialog.get_by_label("폴더 경로", exact=True)
    folder.fill("research")
    folder.press("Enter")
    dialog.get_by_role("button", name="만들기").click()
    expect(dialog.locator("form [role=alert]")).to_contain_text("발표 자료")
    assert not (site / "content/research/wrong.md").exists()
    prefix.click()
    folder.fill("talks/")
    folder.press("Enter")
    field.fill("first")
    dialog.get_by_role("button", name="만들기").click()
    expect(dialog).to_have_count(0)
    expect(ui.selected).to_have_attribute("title", "/talks/first.md")
    expect(ui.item("talks/first.md")).to_be_visible()
    ui.check_site(base + "talks/first/")
    assert "visibility: draft" in (site / "content/talks/first.md").read_text(encoding="utf8")


def main(binary=BINARY, screenshot=None):
    with test_workspace() as folder, sync_playwright() as pw:
        seed(folder, binary=binary)
        local, remote = folder / "innk", folder / "remote/site"
        configure(local, "연구 기록")
        configure(remote, "실험실", first=True)
        with fixture(folder / "remote") as port, editor(pw, folder) as ui:
            ui.connected("innk")
            check(ui, local, "연구 기록", "http://127.0.0.1:8082/", screenshot)
            ui.choose("Hugo")
            ui.connected("Hugo")
            expect(ui.button("연구 기록")).to_have_count(0)
            ui.register("개발 서버", port)
            check(ui, remote, "실험실", "https://remote.example/", first=True)
            ui.choose("innk")
            ui.connected("innk")
            expect(ui.button("연구 기록")).to_be_visible()
            expect(ui.button("실험실")).to_have_count(0)
    print("B156 OK: local, SSH, labels, site URLs, search, first post, switch via Hugo")


if __name__ == "__main__":
    main(*(Path(arg).resolve() for arg in sys.argv[1:]))
