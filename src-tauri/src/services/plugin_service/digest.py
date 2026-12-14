"""B71. Same canonical file list and text policy as sync.rs, in a single Python process."""
import hashlib
from pathlib import Path
import sys

TEXT = {".py", ".sh", ".json", ".toml", ".txt", ".md", ".yaml", ".yml", ".js", ".ts",
        ".css", ".html", ".xml", ".svg", ".csv", ".ini", ".cfg", ".conf", ".sql", ".rs"}


def digest(folder):
    entries = []
    pending = [folder]
    while pending:
        directory = pending.pop()
        if directory.is_symlink():
            raise ValueError("symlink")
        for path in directory.iterdir():
            if path.name.startswith(".") or path.name == "__pycache__":
                continue
            if path.is_symlink() or any(c in path.name for c in ("\n", "\r", "\\")):
                raise ValueError("invalid path")
            if path.is_dir():
                pending.append(path)
                continue
            if not path.is_file():
                raise ValueError("special file")
            data = path.read_bytes()
            if path.suffix.lower() in TEXT and b"\0" not in data:
                try:
                    data.decode("utf8")
                    data = data.replace(b"\r\n", b"\n")
                except UnicodeDecodeError:
                    pass
            name = path.relative_to(folder).as_posix()
            entries.append(f"{hashlib.sha256(data).hexdigest()}  ./{name}\n")
    return hashlib.sha256("".join(sorted(entries)).encode("utf8")).hexdigest()


if __name__ == "__main__":
    print(digest(Path(sys.argv[1])))
