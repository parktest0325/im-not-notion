"""B43, CMS-05/08. Exercise the editor against a disposable SFTP v3 server on loopback."""
from contextlib import contextmanager
from pathlib import Path
import errno
import json
import os
import shutil
import shlex
import socket
import subprocess
import tempfile
import threading

import paramiko


class Account(paramiko.ServerInterface):
    def check_auth_password(self, username, password):
        if (username, password) == ("editor", "test-only"):
            return paramiko.AUTH_SUCCESSFUL
        return paramiko.AUTH_FAILED

    def check_channel_request(self, kind, chanid):
        return paramiko.OPEN_SUCCEEDED if kind == "session" else paramiko.OPEN_FAILED_ADMINISTRATIVELY_PROHIBITED


# B162. Emulate only an atomic rename on the fixed, disposable test path.
# No shell or system commands are executed by this fixture.
def policy_account(root):
    class PolicyAccount(Account):
        def check_channel_exec_request(self, channel, command):
            args = shlex.split(command.decode())
            target = "/site/content/분류/_index.md"
            if (len(args) != 5 or args[:3] != ["mv", "-fT", "--"] or args[4] != target
                    or not args[3].startswith("/site/content/분류/.inn-")
                    or Path(args[3]).parent != Path(target).parent):
                return False

            def complete():
                channel.recv(1)
                old, new = root / args[3].lstrip("/"), root / target.lstrip("/")
                assert b"visibility: private" in new.read_bytes()
                os.replace(old, new)
                channel.send_exit_status(0)
                channel.close()

            threading.Thread(target=complete, daemon=True).start()
            return True
    return PolicyAccount


def sftp_result(fn):
    def wrapped(*args):
        try:
            return fn(*args)
        except OSError as exc:
            return paramiko.SFTPServer.convert_errno(exc.errno)
    return wrapped


class Files(paramiko.SFTPServerInterface):
    def __init__(self, server, root, events):
        super().__init__(server)
        self.root = root.resolve()
        self.events = events
        self.traffic = getattr(server, 'traffic', None)

    def local(self, name):
        path = (self.root / name.lstrip("/")).resolve()
        if not path.is_relative_to(self.root):
            raise PermissionError(errno.EACCES, "outside fixture")
        return path

    @sftp_result
    def stat(self, name):
        return paramiko.SFTPAttributes.from_stat(self.local(name).stat())

    lstat = stat

    @sftp_result
    def list_folder(self, name):
        return [paramiko.SFTPAttributes.from_stat(p.stat(), p.name) for p in self.local(name).iterdir()]

    @sftp_result
    def open(self, name, flags, attr):
        file = self.local(name)
        descriptor = os.open(file, flags | getattr(os, "O_BINARY", 0), 0o600)
        writing = bool(flags & (os.O_RDWR | os.O_WRONLY))
        handle = paramiko.SFTPHandle(flags)
        # B53. Count application bytes independent of SSH framing and rekeying.
        if self.traffic is not None:
            read, write = handle.read, handle.write

            def counted_read(offset, length):
                data = read(offset, length)
                if isinstance(data, bytes) and data:
                    self.traffic.append(("read", name, len(data)))
                return data

            def counted_write(offset, data):
                self.traffic.append(("write", name, len(data)))
                return write(offset, data)

            handle.read, handle.write = counted_read, counted_write
        if writing:
            handle.writefile = os.fdopen(descriptor, "wb")
        else:
            handle.readfile = os.fdopen(descriptor, "rb")
        return handle

    @sftp_result
    def rename(self, old, new):
        target = self.local(new)
        # A standard v3 server cannot replace an existing file in a rename operation.
        if target.exists():
            return paramiko.SFTP_FAILURE
        source = self.local(old)
        # B194. Force errors both with and without a competing file.
        if target.name == "_index.md" and target.parent.name in {"blocked-index", "busy-index"}:
            if target.parent.name == "busy-index":
                target.write_bytes(b"---\nvisibility: private\n---\n")
            return paramiko.SFTP_PERMISSION_DENIED
        if source.name.startswith(".inn-") and target.name == "blocked.md" and source.read_bytes().endswith(b"reject"):
            return paramiko.SFTP_PERMISSION_DENIED
        if self.events is not None and source.name.startswith(".inn-") and target.parent.name == "retry":
            data = source.read_bytes()
            if target.name == "blocked.md" and b"/blog/retry/" in data:
                self.events.append("rejected second")
                return paramiko.SFTP_PERMISSION_DENIED
            if target.name == "a.md":
                self.events.append("updated first" if b"/blog/retry/" in data else "restored first")
        source.rename(target)
        return paramiko.SFTP_OK

    @sftp_result
    def mkdir(self, name, attr):
        self.local(name).mkdir()
        return paramiko.SFTP_OK

    @sftp_result
    def rmdir(self, name):
        self.local(name).rmdir()
        return paramiko.SFTP_OK

    @sftp_result
    def remove(self, name):
        self.local(name).unlink()
        return paramiko.SFTP_OK


@contextmanager
def fixture(root, events=None, *, account=Account):
    key = paramiko.RSAKey.generate(2048)
    stop = threading.Event()
    sessions = []
    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0))
        listener.listen()
        listener.settimeout(0.2)

        def serve():
            while not stop.is_set():
                try:
                    sock, _ = listener.accept()
                except socket.timeout:
                    continue
                connection = paramiko.Transport(sock)
                # Pin one shared algorithm for this disposable Paramiko/libssh2 fixture.
                # This also avoids depending on host moduli or platform-specific defaults.
                options = connection.get_security_options()
                options.kex = ("diffie-hellman-group14-sha256",)
                sessions.append(connection)
                connection.add_server_key(key)
                connection.set_subsystem_handler("sftp", paramiko.SFTPServer, Files, root=root, events=events)
                connection.start_server(event=threading.Event(), server=account())

        thread = threading.Thread(target=serve, daemon=True)
        thread.start()
        try:
            yield listener.getsockname()[1]
        finally:
            stop.set()
            thread.join()
            for connection in sessions:
                connection.close()


def first_server(repo, root):
    # CMS-05, B44. Use the real executable-name check in both modes.
    build = subprocess.run(
        ["cargo", "test", "--manifest-path", "src-tauri/Cargo.toml", "--locked",
         "--bin", "im_not_notion", "--no-run", "--message-format=json"],
        cwd=repo, text=True, stdout=subprocess.PIPE, check=True,
    )
    binary, = [Path(item["executable"]) for item in map(json.loads, build.stdout.splitlines())
               if item.get("executable") and item["target"]["name"] == "im_not_notion"]
    for mode in ("regular", "portable"):
        home = root / mode / "editor"
        remote = root / mode / "remote"
        home.mkdir(parents=True)
        (home / "notes").mkdir()
        (home / "notes/same.md").write_bytes(b"Markdown")
        (remote / "site/content").mkdir(parents=True)
        (remote / "site/config.toml").write_text('content_dir = "content"\n', encoding="utf-8")
        (remote / "site/content/same.md").write_bytes(b"SSH")
        app = binary
        manifest = home / "INN.local.json"
        seeds = json.dumps({"sites": [
            {"id": "hugo", "name": "Hugo", "port": 1313, "root": "hugo", "config": "hugo.toml"},
            {"id": "innk", "name": "innk", "port": 8082, "root": "innk", "config": "config.toml"},
        ]}).encode()
        manifest.write_bytes(seeds)
        if mode == "portable":
            app = home / ("INN.local.exe" if os.name == "nt" else "INN.local")
            shutil.copy2(binary, app)
            (home / ".inn_config.json").write_bytes(b"not the portable client")
            (home / "innk/content").mkdir(parents=True)
            (home / "innk/config.toml").write_text('content_dir = "content"\n', encoding="utf-8")
            (home / "innk/content/same.md").write_bytes(b"Local")
        with fixture(remote) as port:
            for restart in (False, True):
                env = {**os.environ, "WORKSPACE_TEST_HOME": str(home), "WORKSPACE_TEST_PORT": str(port)}
                if restart:
                    env["WORKSPACE_TEST_RESTART"] = "1"
                subprocess.run([app, "register_first_server_from_an_empty_home", "--ignored"],
                               cwd=home, env=env, check=True)
        assert manifest.read_bytes() == seeds
        if mode == "portable":
            assert (home / ".inn_config.json").read_bytes() == b"not the portable client"
            assert (home / "innk/content/same.md").read_bytes() == b"Local"
        else:
            assert not (home / "INN.local.client.json").exists()
        saved = json.loads((remote / ".inn_server_config.json").read_text(encoding="utf-8"))
        assert saved["cms_config"]["engine"] == "innk"
        assert saved["cms_config"]["innk_config"]["base_path"] == "/site"
        assert (remote / "site/content/same.md").read_bytes() == b"SSH"
        print(f"B44/B45 {mode} OK - unified list, first setup, restart, SSH and Markdown reconnection, removal")


def main():
    repo = Path(__file__).resolve().parents[1]
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        first_server(repo, root)
        # B194. Keep an existing uninitialized folder for the B162 policy test.
        (root / "site/content/분류").mkdir(parents=True)
        (root / "site/config.toml").write_text('content_dir = "content"\n', encoding="utf-8")
        with fixture(root, account=policy_account(root)) as port:
            subprocess.run(
                ["cargo", "test", "--manifest-path", "src-tauri/Cargo.toml", "--locked",
                 "--test", "sftp", "--", "--ignored"],
                cwd=repo, env={**os.environ, "WORKSPACE_TEST_PORT": str(port)}, check=True,
            )
        # Inspect the backing files after both the client and server have closed.
        content = root / "site/content"
        assert not (content / "blocked-index").exists()
        assert (content / "busy-index/_index.md").read_bytes() == b"---\nvisibility: private\n---\n"
        assert (content / "신규/_index.md").read_bytes() == b"---\nvisibility: public\n---\n"
        moved = (content / "rust/new.md").read_text(encoding="utf-8")
        assert "원격 글" in moved and "visibility: draft" in moved
        image, = (content / "rust/new.assets").glob("*.png")
        assert f"![](new.assets/{image.name})" in moved
        assert image.read_bytes() == b"\x89PNG\r\n\x1a\n"
        assert not (content / "개발/test.md").exists()
        assert not (content / "개발/test.assets").exists()
        recovered = (content / "blocked.md").read_text(encoding="utf-8")
        assert "original" in recovered and "reject" not in recovered
        assert (root / ".inn_server_config.json").read_bytes() == b"updated"
        assert not list(root.rglob(".inn-*")), "temporary files remain"

        # Exercise the actual registration and selection code in a separate app test
        # process, with a temporary client directory and two independent SFTP homes.
        client = root / "client"
        client.mkdir()
        hugo, innk = root / "legacy", root / "innk"
        legacy = {"cms_config": {"hugo_config": {"base_path": "/site", "content_path": "blog"}}}
        current = {"cms_config": {"engine": "innk", "innk_config": {"base_path": "/site"}}, "extension": 42}
        binding = ".inn_server_config.json"
        for home, config, text in [(hugo, legacy, "Hugo"), (innk, current, "innk")]:
            (home / "site/content/blog").mkdir(parents=True)
            (home / "site/content/blog/same.md").write_text(text, encoding="utf-8")
            (home / binding).write_text(json.dumps(config), encoding="utf-8")
        (innk / "site/config.toml").write_text('content_dir = "content"\n', encoding="utf-8")
        group = hugo / "site/content/blog/group"
        group.mkdir()
        originals = {}
        for name in ("a", "blocked"):
            data = f"![pic](/blog/group/{name}.md/img.png)".encode()
            originals[name] = data
            (group / f"{name}.md").write_bytes(data)
        events = []
        with fixture(innk) as primary, fixture(hugo, events) as second:
            subprocess.run(
                ["cargo", "test", "--manifest-path", "src-tauri/Cargo.toml", "--locked",
                 "--bin", "im_not_notion", "saved_sites_follow_the_server", "--", "--ignored"],
                cwd=repo, env={**os.environ, "WORKSPACE_TEST_PORT": str(primary),
                               "WORKSPACE_HUGO_PORT": str(second), "WORKSPACE_TEST_HOME": str(client)}, check=True,
            )
        saved = json.loads((innk / binding).read_text(encoding="utf-8"))
        assert saved["extension"] == 42 and saved["shortcuts"]["save"] == ["Ctrl+S"]
        assert (hugo / binding).read_text(encoding="utf-8") == json.dumps(legacy)
        assert (innk / "site/content/blog/same.md").read_bytes() == b"innk"
        assert (hugo / "site/content/blog/same.md").read_bytes() == b"Hugo"
        assert not list(root.rglob(".inn-*")), "temporary files remain"
        images = hugo / "site/static/blog"
        moved_image, = (images / "new #1.md").glob("*.png")
        assert not (images / "old name.md").exists()
        assert moved_image.read_bytes() == (images / "second.md" / moved_image.name).read_bytes() == b"\x89PNG\r\n\x1a\n"
        updated = (hugo / "site/content/blog/new #1.md").read_text(encoding="utf-8")
        assert f"/blog/new%20%231.md/{moved_image.name}#center" in updated
        assert events == ["updated first", "rejected second", "restored first"], events
        assert not (group.parent / "retry").exists()
        for name, data in originals.items():
            assert (group / f"{name}.md").read_bytes() == data
        print("SFTP OK - post moves, encoded Hugo images, rollback and separate settings verified on disk")


if __name__ == "__main__":
    main()
