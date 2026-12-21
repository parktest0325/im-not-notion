"""B89. Check recovery with a disposable config and loopback SSH only."""
import json
from windows_editor import BINARY, editor, expect, fixture, seed, sync_playwright, test_workspace


def check(binary=BINARY):
    expect.set_options(timeout=12000)
    with test_workspace() as folder, sync_playwright() as pw:
        seed(folder, binary=binary)
        path = folder / "INN.local.client.json"
        with fixture(folder / "legacy") as port:
            def entry(name):
                return dict(id=name, name=name, ssh_config=dict(
                    host="127.0.0.1", port=str(port), username="editor", password="foreign-" + name))

            path.write_text(json.dumps(dict(active_server="first", servers=[
                entry("first"), entry("second")])), encoding="utf8")
            original = path.read_bytes()
            with editor(pw, folder) as ui:
                password = ui.field("비밀번호")
                expect(password).to_be_focused()
                expect(password).to_have_value("")
                assert path.read_bytes() == original
                ui.button("연결 목록").click()
                expect(ui.page.get_by_title("second 연결", exact=True)).to_be_visible()
                ui.page.get_by_title("first 연결", exact=True).click()
                password.fill("test-only")
                ui.button("저장 후 연결").click()
                ui.connected("first")
                data = path.read_text(encoding="utf8")
                assert "test-only" not in data and "foreign-first" not in data
                assert json.loads(data)["servers"][1]["ssh_config"]["password"] == "foreign-second"
            with editor(pw, folder) as ui:
                ui.connected("first")
                ui.choose("second")
                expect(ui.field("비밀번호")).to_be_focused()
    print(binary, "B89 OK")


if __name__ == "__main__":
    check()
