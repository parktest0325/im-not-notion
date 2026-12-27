"""B53. Verify the real WebView, IPC, SSH, agent and disk on two isolated blogs."""
import json
import os

from playwright.sync_api import expect, sync_playwright

from loopback_agent import AgentFixture, build, large_post
from loopback_sftp import fixture
from windows_editor import BINARY, editor, seed, test_workspace
from windows_visibility import expect_lock, password_dialog, unlock_individual


def observe_saves(page):
    # Only inspect byte counts and field names in this isolated test. Delay the first
    # success so typing while an autosave is in flight is deterministic.
    page.evaluate("""() => {
        window.saves = [];
        const original = window.fetch.bind(window);
        window.fetch = async (resource, init) => {
            const url = new URL(resource instanceof Request ? resource.url : resource, location.href);
            if (url.hostname !== 'ipc.localhost' || url.pathname !== '/workspace_save')
                return original(resource, init);
            const response = await original(resource, init);
            const reply = await response.clone().text();
            window.saves.push({
                bytes: new Blob([init.body]).size, fields: Object.keys(JSON.parse(init.body)),
                received: new Blob([reply]).size, result: Object.keys(JSON.parse(reply))
            });
            if (window.saves.length === 1)
                await new Promise(resolve => { window.finishSave = resolve; });
            return response;
        };
    }""")


def check_remote(ui, site, port):
    page = ui.page
    ui.connected("innk")
    ui.register("변경분", port, agent=True)
    expect(page.locator(".transport")).to_have_text("inn-agent")
    expect(page.locator(".transport")).to_have_attribute("title", "/site/inn-agent · 변경분 저장 및 검색")
    # B190/B191. A real policy, normal post and ignored file over SSH.
    ui.item("_notes").click()
    expect(ui.selected).to_have_attribute("title", "/_notes/_index.md")
    expect(page.locator(".preview-body")).to_contain_text("weight: 41")
    assert ui.tree.locator('[data-tree-path^="/_notes/"]').evaluate_all(
        "rows => rows.map(row => row.dataset.treePath)"
    ) == ["/_notes/test.md", "/_notes/_index.md"]
    # B192. Opening the folder page and expanding a row never requests a count.
    ui.item("_notes").click(button="right")
    page.locator(".tree-context-menu").get_by_role("button", name="폴더 속성").click()
    dialog = page.get_by_role("dialog", name="폴더 속성")
    expect(dialog.locator(".totals strong")).to_have_text(["0", "1"])
    expect(dialog.locator(".folder-summary tbody td")).to_have_text(["0", "0", "1"])
    dialog.get_by_role("button", name="취소").click()
    ui.find("Entry191")
    expect(ui.selected).to_have_attribute("title", "/_notes/test.md")
    ui.check_site("https://remote.example/blog/_notes/test/")
    observe_saves(page)
    ui.item("long.md").click()
    preview = page.locator(".preview-body")
    expect(preview).to_contain_text("🚀")
    preview.press("Enter")
    code = page.locator(".cm-content")
    code.press("Control+End")
    page.keyboard.insert_text("처음")
    page.wait_for_function("window.saves.length === 1", timeout=10000)
    assert site.read_bytes() == large_post() + "처음".encode()
    page.keyboard.insert_text(" 추가🙂")
    page.evaluate("window.finishSave()")
    expect(page.locator(".saved")).to_contain_text("변경 사항 있음")
    code.press("Control+s")
    ui.button("저장").click()
    expect(preview).to_be_visible()
    expected = large_post() + "처음 추가🙂".encode()
    assert site.read_bytes() == expected
    messages = page.evaluate("window.saves")
    assert len(messages) == 2, messages
    for msg in messages:
        assert "edits" in msg["fields"] and "text" not in msg["fields"]
        assert "text" not in msg["result"] and "document" not in msg["result"]
        assert msg["bytes"] < 400 and msg["received"] < 400, msg
    print("B53 IPC request/reply sizes:", [(m["bytes"], m["received"]) for m in messages])
    # B79/B83. Neither the full 100 KiB article nor the new password belongs in the remote patch.
    expect_lock(ui).click()
    password_dialog(ui, "개인 비밀번호 설정")
    assert b"$argon2id$" in site.read_bytes() and b"P@ssw0rd" not in site.read_bytes()
    ui.button("목록 새로고침").click()
    expect(ui.item("long.md")).to_contain_text("개인")
    ui.button("검색 보기").click()
    box = ui.field("본문 검색")
    box.fill("처음 추가")
    box.press("Enter")
    expect(page.locator(".result-file")).to_contain_text("개인")
    ui.button("검색 닫기").click()
    unlock_individual(ui, site)
    expect(ui.item("long.md")).not_to_contain_text("개인")
    assert site.read_bytes() == expected
    saves = page.evaluate("window.saves.slice(2)")
    assert len(saves) == 2 and all(m["bytes"] < 512 and m["received"] < 400 for m in saves)
    ui.item("remote.md").click()
    expect(preview).to_contain_text("Remote innk")
    ui.find("추가🙂")
    expect(ui.selected).to_have_attribute("title", "/long.md")
    assert site.read_bytes() == expected


def check_hugo(ui, folder, port):
    page = ui.page
    ui.connected("변경분")
    expect(page.locator(".transport")).to_have_text("inn-agent")
    ui.register("기존 서버", port)
    expect(page.locator(".transport")).to_have_text("inn-agent")
    for path in ("a.md", "z.md", "old.md", "hidden.md"):
        expect(ui.item("blog/" + path)).to_be_visible()
    files = [item for item in ui.tree.locator("[title]").evaluate_all("els => els.map(e => e.title)")
             if item in ("/blog/a.md", "/blog/z.md", "/blog/old.md")]
    assert files == ["/blog/z.md", "/blog/a.md", "/blog/old.md"], files
    # B190. Hidden-only folders and posts join the list before it is sorted.
    roots = ui.tree.locator('[data-tree-path^="/blog/"]').evaluate_all(
        "rows => rows.map(row => row.dataset.treePath)"
    )
    assert roots == ["/blog/extra", "/blog/notes", "/blog/z.md", "/blog/a.md",
                     "/blog/hidden.md", "/blog/old.md", "/blog/_index.md"], roots
    ui.item("blog/extra").click()
    expect(ui.selected).to_have_attribute("title", "/blog/extra/_index.md")
    expect(page.locator(".preview-body")).to_contain_text("Hidden introduction")
    # B192. A folder found only in the Hugo mirror is counted once.
    ui.item("blog/extra").click(button="right")
    page.locator(".tree-context-menu").get_by_role("button", name="폴더 속성").click()
    dialog = page.get_by_role("dialog", name="폴더 속성")
    expect(dialog.locator(".totals strong")).to_have_text(["0", "1"])
    expect(dialog.locator(".folder-summary tbody td")).to_have_text(["0", "1", "0"])
    dialog.get_by_role("button", name="취소").click()
    ui.item("blog/notes").click()
    expect(ui.selected).to_have_attribute("title", "/blog/notes/_index.md")
    expect(page.locator(".preview-body")).to_contain_text("Folder with weight")
    ui.find("Hugo hidden")
    ui.check_site("https://hugo.example/Base/unlisted/blog/hidden/")
    ui.button("숨김 해제").click()
    ui.check_site("https://hugo.example/Base/blog/hidden/")
    ui.button("숨기기").click()
    ui.check_site("https://hugo.example/Base/unlisted/blog/hidden/")
    ui.find("Legacy Hugo")
    preview = page.locator(".preview-body")
    preview.press("Enter")
    code = page.locator(".cm-content")
    code.press("Control+End")
    page.keyboard.insert_text("\n\n![example](/shared/box.png#center)\n")
    code.press("Control+s")
    ui.button("저장").click()
    expect(preview).to_be_visible(timeout=10000)
    old = folder / "legacy/site/content/blog/old.md"
    assert "/blog/old.md/box.png#center" in old.read_text(encoding="utf8")
    assert (folder / "legacy/site/static/blog/old.md/box.png").read_bytes() == b"\x89PNG\r\n\x1a\n"
    ui.check_site("https://hugo.example/Base/blog/old/")


def main():
    if os.name != "nt" or not BINARY.is_file():
        raise SystemExit("Build the Windows release first (npm run tauri build -- --no-bundle).")
    binary = build()
    with test_workspace() as folder:
        seed(folder)
        remote = folder / "remote"
        legacy = folder / "legacy"
        settings = legacy / ".inn_server_config.json"
        config = json.loads(settings.read_text(encoding="utf8"))
        config["cms_config"]["use_agent"] = True
        settings.write_text(json.dumps(config), encoding="utf8")
        (legacy / "site/static/shared").mkdir(parents=True)
        (legacy / "site/static/shared/box.png").write_bytes(b"\x89PNG\r\n\x1a\n")
        blog = legacy / "site/content/blog"
        (blog / "z.md").write_bytes(b'+++\nweight = 1\ndate = 2026-07-03\n+++\nZ')
        (blog / "a.md").write_bytes(b'---\nweight: 1\ndate: 2020-01-01\n---\nA')
        # The root _index has the smallest weight but always belongs last.
        (blog / "_index.md").write_bytes(b"---\nweight: -80\n---\nBlog")
        (blog / "notes/_index.md").write_bytes(b"---\nweight: 50\n---\nFolder with weight")
        extra = legacy / "site/content/unlisted/blog/extra"
        extra.mkdir()
        (extra / "_index.md").write_bytes(b"---\nweight: -3\n---\nHidden introduction")
        (extra / "one.md").write_bytes(b"Hidden post")
        hidden_size = (legacy / "site/content/unlisted/blog/hidden.md").stat().st_size
        long = remote / "site/content/long.md"
        long.write_bytes(large_post())
        (long.parent / "_notes").mkdir()
        (long.parent / "_notes/_index.md").write_bytes(b"---\nweight: 41\n---\n")
        (long.parent / "_notes/test.md").write_bytes(b"---\ntitle: Test\n---\nEntry191")
        (long.parent / "_notes/_ignore.md").write_bytes(b"---\ntitle: Ignored\n---\nEntry191")
        innk, hugo = AgentFixture(remote, binary), AgentFixture(legacy, binary)
        with fixture(remote, account=innk.account) as port, fixture(legacy, account=hugo.account) as legacy_port, sync_playwright() as pw:
            with editor(pw, folder) as ui:
                check_remote(ui, long, port)
            assert json.loads((remote / ".inn_server_config.json").read_text(encoding="utf8"))["cms_config"]["use_agent"]
            with editor(pw, folder) as ui:
                check_hugo(ui, folder, legacy_port)
        assert not innk.errors and not hugo.errors
        for remote_site, target in [(innk, "content/_notes"), (hugo, "content/blog/extra")]:
            queries = [req["directory"] for req, *_ in remote_site.requests if req["op"] == "folder_inventory"]
            assert queries == [target], queries
        assert sum(n for op, name, n in innk.traffic if op == "read" and name.endswith("/long.md")) == 102400
        assert not any(op == "write" and "/content/" in path for op, path, _ in innk.traffic + hugo.traffic)
        hidden_reads = [n for op, path, n in hugo.traffic if op == "read" and path.endswith("/hidden.md")]
        assert sum(hidden_reads) == hidden_size, (hidden_size, hidden_reads)
        print("B53 Hugo hide/show read bytes:", hidden_reads)
        # B79. Check the actual serialized requests to inn-agent as well as the IPC sizes.
        patches = [n for op, name, n in innk.traffic if op == "agent" and name == "patch"]
        assert len(patches) == 4 and max(patches) < 600, patches
        assert all("P@ssw0rd" not in json.dumps(req) for req, *_ in innk.requests)
        assert any(req.get("include_protection") is True for req, *_ in innk.requests)
        print("B79 inn-agent lock/unlock request sizes:", patches[-2:])
        # B69. The folder state is collected without opening a second copy of long.md.
        assert {req["op"] for req, *_ in innk.requests} >= {"patch", "hash", "search", "publications"}
        assert {req["op"] for req, *_ in hugo.requests} >= {"tree", "patch", "hash", "search", "copy_images"}
        assert not any(b"grep " in cmd or b"awk " in cmd or b"sha256sum" in cmd for cmd in hugo.commands)
        # A live inline preview may read the image before saving. Check transfers during
        # the manual save, from the first Markdown patch to the post-hook hash.
        first = next(i for i, row in enumerate(hugo.traffic) if row[:2] == ("agent", "patch"))
        last = next(i for i, row in enumerate(hugo.traffic[first:], first) if row[:2] == ("agent", "hash"))
        assert [path for op, path, _ in hugo.traffic[first:last] if op == "agent"] == ["patch", "copy_images", "patch"]
        assert not any("/static/" in path for _, path, _ in hugo.traffic[first:last]), hugo.traffic
        assert not any(op == "write" and "/static/" in path for op, path, _ in hugo.traffic)
        print("B53 Windows OK - opt-in, autosave while typing, IPC, reopen, search, Hugo sort, hidden posts and image rewrite")


if __name__ == "__main__":
    main()
