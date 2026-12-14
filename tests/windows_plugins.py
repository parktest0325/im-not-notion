"""B55, CMS-22. Real WebView and SSH, synthetic plugin responses. No shell or crontab."""
import json
import importlib.util
from pathlib import Path
import os
import shlex
import tarfile
import threading

from playwright.sync_api import expect, sync_playwright

from loopback_sftp import Account, fixture
from windows_editor import BINARY, editor, seed, test_workspace

# B71. Run only our checked-in digest, never a command received by the SSH fixture.
script = Path(__file__).resolve().parents[1] / "src-tauri/src/services/plugin_service/digest.py"
spec = importlib.util.spec_from_file_location("plugin_digest", script)
hashes = importlib.util.module_from_spec(spec)
spec.loader.exec_module(hashes)

PLUGIN = {
    "name": "clock-demo", "version": "1", "entry": "main.py", "description": "Fixture",
    "engines": ["innk", "hugo"],
    "triggers": [
        {"type": "manual", "content": {"label": "Test action", "input": []}},
        {"type": "cron", "content": {"id": "weekly", "label": "백업 (주간)", "schedule": "0 2 * * 0"}},
        {"type": "hook", "content": {"event": "AfterFileCreate"}},
    ],
}


def encode(value):
    return (json.dumps(value, ensure_ascii=False) + "\n").encode()


class Server:
    def __init__(self, root, engine, available):
        self.root = root
        self.engine = engine
        self.available = available
        self.scheduled = []
        self.requests = []
        self.inputs = []
        self.errors = []
        self.site_id = None

    def uploaded(self):
        return self.root / "site/.inn_plugins/sites.d" / self.site_id / "upload-demo"

    def archive(self, command):
        # Simulate tar only on the generated fixture. Never run the received command.
        _, mode, filename, flag, folder, *_ = shlex.split(command.decode())
        assert flag == "-C" and filename.startswith("/site/") and folder.startswith("/site/")
        area = self.uploaded().parent.resolve()
        archive, directory = [(self.root / p.lstrip("/")).resolve() for p in (filename, folder)]
        assert archive.is_relative_to(area) and directory.is_relative_to(area)
        if mode == "-xzf":
            with tarfile.open(archive, "r:gz") as items:
                assert set(items.getnames()) == {"main.py", "plugin.json"}
                items.extractall(directory, filter="data")
        else:
            assert mode == "-czf" and directory == self.uploaded().resolve()
            with tarfile.open(archive, "w:gz") as items:
                assert b"--exclude='*/.*'" in command
                items.add(directory, arcname=".", filter=lambda entry: None if "/." in entry.name else entry)

    def account(self):
        server = self

        class Site(Account):
            def check_channel_exec_request(self, channel, command):
                if command == b"echo $HOME":
                    reply = b"/site\n"
                elif command.startswith(b"command -v crontab "):
                    if not server.available:
                        return False
                    reply = b""
                elif command.startswith(b'for d in "$HOME/.inn_plugins'):
                    old = {**PLUGIN, "name": "legacy-demo", "triggers": []}
                    del old["engines"]
                    reply = (b"---ENTRY---\nclock-demo\nfalse\n\n" + encode(PLUGIN)
                             + b"---ENTRY---\nlegacy-demo\nfalse\n\n" + encode(old))
                    if server.site_id and server.uploaded().is_dir():
                        plugin = server.uploaded()
                        disabled = b"true" if (plugin / ".disabled").exists() else b"false"
                        digest = hashes.digest(plugin).encode() if b"hashlib.sha256" in command else b""
                        reply += (b"---ENTRY---\nupload-demo\n" + disabled + b"\n" + digest + b"\n"
                                  + (plugin / "plugin.json").read_bytes())
                elif command.startswith(b"sh -c ") and b"Preserve files ignored" in command:
                    _, _, _, _, src, dst = shlex.split(command.decode())
                    assert server.root / src.lstrip("/") == server.uploaded()
                    stage = (server.root / dst.lstrip("/")).resolve()
                    assert stage.is_relative_to(server.uploaded().parent.resolve()) and stage.name == "new"
                    for name in [".disabled", ".remote-file"]:
                        (stage / name).write_bytes((server.uploaded() / name).read_bytes())
                    reply = b""
                elif command.startswith((b"tar -", b"umask 077 && tar -")):
                    try:
                        server.archive(command.removeprefix(b"umask 077 && "))
                        reply = b""
                    except Exception as error:
                        server.errors.append(error)
                        return False
                elif command.startswith(b'cat ') and command.endswith(b'upload-demo"/plugin.json'):
                    reply = (server.uploaded() / "plugin.json").read_bytes()
                elif command.startswith((b"test ! -e ", b"cat ")) and command.endswith(b'clock-demo"/plugin.json'):
                    reply = encode(PLUGIN)
                elif command.startswith(b'cd "$HOME/.inn_plugins') and b'/clock-demo"' in command:
                    reply = "run"
                elif command.startswith(b"python3 -c ") and b"inn-plugin:" in command:
                    reply = "cron"
                else:
                    return False
                threading.Thread(target=server.reply, args=(channel, reply), daemon=True).start()
                return True

        return Site()

    def reply(self, channel, action):
        try:
            channel.settimeout(10)
            if isinstance(action, bytes):
                response = action
            else:
                data = bytearray()
                while chunk := channel.recv(4096):
                    data.extend(chunk)
                    if action == "run" and data.endswith(b"\n"):
                        break
                request = json.loads(data)
                ctx = request["context"]
                assert set(ctx) == {"engine", "site_id", "base_path", "content_dir", "config_path",
                                    "content_paths", "image_path", "hidden_path"}, ctx.keys()
                assert ctx["engine"] == self.engine and ctx["base_path"] == "/site"
                assert len(ctx["site_id"]) == 64
                if self.site_id:
                    assert ctx["site_id"] == self.site_id
                self.site_id = ctx["site_id"]
                if action == "run":
                    assert request["type"] == "input"
                    self.inputs.append(request)
                    response = encode({"type": "result", "success": True, "message": "Manual fixture"})
                else:
                    assert self.available
                    op = request["action"]
                    self.requests.append(op)
                    if op != "list":
                        assert request["name"] == "clock-demo" and request["id"] == "weekly"
                        if op == "enable":
                            assert request["schedule"] == "0 2 * * 0" and request["entry"] == "main.py"
                            assert "plugin.json" in request["runner"]
                            self.scheduled = ["clock-demo:weekly"]
                        else:
                            assert op == "disable"
                            self.scheduled = []
                    response = encode(self.scheduled)
            if response:
                channel.sendall(response)
            channel.send_exit_status(0)
        except Exception as error:
            self.errors.append(error)
        finally:
            channel.close()


def install_cycle(ui, server):
    directory = server.root.parent / "plugins" / "upload-demo"
    directory.mkdir(parents=True)
    spec = {**PLUGIN, "name": "upload-demo", "triggers": []}
    (directory / "plugin.json").write_bytes(encode(spec))
    (directory / "main.py").write_bytes(b"# v1\n")
    (directory / ".local-file").write_bytes(b"not for upload")
    field = ui.page.get_by_placeholder("/path/to/local/plugins")
    field.fill(str(directory.parent))
    field.blur()
    card = ui.page.locator(".plugin-card").filter(has_text="upload-demo")
    card.get_by_role("button", name="설치", exact=True).click()
    target = server.uploaded()
    expect(card.get_by_title("사용 중지", exact=True)).to_be_visible()
    assert (target / "main.py").read_bytes() == b"# v1\n"
    expect(card.locator(".sync-status")).to_have_text("일치")
    (target / ".remote-file").write_bytes(b"server only")
    card.get_by_title("사용 중지", exact=True).click()
    expect(card.get_by_title("사용 설정", exact=True)).to_be_visible()
    (directory / "plugin.json").write_bytes(encode(dict(spec, version="2")))
    (directory / "main.py").write_bytes(b"# v2\n")
    # B71. A later remote change cancels the confirmed transfer before replacement.
    card.get_by_title("서버에 업로드").click()
    prompt = ui.page.get_by_role("dialog", name="서버에 업로드")
    expect(prompt.get_by_role("button", name="취소")).to_be_focused()
    (target / "main.py").write_bytes(b"# remote v1.1\n")
    prompt.get_by_role("button", name="업데이트", exact=True).click()
    expect(ui.page.locator(".plugin-pane [role=alert]").filter(has_text="비교 후 파일이 바뀌었습니다")).to_be_visible()
    assert (target / "main.py").read_bytes() == b"# remote v1.1\n"
    expect(card.locator(".sync-status")).to_have_text("변경 있음")
    card.get_by_title("서버에 업로드").click()
    prompt.get_by_role("button", name="업데이트", exact=True).click()
    expect(card).to_contain_text("v2")
    expect(card.locator(".sync-status")).to_have_text("일치")
    expect(card.get_by_title("사용 설정", exact=True)).to_be_visible()
    assert (target / ".disabled").exists() and (target / "main.py").read_bytes() == b"# v2\n"
    card.get_by_title("사용 설정", exact=True).click()
    expect(card.get_by_title("사용 중지", exact=True)).to_be_visible()
    assert not (target / ".disabled").exists()
    (target / "main.py").write_bytes(b"# v3\n")
    card.get_by_title("서버에서 다운로드").click()
    reverse = ui.page.get_by_role("dialog", name="원본에 복사")
    reverse.get_by_role("button", name="복사", exact=True).click()
    expect(card.locator(".sync-status")).to_have_text("일치")
    expect(ui.page.get_by_text("upload-demo 복사 완료", exact=True)).to_be_visible()
    assert (directory / "main.py").read_bytes() == b"# v3\n"
    assert (directory / ".local-file").read_bytes() == b"not for upload"
    assert (target / ".remote-file").read_bytes() == b"server only"
    assert not (directory / ".remote-file").exists() and not (target / ".local-file").exists()
    card.get_by_role("button", name="제거").click()
    modal = ui.page.get_by_role("dialog", name="플러그인 제거")
    expect(modal.get_by_role("button", name="취소")).to_be_focused()
    modal.get_by_role("button", name="제거", exact=True).click()
    expect(card.get_by_role("button", name="설치", exact=True)).to_be_visible()
    assert not target.exists() and not list(target.parent.iterdir())


def check(ui, remote, legacy, port, other):
    ui.connected("innk")
    expect(ui.button("플러그인")).to_be_enabled()  # B57
    ui.register("개발 서버", port)
    ui.button("플러그인").click()
    switch = ui.page.get_by_role("switch", name="백업 (주간)", exact=True)
    expect(switch).to_be_enabled()
    expect(switch).to_have_attribute("aria-checked", "false")
    expect(ui.page.get_by_text("legacy-demo", exact=True)).to_have_count(0)
    switch.click()
    expect(switch).to_have_attribute("aria-checked", "true")
    ui.button("플러그인 탭 닫기").click()
    ui.button("플러그인").click()
    expect(switch).to_have_attribute("aria-checked", "true")
    switch.click()
    expect(switch).to_have_attribute("aria-checked", "false")
    assert [op for op in remote.requests if op != "list"] == ["enable", "disable"]
    ui.button("Test action").click()
    expect(ui.page.get_by_text("Manual fixture", exact=True)).to_be_visible()
    assert [item["trigger"] for item in remote.inputs] == ["manual"]
    install_cycle(ui, remote)
    ui.button("플러그인 탭 닫기").click()
    ui.button("새 글").click()
    dialog = ui.page.get_by_role("dialog", name="새 글")
    dialog.get_by_label("제목").fill("Hook demo")
    dialog.get_by_label("파일 경로").fill("made")
    ui.button("만들기").click()
    expect(ui.selected).to_have_attribute("title", "/made.md")
    assert [item["trigger"] for item in remote.inputs] == ["manual", "hook"]
    assert remote.inputs[-1]["event"] == "AfterFileCreate"
    ui.register("기존 서버", other)
    ui.button("플러그인").click()
    expect(switch).to_be_disabled()
    expect(ui.page.get_by_text("legacy-demo", exact=True)).to_be_visible()
    ui.button("Test action").click()
    expect(ui.page.get_by_text("Manual fixture", exact=True).last).to_be_visible()
    assert not legacy.requests and [item["trigger"] for item in legacy.inputs] == ["manual"]
    assert legacy.site_id != remote.site_id


def main():
    if os.name != "nt" or not BINARY.is_file():
        raise SystemExit("Build the Windows release first.")
    with test_workspace() as folder:
        seed(folder)
        remote = Server(folder / "remote", "innk", True)
        legacy = Server(folder / "legacy", "hugo", False)
        with fixture(folder / "remote", account=remote.account) as port, \
                fixture(folder / "legacy", account=legacy.account) as other, sync_playwright() as pw:
            try:
                with editor(pw, folder) as ui:
                    check(ui, remote, legacy, port, other)
            finally:
                assert not remote.errors and not legacy.errors, (remote.errors, legacy.errors)
    print("B55 Windows OK - engines, optional cron, stable IDs, install/update/pull, manual runs, create hook")


if __name__ == "__main__":
    main()
