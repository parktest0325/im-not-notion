"""B53, CMS-20. Exercise a release binary in a throwaway site on Linux."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
from pathlib import Path
import shutil
import stat
import subprocess
import tempfile


def sha(data):
    return hashlib.sha256(data).hexdigest()


def check(root, binary, runner):
    site = root / "블로그's site"
    content = site / "content"
    content.mkdir(parents=True)
    binary = Path(shutil.copy2(binary, site / "inn-agent"))
    binary.chmod(0o755)
    cmd = [*runner, str(binary)]
    version = subprocess.check_output([*cmd, "--version"], text=True)
    assert "protocol 1" in version
    assert "inn-agent" in subprocess.check_output(cmd, text=True)

    def ask(op, **fields):
        raw = json.dumps(dict(op=op, **fields), ensure_ascii=False).encode()
        out = subprocess.run([*cmd, "--stdio"], input=raw, cwd=root,
                             check=True, capture_output=True, timeout=15)
        assert not out.stderr
        return json.loads(out.stdout)

    name = "content/글.md"
    file = site / name
    base = "\ufeff---\r\nweight: 5\r\ntags: [Rust]\r\n---\r\n🚀\r\n".encode() + b"a" * 102400 + b"\n"
    file.write_bytes(base)
    file.chmod(0o640)
    assert ask("hello") == {"status": "ready", "protocol": 1}
    assert ask("hash", path=name) == {"status": "revision", "revision": sha(base)}
    outside = root / "else.md"
    outside.write_bytes(b"untouched")
    (content / "indirect.md").symlink_to(outside)
    (content / "folder").symlink_to(root, target_is_directory=True)
    for invalid in ["../else.md", "/etc/config.md", "config.toml", ".hidden.md",
                    "content/indirect.md", "content/folder/else.md", "content/../else.md"]:
        assert ask("hash", path=invalid)["status"] == "failed", invalid
    assert ask("hash", path=name, unused=True)["status"] == "invalid"
    assert ask("hash", path="content/missing.md")["status"] == "conflict"
    at = base.index("🚀".encode())
    for edits in [[[at+1, at+4, ""]], [[at, at+4, ""], [at, at+4, ""]], [[0, 0, "wrong"]]]:
        assert ask("patch", path=name, base=sha(base), target=sha(base), edits=edits)["status"] == "invalid"
    assert file.read_bytes() == base
    file.chmod(0o440)
    assert ask("patch", path=name, base=sha(base), target=sha(base+b"!"),
               edits=[[len(base), len(base), "!"]])["status"] == "failed"
    file.chmod(0o640)

    def update(suffix):
        new = base[:at] + "한글".encode() + base[at+4:] + suffix.encode()
        result = ask("patch", path=name, base=sha(base), target=sha(new),
                     edits=[[at, at+4, "한글"], [len(base), len(base), suffix]])
        return result, new

    with ThreadPoolExecutor(max_workers=4) as pool:
        results = list(pool.map(update, ["1", "2", "3", "4"]))
    winner, = [data for reply, data in results if reply["status"] == "revision"]
    assert sum(r["status"] == "conflict" for r, _ in results) == 3, [r for r, _ in results]
    assert file.read_bytes() == winner
    assert stat.S_IMODE(file.stat().st_mode) == 0o640
    assert update("stale")[0]["status"] == "conflict"
    assert ask("hash", path=name)["revision"] == sha(winner)
    hits = ask("search", directory="content", query="한글", tags=["rusT"], all=True, innk=False)
    assert hits["matches"] == [{"path": "글.md", "line": 5, "text": "한글"}]
    # B79. Older editors still receive the B69 visibility map. New ones get lock flags too.
    (content / "locked.md").write_bytes(b"---\nvisibility: private\npassword_hash: '$argon2id$fixture'\n---\nInside\n")
    (content / "draft.md").write_bytes(b"---\nprotected: true\n---\nDraft\n")
    old = ask("publications", directory="content")
    assert old["status"] == "publications" and old["entries"]["locked.md"] == "private"
    state = ask("publications", directory="content", include_protection=True)
    assert state["status"] == "post_states" and "folder_order" not in state
    # B83. A protected draft and a private individual lock remain distinguishable on the wire.
    assert state["entries"]["locked.md"] == {"visibility": "private", "protected": True, "individual": True}
    assert state["entries"]["draft.md"] == {"visibility": "draft", "protected": True, "individual": False}
    assert state["entries"]["글.md"] == {"visibility": "draft", "protected": False}
    assert "fixture" not in json.dumps(state) and "Inside" not in json.dumps(state)
    # B168. Folder ranking is opt-in and returns only a permutation of names.
    # The helper must never follow a symlink to a policy outside the blog.
    for name, title in [("a", "Zulu"), ("z", "Alpha")]:
        folder = content / name
        folder.mkdir()
        (folder / "_index.md").write_text(
            f"---\ntitle: {title}\nweight: 3\nvisibility: private\n---\nNotes\n", encoding="utf8")
    policy = root / "external-policy.md"
    policy.write_text("---\nweight: -99\n---\n", encoding="utf8")
    (content / "bad").mkdir()
    (content / "bad/_index.md").symlink_to(policy)
    ordered = ask("publications", directory="content", include_protection=True, folders=["a", "bad", "z"])
    assert ordered == {**state, "folder_order": ["z", "a", "bad"]}, ordered
    for names in [["a", "a"], ["../a"], ["a/z"], ["_internal"], ["a.assets"]]:
        assert ask("publications", directory="content", include_protection=True, folders=names)["status"] == "failed"
    hits = ask("search", directory="content", query="Inside", tags=[], all=False, innk=True)
    assert hits["matches"] == [{"path": "locked.md", "line": 5, "text": "Inside", "private": True,
                                "protected": True, "individual": True, "draft": False}]
    draft = ask("search", directory="content", query="Draft", tags=[], all=False, innk=True)
    assert draft["matches"] == [{"path": "draft.md", "line": 4, "text": "Draft",
                                 "protected": True, "individual": False, "draft": True}]
    (content / "blog/sub").mkdir(parents=True)
    (content / "blog/sub/deep.md").write_bytes(b"deep")
    (content / "blog/one.md").write_bytes(base)
    entries = ask("tree", directory="content", sections=["blog", "hidden/blog"], depth=1)["entries"]
    assert entries == [{"path": "blog/one.md", "directory": False, "weight": 5},
                       {"path": "blog/sub", "directory": True}]
    static = site / "static"
    static.mkdir()
    (static / "pic.png").write_bytes(b"\x89PNG\r\n\x1a\n")
    (static / "link.png").symlink_to(outside)
    reply = ask("copy_images", directory="static", post="blog/one.md",
                sources=["pic.png", "missing.png", "link.png", "../else.md"])
    assert reply["names"] == ["pic.png", None, None, None]
    assert (static / "blog/one.md/pic.png").read_bytes() == (static / "pic.png").read_bytes()
    assert outside.read_bytes() == b"untouched"
    assert not list(site.rglob(".inn-*"))
    print("B53", version.strip(), "OK - Linux permissions, UTF-8, conflicts, four simultaneous saves, search, tree and images")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("binary", type=Path)
    parser.add_argument("--runner")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="inn-test-") as temp:
        check(Path(temp), args.binary, [args.runner] if args.runner else [])
