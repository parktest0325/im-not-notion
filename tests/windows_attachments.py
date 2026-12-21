"""B88. Real clipboard events and image lifecycle in disposable INN workspaces."""
import base64
import sys
import time
from pathlib import Path

from playwright.sync_api import expect, sync_playwright
from loopback_agent import AgentFixture, build
from loopback_sftp import fixture
from windows_editor import BINARY, editor, seed, test_workspace
from windows_inserts import save


def paste(page, png, copies):
    page.locator(".cm-content").evaluate("""(node, [data, count]) => {
        const transfer = new DataTransfer();
        const bytes = Uint8Array.from(atob(data), c => c.charCodeAt(0));
        for (let i = 0; i < count; i++)
            transfer.items.add(new File([bytes], 'pic' + i + '.png', {type: 'image/png'}));
        node.dispatchEvent(new ClipboardEvent("paste", {clipboardData: transfer, bubbles: true, cancelable: true}));
        // Selection changes before a slow upload completes must not move the paste.
        node.dispatchEvent(new KeyboardEvent("keydown", {key: "Home", code: "Home", ctrlKey:true, bubbles:true}));
    }""", [base64.b64encode(png).decode(), copies])


def until(page, predicate):
    start = time.monotonic()
    while not predicate():
        assert time.monotonic() - start < 12, "Timed out waiting for saved attachment state"
        page.wait_for_timeout(75)


def check(ui, root, png):
    path = root / "figures.md"
    assets = path.with_suffix(".assets")
    page = ui.page
    page.set_default_timeout(15000)
    ui.item("drawing.md").click()
    drawing = page.locator(".preview-body .preview-img")
    expect(drawing).to_have_js_property("naturalWidth", 20)
    expect(drawing).to_have_js_property("naturalHeight", 10)
    ui.item("figures.md").click()
    preview = page.locator(".preview-body")
    code = page.locator(".cm-content")
    images = code.locator(".cm-inline-img")
    original = path.read_bytes()
    preview.get_by_text("Paste here").dblclick()
    code.press("Control+End")
    paste(page, png, 1)
    expect(images).to_have_count(1)
    assert len(list(assets.glob("*.png"))) == 1
    code.press("Escape")
    ui.button("저장 안 함").click()
    expect(preview).to_be_visible()
    assert not assets.exists() and path.read_bytes() == original
    preview.get_by_text("Paste here").dblclick()
    code.press("Control+End")
    paste(page, png, 2)
    expect(images).to_have_count(2)
    expect(images.first).to_have_js_property("naturalWidth", 1)
    save(ui)
    files = list(assets.glob("*.png"))
    assert len(files) == 2 and all(f.read_bytes() == png for f in files)
    data = path.read_bytes()
    assert data.startswith(original) and all(f.name.encode() in data for f in files)
    assert b"data:image/" not in data
    # One image may be restored by Ctrl+Z long after the autosave completed.
    preview.locator(".preview-img").first.dblclick()
    images.first.hover()
    code.get_by_role("button", name="이미지 속성 편집").first.click()
    ui.button("본문에서 제거").click()
    expect(images).to_have_count(1)
    until(page, lambda: len(list(assets.glob("*.png"))) == 1)
    code.press("Control+z")
    expect(images).to_have_count(2)
    expect(images.first).to_have_js_property("naturalWidth", 1)
    save(ui)
    assert path.read_bytes() == data and all(f.read_bytes() == png for f in files)
    ui.drag("figures.md", "notes")
    expect(ui.selected).to_have_attribute("title", "/notes/figures.md")
    target = root / "notes/figures.md"
    attached = target.with_suffix(".assets")
    assert target.read_bytes() == data and not path.exists() and not assets.exists()
    assert all((attached / f.name).read_bytes() == png for f in files)
    expect(preview.locator(".preview-img").last).to_have_js_property("naturalWidth", 1)
    ui.item("notes/figures.md").click(button="right")
    ui.button("삭제").click()
    ui.button("삭제").click()
    expect(ui.item("notes/figures.md")).to_have_count(0)
    assert not target.exists() and not attached.exists()


def prepare(root):
    (root / "notes").mkdir(exist_ok=True)
    (root / "drawing.assets").mkdir()
    (root / "drawing.assets/icon.svg").write_bytes(
        b'<svg xmlns="http://www.w3.org/2000/svg" width="20" height="10"/>')
    (root / "drawing.md").write_bytes(
        b"---\nid: 80ad30d7-6132-454e-8832-17f6665afa75\ntitle: SVG\nvisibility: draft\n---\n"
        b"![diagram](./drawing.assets/icon.svg){align=center}\n")
    (root / "figures.md").write_bytes(
        b"---\nid: 0ae05ad3-c372-4c74-a112-2a401beaafbc\ntitle: Test\nvisibility: draft\n---\nPaste here\n")


def main():
    binary = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else BINARY
    helper = build()
    expect.set_options(timeout=15000)
    with test_workspace() as folder, sync_playwright() as pw:
        seed(folder, binary=binary)
        png = (folder / "innk/content/figure.assets/box.png").read_bytes()
        local = folder / "innk/content"
        prepare(local)
        with editor(pw, folder) as ui:
            ui.connected("innk")
            check(ui, local, png)
            print("B88 local OK")
            for enabled in [False, True]:
                home = folder / ("agent" if enabled else "sftp")
                site = home / "site"
                content = site / "content"
                content.mkdir(parents=True)
                (site / "config.toml").write_text("content_dir='content'\n", encoding="utf8")
                prepare(content)
                agent = AgentFixture(home, helper)
                name = "agent" if enabled else "sftp"
                with fixture(home, account=agent.account) as port:
                    ui.register(name, port, agent=enabled)
                    if enabled:
                        expect(ui.page.locator(".transport")).to_have_text("inn-agent")
                    check(ui, content, png)
                    assert not agent.errors and bool(agent.requests) == enabled
                    ui.choose("innk")
                    ui.connected("innk")
                    print("B88", name, "OK")


if __name__ == "__main__":
    main()
