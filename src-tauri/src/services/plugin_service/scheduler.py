"""B55. Edit only INN markers in the connected user's crontab. Run over SSH."""
import fcntl
import json
import os
import re
import shlex
import subprocess
import sys
import tempfile
from pathlib import Path

IDENTIFIER = re.compile(r"[a-zA-Z0-9_-]{1,128}")
SITE = re.compile(r"[a-f0-9]{64}")
MONTHS = "jan feb mar apr may jun jul aug sep oct nov dec".split()
DAYS = "sun mon tue wed thu fri sat".split()
FIELDS = [(0, 59, []), (0, 23, []), (1, 31, []), (1, 12, MONTHS), (0, 7, DAYS)]
KEYWORDS = {"@yearly", "@annually", "@monthly", "@weekly", "@daily", "@midnight", "@hourly", "@reboot"}


def ordinal(value, low, high, names):
    if value.lower() in names:
        return low + names.index(value.lower())
    if re.fullmatch(r"[0-9]{1,2}", value) and low <= int(value) <= high:
        return int(value)
    raise ValueError("Invalid field in cron expression")


def schedule(value):
    if isinstance(value, str) and value in KEYWORDS:
        return value
    if not isinstance(value, str) or len(value) > 256 or not re.fullmatch(r"[a-zA-Z0-9 */,-]+", value):
        raise ValueError("Invalid cron expression")
    fields = value.split()
    if len(fields) != 5:
        raise ValueError("Expected five cron fields")
    for field, limits in zip(fields, FIELDS):
        for part in field.split(","):
            span, sep, step = part.partition("/")
            if sep and (not re.fullmatch(r"[0-9]{1,2}", step) or not int(step)
                        or (span != "*" and "-" not in span)):
                raise ValueError("Invalid cron step")
            if span != "*":
                first, dash, last = span.partition("-")
                start = ordinal(first, *limits)
                if dash and start > ordinal(last, *limits):
                    raise ValueError("Invalid cron range")
    return " ".join(fields)


def read_table():
    result = subprocess.run(["crontab", "-l"], env={**os.environ, "LC_ALL": "C"},
                            capture_output=True, timeout=15)
    if result.returncode == 0:
        return result.stdout
    # Other failures, including permission errors, must preserve the existing table.
    if (result.returncode == 1 and not result.stdout
            and re.fullmatch(rb"no crontab for [^\r\n]+", result.stderr.strip())):
        return b""
    raise RuntimeError("Could not read crontab. Check the account's cron permissions.")


def write_table(data):
    subprocess.run(["crontab", "-"], input=data, capture_output=True, timeout=15, check=True)


def publish(path, data):
    path.parent.mkdir(parents=True, mode=0o700, exist_ok=True)
    with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as output:
        tmp = Path(output.name)
        try:
            output.write(data)
            output.flush()
            os.fsync(output.fileno())
            output.close()
            os.replace(tmp, path)
        finally:
            tmp.unlink(missing_ok=True)


def marker(line, site, legacy):
    # Match the trailing marker, never arbitrary text inside an unrelated job.
    text = line.rstrip(b"\r\n").decode("utf-8", "surrogateescape")
    if text.lstrip().startswith("#"):
        return None
    job, sep, tag = text.rpartition(" # inn-plugin:")
    if not sep or not job.strip():
        return None
    parts = tag.split(":")
    if len(parts) == 3 and parts[0] == site:
        name, key = parts[1:]
        old = False
    elif legacy and len(parts) == 2:
        name, key = parts
        old = True
    else:
        return None
    if IDENTIFIER.fullmatch(name) and IDENTIFIER.fullmatch(key):
        return name, key, old
    return None


def apply(request, root):
    ctx = request["context"]
    site = ctx["site_id"]
    if not SITE.fullmatch(site) or ctx["engine"] not in ("hugo", "innk"):
        raise ValueError("Invalid site")
    legacy = ctx["engine"] == "hugo"
    action = request["action"]
    raw = read_table()
    rows = [(line, marker(line, site, legacy)) for line in raw.splitlines(keepends=True)]
    if action == "list":
        return [("legacy:" if old else "") + name + ":" + key
                for _, item in rows if item for name, key, old in (item,)]
    name, key = request["name"], request.get("id")
    if action not in ("enable", "disable", "remove") or not IDENTIFIER.fullmatch(name):
        raise ValueError("Invalid plugin action")
    if action != "remove" and not IDENTIFIER.fullmatch(key):
        raise ValueError("Invalid schedule ID")
    folder = root / "jobs.d" / site
    selected = set()
    kept = []
    for line, item in rows:
        if item and item[0] == name and (action == "remove" or
                item[1] == (request["label"] if item[2] else key)):
            if not item[2]:
                selected.add(item[1])
        else:
            kept.append(line)
    updated = b"".join(kept)
    previous = None
    job_path = None
    if action == "enable":
        expr = schedule(request["schedule"])
        # Cron treats percent specially even inside shell quotes.
        if not os.path.isabs(sys.executable) or any(ch in sys.executable for ch in "%\n\r"):
            raise ValueError("Unsupported Python path")
        command = (f'{expr} {shlex.quote(sys.executable)} "$HOME/.inn_plugins/jobs.d/{site}/run_job.py" '
                   f'{name} {key} # inn-plugin:{site}:{name}:{key}\n')
        if updated and not updated.endswith(b"\n"):
            updated += b"\n"
        updated += command.encode()
        job = {k: request[k] for k in ("context", "name", "id", "schedule", "entry")}
        job_path = folder / name / (key + ".json")
        previous = job_path.read_bytes() if job_path.exists() else None
    if read_table() != raw:
        raise RuntimeError("The crontab changed during this edit. Reload the list.")
    if job_path:
        publish(folder / "run_job.py", request["runner"].encode())
        publish(job_path, json.dumps(job).encode())
    try:
        if updated != raw:
            write_table(updated)
    except Exception:
        if job_path:
            if previous is None:
                job_path.unlink(missing_ok=True)
            else:
                publish(job_path, previous)
        raise
    if action != "enable":
        # An owner can also remove a line manually. Discard its stale description on cleanup.
        if action == "disable":
            selected.add(key)
        else:
            selected.update(p.stem for p in (folder / name).glob("*.json") if IDENTIFIER.fullmatch(p.stem))
        for old in selected:
            (folder / name / (old + ".json")).unlink(missing_ok=True)
    return []


def main():
    request = json.load(sys.stdin)
    root = Path.home() / ".inn_plugins"
    if request.get("action") == "list":
        return apply(request, root)
    os.umask(0o077)
    root.mkdir(exist_ok=True)
    with (root / ".cron.lock").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        return apply(request, root)


if __name__ == "__main__":
    try:
        print(json.dumps(main()))
    except Exception as error:
        sys.exit(str(error))
