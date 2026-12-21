"""B70. Exercise the same Python helper sent by INN over SSH."""
from pathlib import Path
import importlib.util
import json
import socket
import subprocess
import sys
import tempfile
import threading
import unittest
from unittest.mock import patch

SCRIPT = Path(__file__).resolve().parents[1] / "src-tauri/src/services/server_control.py"
spec = importlib.util.spec_from_file_location("site_control", SCRIPT)
service = importlib.util.module_from_spec(spec)
spec.loader.exec_module(service)


class Restart(unittest.TestCase):
    @unittest.skipUnless(sys.platform == "linux", "B91 Linux supervisor")
    def test_native_innk(self):
        with tempfile.TemporaryDirectory() as name, socket.socket(socket.AF_UNIX) as control:
            root = Path(name).resolve()
            path = root / ".innk.sock"
            control.bind(str(path))
            with patch.object(service, "preview", return_value="running 123") as send:
                for op in ("status", "restart"):
                    result = service.control(dict(engine="innk", root=str(root), unit="", operation=op))
                    self.assertEqual(result, "running 123")
                    send.assert_called_with(path, "innk", op)

    def test_managed(self):
        with tempfile.TemporaryDirectory() as name:
            root = Path(name).resolve()
            calls = []

            def run(args, **kwargs):
                calls.append(args)
                return subprocess.CompletedProcess(args, 0, stdout=str(root), stderr="")

            with patch.object(service.subprocess, "run", side_effect=run):
                with self.assertRaises(ValueError):
                    service.managed(root, "foo*.service", "restart")
                self.assertFalse(calls)
                with self.assertRaises(ValueError):
                    service.managed(root / "other", "blog.service", "restart")
                self.assertEqual(len(calls), 1)
                self.assertEqual(service.managed(root, "blog.service", "restart"), "running blog.service")
                self.assertEqual([call[2] for call in calls], ["show", "show", "restart", "is-active"])
                self.assertTrue(all(call[-1] == "blog.service" for call in calls))

    @unittest.skipUnless(sys.platform == "linux", "Linux preview control socket")
    def test_preview(self):
        with tempfile.TemporaryDirectory(prefix="site's preview ") as name:
            commands = []
            root = Path(name)
            with socket.socket(socket.AF_UNIX) as control:
                control.bind(str(root / ".preview.sock"))
                control.listen()
                control.settimeout(10)

                def respond():
                    for _ in range(4):
                        client, _ = control.accept()
                        with client:
                            commands.append(client.recv(64).decode("ascii"))
                            client.sendall(b"running 324")

                thread = threading.Thread(target=respond)
                thread.start()
                for engine in ("hugo", "innk"):
                    site = root / engine
                    site.mkdir()
                    for op in ("restart", "status"):
                        payload = {"engine": engine, "operation": op, "root": str(site), "unit": ""}
                        result = subprocess.run([sys.executable, "-I", "-c", SCRIPT.read_text(encoding="utf8"),
                                                 json.dumps(payload)], capture_output=True, text=True, timeout=10)
                        self.assertEqual(result.stdout.strip(), "running 324", result.stderr)
                thread.join()
                self.assertEqual(commands, ["restart hugo", "status hugo", "restart innk", "status innk"])

    @unittest.skipUnless(sys.platform == "linux", "Linux process identity")
    def test_direct_requires_one_matching_site(self):
        with tempfile.TemporaryDirectory() as name:
            root = Path(name)
            proc = root / "proc"
            proc.mkdir()
            (proc / "cwd").symlink_to(root)
            (root / "innk").touch()
            (proc / "exe").symlink_to(root / "innk")
            for cmdline, ok in [(b"innk\0serve\0--config\0preview.toml\0", True),
                                (b"innk\0check\0--config\0preview.toml\0", False),
                                (b"innk\0serve\0--config\0other.toml\0", False)]:
                (proc / "cmdline").write_bytes(cmdline)
                self.assertEqual(bool(service.active_command(proc, root, "innk", "", "preview.toml")), ok)
                self.assertFalse(service.active_command(proc, root, "hugo", "", "preview.toml"))
                self.assertFalse(service.active_command(proc, root.parent, "innk", "", "preview.toml"))


if __name__ == "__main__":
    unittest.main()
