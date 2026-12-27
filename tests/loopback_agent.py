"""B53, CMS-20. Count the actual SFTP file bytes and agent JSON on loopback."""
from pathlib import Path
import json
import os
import shutil
import subprocess
import tempfile
import threading

from loopback_sftp import Account, fixture

REPO = Path(__file__).resolve().parents[1]
LONG = "/site/content/한글/long.md"


def build():
    subprocess.run(["cargo", "build", "--locked", "--manifest-path", "inn-agent/Cargo.toml"],
                   cwd=REPO, check=True)
    return REPO / "inn-agent/target/debug" / ("inn-agent.exe" if os.name == "nt" else "inn-agent")


def large_post():
    header = "\ufeff---\r\nid: 26de4429-4134-42da-8ae3-37efcc34b058\r\ntitle: 첫 글\r\ntags: [Rust, 기술]\r\n---\r\n🚀\r\n"
    end = b"\r\nend\r\n"
    return header.encode() + b"x" * (102400 - len(header.encode()) - len(end)) + end


class AgentFixture:
    """Only the fixture's own compiled helper may run. There is no shell."""
    def __init__(self, root, binary):
        self.traffic = []
        self.commands = []
        self.requests = []
        self.errors = []
        site = root / "site"
        site.mkdir(exist_ok=True)
        self.binary = Path(shutil.copy2(binary, site / binary.name))
        if os.name == "nt":
            (site / "inn-agent").touch()  # simulate a Linux filename in SFTP stat

    def account(self):
        test = self

        class AgentAccount(Account):
            traffic = test.traffic

            def check_channel_exec_request(self, channel, command):
                test.commands.append(command)
                if command not in (b"'/site/inn-agent' --stdio", b"'/old/inn-agent' --stdio"):
                    return False
                threading.Thread(target=test.respond, args=(channel, command), daemon=True).start()
                return True
        return AgentAccount()

    def respond(self, channel, command):
        try:
            raw = bytearray()
            while block := channel.recv(65536):
                raw.extend(block)
            request = json.loads(raw)
            self.traffic.append(("agent", request["op"], len(raw)))
            # B168. Simulate an older protocol-1 helper and a stale response.
            if request["op"] == "folder_inventory" and request["directory"] == "content/old-summary":
                data = b'{"status":"invalid"}'
            elif request.get("folders") and request.get("directory") == "content/legacy-order":
                data = b'{"status":"invalid"}'
            elif request.get("folders") and request.get("directory") == "content/stale-order":
                data = b'{"status":"post_states","entries":{},"folder_order":["alpha","alpha"]}'
            elif command == b"'/old/inn-agent' --stdio":
                data = b'{"status":"ready","protocol":0}'
            else:
                process = subprocess.run([self.binary, "--stdio"], input=bytes(raw), cwd=self.binary.parent.parent,
                                         capture_output=True, check=True, timeout=15,
                                         creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
                data = process.stdout
                if '"failed"' in data.decode():
                    print("Agent failed:", request["op"], request.get("path"), process.stderr.decode())
            reply = json.loads(data)
            self.requests.append((request, reply, len(raw), len(data)))
            if request.get("path") == "content/lost.md" and request["op"] == "patch":
                data = b"{"  # publication succeeded, reply was truncated
            channel.sendall(data)
            channel.send_exit_status(0)
        except Exception as error:
            self.errors.append(error)
            channel.send_exit_status(1)
        finally:
            channel.close()


def main():
    binary = build()
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        remote = AgentFixture(root, binary)
        for folder in ("site", "missing", "old", "denied"):
            base = root / folder
            (base / "content").mkdir(parents=True)
            (base / "config.toml").write_bytes(b'content_dir = "content"\n')
            (base / "content/plain.md").write_bytes(large_post())
            if folder in ("old", "denied"):
                (base / "inn-agent").touch()
        content = root / "site/content"
        (root / "site/config.toml").write_text("content_dir='content'\ntheme='sample'\n", encoding="utf8")
        theme = root / "site/themes/sample"
        theme.mkdir(parents=True)
        (theme / "theme.toml").write_text("folder_navigation=true\n", encoding="utf8")
        for parent in ("menu", "plain-order", "legacy-order", "stale-order"):
            # B191. Exercise accelerated ordering and both SFTP fallbacks.
            for name, label in (("_alpha", "Zulu"), ("zeta", "Alpha")):
                sub = content / parent / name
                sub.mkdir(parents=True)
                (sub / "_index.md").write_text(
                    f"---\ntitle: {label}\nweight: 1\n---\n" + "x"*102400, encoding="utf8")
            (content / parent / "post.md").write_text(
                "---\nvisibility: private\nprotected: true\n---\n", encoding="utf8")
        (content / "한글").mkdir()
        (content / "한글/long.md").write_bytes(large_post())
        (content / "lost.md").write_bytes(large_post())
        (content / "old.md").write_bytes(large_post().replace(b"id: 26de4429-4134-42da-8ae3-37efcc34b058\r\n", b""))
        (content / "hidden/posts").mkdir(parents=True)
        (content / "hidden/posts/note.md").write_bytes(b'+++\ntags = ["TOML"]\n+++\nHugo contents')
        # B192. A large article and notes in a nested policy must stay on the remote.
        for folder in ("_summary", "plain-summary", "old-summary"):
            base = content / folder
            (base / "one/_two").mkdir(parents=True)
            (base / "file.md").write_bytes(b"---\nvisibility: public\ntitle: SecretTitle\n---\n" + b"x" * 102400)
            (base / "one/_index.md").write_bytes(b"---\nvisibility: private\n---\n" + b"x" * 102400)
            (base / "one/private.md").write_bytes(b"---\nvisibility: private\n---\n")
            (base / "one/_two/deep.md").write_bytes(b"---\nvisibility: public\nprotected: true\n---\n")
            (base / "one/_two/other.md").write_bytes(b"---\nvisibility: draft\n---\n")
        scope = content / "_work/__deep"
        scope.mkdir(parents=True)
        for name in ("post.md", "_local.md", "_index.md"):
            (scope / name).write_bytes(b"---\ntitle: Test\n---\nMark191")
        for directory in ("long.assets", ".cache", "_skip.assets"):
            (content / directory).mkdir()
            (content / directory / "no.md").write_bytes("---\ntags: [Rust, 기술]\n---\n고침".encode())

        with fixture(root, account=remote.account) as port:
            subprocess.run(["cargo", "test", "--locked", "--manifest-path", "src-tauri/Cargo.toml",
                            "--test", "agent", "--", "--ignored", "--nocapture"], cwd=REPO,
                           env={**os.environ, "WORKSPACE_TEST_PORT": str(port),
                                "WORKSPACE_TEST_SITE": str(root / "site")}, check=True)
        assert not remote.errors, remote.errors
        # B189. One initial download, then a small patch even for a long Hugo page.
        index = "content/hidden/posts/_index.md"
        read = sum(n for op, path, n in remote.traffic if op == "read" and path == "/site/" + index)
        assert read == (content / "hidden/posts/_index.md").stat().st_size, read
        patch, = [n for req, _, n, _ in remote.requests if req.get("path") == index and req["op"] == "patch"]
        assert patch < 350, patch
        print(f"B189: Hugo page {read} B, one download and {patch} B metadata patch OK")
        menu = [(req, reply) for req,reply,*_ in remote.requests if req.get("directory") == "content/menu"]
        assert len(menu) == 1 and menu[0][0]["folders"] == ["_alpha", "zeta"]
        assert menu[0][1]["folder_order"] == ["zeta", "_alpha"]
        assert not any(op == "read" and "/content/menu/" in path for op, path, _ in remote.traffic)
        legacy = [req for req,*_ in remote.requests if req.get("directory") == "content/legacy-order"]
        assert [bool(req.get("folders")) for req in legacy] == [True, False, False], legacy
        assert all(0 < sum(n for op, path, n in remote.traffic
                           if op == "read" and f"/{parent}/" in path and path.endswith("/_index.md")) < 102400
                   for parent in ("plain-order", "stale-order", "legacy-order"))
        print("B168/B191: underscore ordering with one metadata request, no menu file downloads, SFTP and old agent fallback OK")
        summaries = [(req, reply, sent, received) for req, reply, sent, received in remote.requests
                     if req["op"] == "folder_inventory"]
        assert [req["directory"] for req, *_ in summaries] == [
            "content/_summary", "content/old-summary", "content/posts"]
        _, result, sent, received = summaries[0]
        assert "SecretTitle" not in json.dumps(result) and received < 320
        assert not any(op == "read" and "/content/_summary/" in path for op, path, _ in remote.traffic)
        assert summaries[-1][0]["hidden"] == "content/hidden/posts"
        for folder in ["old-summary", "plain-summary"]:
            byte_count = sum(n for op, path, n in remote.traffic if op == "read" and f"/content/{folder}/" in path)
            assert 0 < byte_count < 102400, byte_count
        print(f"B192: folder inventory {sent} B request, {received} B reply, no body downloads, SFTP fallback OK")
        assert not list(content.rglob(".inn-*"))
        assert remote.commands[:2] == [b"'/denied/inn-agent' --stdio", b"'/old/inn-agent' --stdio"]
        assert all(cmd == b"'/site/inn-agent' --stdio" for cmd in remote.commands[2:])
        # Exactly the initial download and an explicit reload after an external change.
        assert sum(n for op, path, n in remote.traffic if op == "read" and path == LONG) == 204800 + len(' 고침'.encode())
        # The same emoji edit on plain SFTP v3 requires an upload, original comparison
        # and backup comparison on this server that cannot overwrite using rename.
        plain = sum(n for op, path, n in remote.traffic if op == "read" and (
            path == "/site/content/plain.md" or path.startswith("/site/content/.inn-backup-"))) - 102400
        upload = sum(n for op, path, n in remote.traffic if op == "write" and path.startswith("/site/"))
        assert (plain, upload) == (204800, 102400), (plain, upload)
        assert sum(n for op, path, n in remote.traffic if op == "read" and path.endswith("/posts/note.md")) == len(
            b'+++\ntags = ["TOML"]\n+++\nHugo contents')
        assert (content / "lost.md").read_bytes() == large_post() + b"written once"
        generated, = [(req["edits"], n) for req, _, n, _ in remote.requests
                      if req.get("path") == "content/old.md" and req["op"] == "patch"]
        assert len(generated[0]) == 2 and generated[1] < 350
        rows = [(req["op"], reply["status"], sent, received) for req, reply, sent, received in remote.requests
                if req.get("path") == LONG.removeprefix("/site/")]
        assert [row[1] for row in rows if row[0] == "patch"] == ["revision", "revision", "conflict", "conflict"], rows
        assert all(sent < 350 and received < 110 for _, _, sent, received in rows), rows
        assert max(received for req, _, _, received in remote.requests if req["op"] == "search") < 200
        print("B53 OK - 102400-byte document, JSON payload bytes (request, response), excluding SSH framing:")
        print(rows)
        print(f"Same edit with SFTP v3 fallback: {plain} B read, {upload} B written after first open.")
        print("SFTP read 102400 + 102407 bytes on first open and external reload, no Markdown re-upload on patch, conflict or lost response.")


if __name__ == "__main__":
    main()
