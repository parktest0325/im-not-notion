"""B55. Run one explicitly enabled INN job. No daemon or network listener."""
import fcntl
import hashlib
import json
import os
import re
import subprocess
import sys
from pathlib import Path

ID = re.compile(r"[A-Za-z0-9_-]{1,128}")


def trigger_id(item):
    if "id" in item:
        return item["id"]
    label = item["label"]
    return label if ID.fullmatch(label) else "legacy-" + hashlib.sha256(label.encode()).hexdigest()


def target(directory, job):
    if (directory / ".disabled").exists():
        raise RuntimeError("Plugin is disabled")
    manifest = json.loads((directory / "plugin.json").read_text(encoding="utf-8-sig"))
    engines = manifest.get("engines", ["hugo"])
    matches = [t["content"] for t in manifest["triggers"] if t["type"] == "cron"
               and trigger_id(t["content"]) == job["id"]]
    if (manifest["name"] != job["name"] or manifest["entry"] != job["entry"]
            or not isinstance(engines, list) or not set(engines) <= {"innk", "hugo"}
            or job["context"]["engine"] not in engines
            or len(matches) != 1 or matches[0]["schedule"] != job["schedule"]):
        raise RuntimeError("Plugin or schedule changed. Re-enable the schedule in INN.")
    entry = directory / manifest["entry"]
    if not entry.is_file() or directory.resolve() not in entry.resolve().parents:
        raise ValueError("Plugin entry is missing")
    return entry


def run(folder, name, key):
    if not ID.fullmatch(name) or not ID.fullmatch(key):
        raise ValueError("Invalid scheduled action")
    root = folder.parent.parent
    with (folder / (name + ".lock")).open("a") as lock:
        # Manual actions and hooks acquire this same file with flock.
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        job = json.loads((folder / name / (key + ".json")).read_text(encoding="utf8"))
        ctx = job["context"]
        if (job["name"], job["id"], ctx["site_id"]) != (name, key, folder.name):
            raise ValueError("Scheduled site or action changed")
        plugins = root if ctx["engine"] == "hugo" else root / "sites.d" / ctx["site_id"]
        directory = plugins / name
        entry = target(directory, job)
        args = [sys.executable, "-B", str(entry)] if entry.suffix == ".py" else [str(entry)]
        payload = {"type": "input", "trigger": "cron", "trigger_id": key, "context": ctx}
        result = subprocess.run(args, input=json.dumps(payload) + "\n", cwd=directory,
                                capture_output=True, encoding="utf8", timeout=1800, check=True)
        success = None
        for line in result.stdout.splitlines():
            try:
                message = json.loads(line)
            except ValueError:
                continue
            if not isinstance(message, dict):
                continue
            if message.get("type") == "prompt":
                raise RuntimeError("Scheduled actions cannot prompt for input")
            if message.get("type", "result") == "result" and "success" in message:
                success = message["success"]
        if success is not True:
            raise RuntimeError("Scheduled plugin did not report success")


if __name__ == "__main__":
    os.umask(0o077)
    try:
        run(Path(__file__).resolve().parent, *sys.argv[1:])
    except BlockingIOError:
        sys.exit("This plugin is already running on this site.")
    except Exception as error:
        sys.exit(str(error))
