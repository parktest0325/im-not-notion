"""B151/B153. Send an owner-only request to the current site's innk process, locally or over SSH."""
import http.client
import json
import os
from pathlib import Path
import sys
import uuid


def manage(payload):
    action = payload["action"]
    if action["kind"] not in ("list", "save", "delete", "test", "open_page"):
        raise ValueError("unknown operation")
    root = Path(payload["root"]).resolve(strict=True)
    port = int(payload["port"])
    config = (root / payload["config"]).resolve(strict=True)
    if root not in config.parents or not config.is_file() or not 0 < port < 65536:
        raise ValueError("invalid site")
    data = config.parent / "data"
    data.mkdir(mode=0o700, exist_ok=True)
    if data.is_symlink() or data.resolve(strict=True) != data or not data.is_dir():
        raise ValueError("invalid directory")

    # Only a random, single-use reference goes over loopback. Even the wrong management
    # port cannot receive a bot token, request body or destination in a URL or header.
    identifier = uuid.uuid4().hex
    opening = action["kind"] == "open_page"
    prefix, route = ("visit", "/open-page/") if opening else ("notify", "/notifications/")
    filename = data / (".innk-" + prefix + "-" + identifier + ".tmp")
    raw = json.dumps(dict(config=config.name, action=action), ensure_ascii=False,
                     separators=(",", ":")).encode("utf8")
    if len(raw) > 65536:
        return {"error": "관리 요청 크기를 줄여 주세요."}
    conn = http.client.HTTPConnection("127.0.0.1", port, timeout=3 if opening else 12)
    fd = os.open(filename, os.O_CREAT | os.O_EXCL | os.O_WRONLY | getattr(os, "O_BINARY", 0), 0o600)
    try:
        with os.fdopen(fd, "wb") as f:
            f.write(raw)
        conn.request("POST", route + identifier, b"",
                     {"Origin": f"http://127.0.0.1:{port}"})
        response = conn.getresponse()
        if response.status in (404, 405):
            return {"error": "현재 서버가 이 기능을 지원하지 않습니다. innk를 업데이트하세요."}
        if response.status not in (200, 422) or filename.exists():
            return {"error": "사이트 폴더와 관리 포트, 파일 권한을 확인하세요."}
        result = json.loads(response.read(1024 * 1024))
        if not isinstance(result, dict):
            raise ValueError("invalid response")
        return result
    finally:
        conn.close()
        try:
            filename.unlink()
        except FileNotFoundError:
            pass


if __name__ == "__main__":
    try:
        result = manage(json.load(sys.stdin))
    except (OSError, RuntimeError, ValueError, TypeError, KeyError, http.client.HTTPException):
        result = {"error": "innk 실행 상태, 관리 포트와 사이트 데이터 폴더의 쓰기 권한을 확인하세요."}
    print(json.dumps(result, ensure_ascii=False))
