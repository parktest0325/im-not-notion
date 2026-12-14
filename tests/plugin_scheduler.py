"""B55. Run on Linux. No daemon and no access to the user's crontab."""
import fcntl
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

SERVICES = Path(__file__).resolve().parents[1] / "src-tauri/src/services/plugin_service"
sys.path.insert(0, str(SERVICES))
import scheduler
import run_job


class TestFiles(unittest.TestCase):
    def test_b55_private_files_stay_local_to_the_server(self):
        with tempfile.TemporaryDirectory() as temp:
            home = Path(temp)
            old, new = home / "installed site", home / "replacement"
            (old / "nested name/.metadata").mkdir(parents=True)
            new.mkdir()
            (old / ".disabled").touch()
            (old / "nested name/.metadata/data").write_text("local")
            (old / "main.py").write_text("old")
            (new / "main.py").write_text("new")
            script = (SERVICES / "preserve.sh").read_text()
            subprocess.run(["sh", "-c", script, "sh", str(old), str(new)], check=True)
            self.assertEqual((new / "main.py").read_text(), "new")
            self.assertTrue((new / ".disabled").is_file())
            self.assertEqual((new / "nested name/.metadata/data").read_text(), "local")
            archive = home / "download.tgz"
            subprocess.run(["tar", "-czf", archive, "-C", new, "--exclude=*/.*",
                            "--exclude=*/__pycache__", "."], check=True)
            import tarfile
            with tarfile.open(archive) as files:
                self.assertEqual([m.name for m in files if m.isfile()], ["./main.py"])


class TestTable(unittest.TestCase):
    def test_b55_no_table_and_inaccessible_table_are_distinct(self):
        with patch.object(scheduler.subprocess, "run") as run:
            run.return_value = subprocess.CompletedProcess([], 1, b"", b"no crontab for test\n")
            self.assertEqual(scheduler.read_table(), b"")
            self.assertEqual(run.call_args.kwargs["env"]["LC_ALL"], "C")
            for status, output, problem in [(1, b"", b"Access denied"), (1, b"", b""),
                                            (1, b"partial", b"no crontab for test"), (2, b"", b"unknown")]:
                run.return_value = subprocess.CompletedProcess([], status, output, problem)
                self.assertRaises(RuntimeError, scheduler.read_table)
            run.return_value = subprocess.CompletedProcess([], 0, b"\xff\n", b"")
            self.assertEqual(scheduler.read_table(), b"\xff\n")


class TestScheduler(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.home = Path(temp.name)
        self.root = self.home / ".inn_plugins"
        self.site = "a" * 64
        self.name = "blog-backup"
        self.key = "weekly-backup"
        self.folder = self.root / "jobs.d" / self.site
        self.ctx = dict(engine="innk", site_id=self.site, base_path="/site 한글 %p",
                        content_dir="articles", config_path="preview.toml")
        self.data = dict(name=self.name, id=self.key, label="주간 백업 (3 AM)", entry="main.py",
                         schedule="0 19 * * 0", context=self.ctx,
                         runner=(SERVICES / "run_job.py").read_text())
        self.other = b"# preserve comments and raw values \xff\nSHELL=/bin/sh\n0 1 * * * echo another\n"
        self.table = self.other
        self.writes = []
        for target, fn in (("read_table", lambda: self.table), ("write_table", self.write)):
            mocked = patch.object(scheduler, target, fn)
            mocked.start()
            self.addCleanup(mocked.stop)

    def write(self, data):
        self.writes.append(data)
        self.table = data

    def call(self, action, **args):
        return scheduler.apply(dict(self.data, action=action, **args), self.root)

    def test_b55_schedule_validation(self):
        for expr in ("*/10 * * * *", "0 0 1 * *", "0 19 * * 0", "0 3 * * *", "@monthly",
                     "30 9 * jan,mar mon-fri", "0 1-4/2 1 * 0,6"):
            self.assertEqual(scheduler.schedule(expr), expr)
        for bad in ("61 * * * *", "a b c d e", "0 24 * * 7", "*/0 * * * *", "* * * * 8",
                    "@unknown", "*/10 * * * *\n", "0 3 * * * %", "0 * 0 * *","0 * * * 5-1"):
            with self.assertRaises(ValueError, msg=bad):
                self.call("enable", schedule=bad)
        self.assertFalse(self.writes)

    def test_b55_repeat_and_site_boundaries(self):
        self.call("enable")
        self.call("enable", label="Renamed")
        self.assertEqual(len(self.writes), 1)
        self.assertNotIn(b" %p", self.table)
        self.assertTrue(self.table.startswith(self.other))
        self.assertEqual(self.call("list"), ["blog-backup:weekly-backup"])
        other = dict(self.ctx, site_id="b" * 64)
        self.call("enable", context=other)
        self.call("enable", id="another")
        self.call("enable", name="blog-backup-extra")
        self.call("disable")
        self.assertEqual(set(self.call("list")), {"blog-backup:another", "blog-backup-extra:weekly-backup"})
        self.call("remove")
        self.assertEqual(self.call("list", context=other), ["blog-backup:weekly-backup"])
        self.assertEqual(self.call("list"), ["blog-backup-extra:weekly-backup"])
        self.call("remove", context=other)
        self.call("remove", name="blog-backup-extra")
        self.assertEqual(self.table, self.other)

    def test_b55_only_hugo_owns_old_markers(self):
        self.table += b"0 1 * * * old-action # inn-plugin:blog-backup:old_label\n"
        self.assertFalse(self.call("list"))
        self.call("remove")
        hugo = dict(self.ctx, engine="hugo")
        self.assertEqual(self.call("list", context=hugo), ["legacy:blog-backup:old_label"])
        self.call("enable", context=hugo, label="old_label")
        self.assertNotIn(b"old-action", self.table)

    def test_b55_cleanup_after_manual_crontab_changes(self):
        self.call("enable")
        self.call("enable", id="other")
        directory = self.folder / self.name
        self.table = self.other
        self.call("disable")
        self.assertFalse((directory / (self.key + ".json")).exists())
        self.assertTrue((directory / "other.json").exists())
        self.call("remove")
        self.assertFalse(list(directory.glob("*.json")))
        self.assertEqual(len(self.writes), 2)

    def test_b55_error_preserves_table_and_job(self):
        with patch.object(scheduler, "read_table", side_effect=OSError("denied")):
            with self.assertRaises(OSError):
                self.call("enable")
        with patch.object(scheduler, "read_table", side_effect=[self.table, self.table + b"new\n"]):
            with self.assertRaises(RuntimeError):
                self.call("enable")
        self.assertFalse(self.writes)
        self.call("enable")
        job = self.folder / self.name / (self.key + ".json")
        before = job.read_bytes()
        with patch.object(scheduler, "write_table", side_effect=OSError("denied")):
            with self.assertRaises(OSError):
                self.call("enable", schedule="@daily")
        self.assertEqual(job.read_bytes(), before)
        self.assertEqual(job.stat().st_mode & 0o777, 0o600)

    def test_b55_runner_is_bound_to_manifest_and_never_prompts(self):
        self.call("enable")
        plugin = self.root / "sites.d" / self.site / self.name
        plugin.mkdir(parents=True)
        manifest = dict(name=self.name, engines=["innk"], entry="main.py",
                        triggers=[dict(type="cron", content=dict(id=self.key, label="ℕ", schedule=self.data["schedule"]))])
        path = plugin / "plugin.json"
        path.write_text(json.dumps(manifest))
        script = plugin / "main.py"
        script.write_text("import json, sys\nfrom pathlib import Path\n"
                          "Path('payload').write_text(sys.stdin.readline())\n"
                          "print(json.dumps(dict(success=True)))\n")
        subprocess.run([sys.executable, "-B", self.folder/"run_job.py", self.name, self.key], check=True)
        self.assertEqual(json.loads((plugin / "payload").read_text()),
                         dict(type="input", trigger="cron", trigger_id=self.key, context=self.ctx))
        (plugin / "payload").unlink()

        def run():
            run_job.run(self.folder, self.name, self.key)

        with (self.folder / (self.name + ".lock")).open("a") as lock:
            fcntl.flock(lock, fcntl.LOCK_EX)
            self.assertRaises(BlockingIOError, run)
        (plugin / ".disabled").touch()
        self.assertRaises(RuntimeError, run)
        (plugin / ".disabled").unlink()
        for changed in (dict(engines=["hugo"]),dict(entry="other.py"),dict(triggers=[])):
            path.write_text(json.dumps(dict(manifest, **changed)))
            self.assertRaises(RuntimeError, run)
        self.assertFalse((plugin / "payload").exists())
        path.write_text(json.dumps(manifest))
        script.write_text("""print('{"type":"prompt"}')
print('{"success":true}')
""")
        self.assertRaisesRegex(RuntimeError, "prompt", run)
        script.write_text("""print('{"success":false}')""")
        self.assertRaisesRegex(RuntimeError, "success", run)


if __name__ == "__main__":
    unittest.main()
