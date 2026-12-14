"""B63 / CMS-29. Two remote blogs on one SSH account, including a real app restart."""
import json

from playwright.sync_api import expect, sync_playwright

from loopback_sftp import fixture
from windows_editor import editor, seed, test_workspace


def register_site(ui, *, name, engine, host, port, user, password, directory, root, url, config="config.toml", agent=False):
    ui.choose("연결 추가")
    for field, value in (("연결 이름", name), ("호스트", host), ("포트", str(port)),
                         ("사용자 이름", user), ("사이트 설정 폴더", directory)):
        ui.field(field).fill(value)
    try:
        ui.field("비밀번호").fill(password)
    except Exception:
        raise RuntimeError("Could not enter the SSH login") from None
    ui.button("사이트 설정").click()
    ui.page.get_by_role("combobox", name="블로그 서버").select_option(label=engine)
    if engine == "innk":
        ui.field("서버 실행 폴더").fill(root)
        ui.field("설정 파일").fill(config)
    else:
        for key, value in (("url", url), ("base_path", root), ("hugo_cmd_path", root + "/hugo"),
                           ("image_path", "static"), ("hidden_path", "unlisted")):
            ui.page.locator(".editor-fields").get_by_text(key, exact=True).locator("..").locator("input").fill(value)
        ui.field("content_paths").fill("blog")
        ui.field("content_paths").blur()
    if agent:
        ui.page.get_by_role("checkbox", name="inn-agent로 변경분 저장 및 검색").check()
    ui.button("저장 후 연결").click()
    ui.connected(name)
    expect(ui.page.locator(".transport")).to_have_text("inn-agent" if agent else "SFTP")


def verify(ui, engine):
    ui.connected("원격 " + engine)
    if engine == "Hugo" and not ui.item("blog/shared.md").is_visible() and ui.item("blog").is_visible():
        ui.item("blog").click()
    ui.item("blog/shared.md" if engine == "Hugo" else "shared.md").click()
    expect(ui.page.locator(".preview-body")).to_contain_text("remote " + engine)
    ui.check_site("https://" + engine.lower() + ".example/blog/shared/")


def main():
    with test_workspace() as folder:
        seed(folder)
        account = folder / "single-home"
        base = account / "sites"
        for engine in ("hugo", "innk"):
            content = base / engine / ("content/blog" if engine == "hugo" else "content")
            content.mkdir(parents=True)
            label = "Hugo" if engine == "hugo" else "innk"
            (content / "shared.md").write_text("---\ntitle: Sample\n---\nremote " + label, encoding="utf8")
        (base / "innk/config.toml").write_text('content_dir="content"\nbase_url="https://innk.example/"', encoding="utf8")
        home = account / ".inn_server_config.json"
        home.write_bytes(b'{"shortcuts":{"existing":["Ctrl+L"]}}')
        before = home.read_bytes()
        with fixture(account) as port, sync_playwright() as pw:
            with editor(pw, folder) as ui:
                ui.connected("innk")
                for engine in ("Hugo", "innk"):
                    site = "sites/" + engine.lower()
                    register_site(ui, name="원격 " + engine, engine=engine, host="127.0.0.1", port=port,
                                  user="editor", password="test-only", directory=site, root="/" + site,
                                  url="https://" + engine.lower() + ".example/")
                    verify(ui, engine)
            # Reopen with a fresh browser profile, keeping only the portable client file.
            with editor(pw, folder, profile=folder / "restart-webview") as ui:
                verify(ui, "innk")
                ui.choose("원격 Hugo")
                verify(ui, "Hugo")
                ui.choose("innk")
                ui.connected("innk")
            client = json.loads((folder / "INN.local.client.json").read_text(encoding="utf8"))
            assert len(client["servers"]) == 4 and client["active_server"] == "innk"
            for engine in ("hugo", "innk"):
                profile = json.loads((base / engine / home.name).read_text(encoding="utf8"))
                assert profile["cms_config"]["engine"] == engine
                assert "ssh_config" not in profile
                assert sum(s.get("remote_site_dir") == "sites/" + engine for s in client["servers"]) == 1
        assert home.read_bytes() == before
        print("B63 OK - one SSH account, two site files, two local entries, restart and explicit site URLs")


if __name__ == "__main__":
    main()
