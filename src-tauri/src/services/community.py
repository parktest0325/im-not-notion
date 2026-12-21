"""B93. Talk to the loopback management server on the same host, without proxies."""
import http.client
import json
import os
import sys
from urllib.parse import urlencode


def manage(payload):
    port = payload["port"]
    action = payload["action"]
    kind = action["kind"]
    db = os.path.join(payload["root"], payload["database"])

    def request(path, form=None):
        conn = http.client.HTTPConnection("127.0.0.1", port, timeout=6)
        try:
            if form is None:
                conn.request("GET", path)
            else:
                conn.request("POST", path, urlencode(form), {
                    "Origin": f"http://127.0.0.1:{port}",
                    "Content-Type": "application/x-www-form-urlencoded",
                })
            response = conn.getresponse()
            if response.status != (200 if form is None else 303):
                raise ValueError("unexpected response")
            return response.read()
        finally:
            conn.close()

    def load():
        report = json.loads(request("/community.json"))
        if not report.get("database") or not os.path.samefile(db, report["database"]):
            raise ValueError("wrong workspace")
        return {"messages": report["messages"], "accounts": report["accounts"]}

    report = load()
    if kind == "list":
        return report
    if kind == "delete":
        if not any(row["id"] == action["id"] for row in report["messages"]):
            return {"error": "이미 삭제된 글입니다. 새로고침하세요."}
        request("/delete/" + str(action["id"]), {})
    elif kind in ("block", "unblock", "purge"):
        fields = {k: action[k] for k in ("provider", "subject")}
        if not any(all(row[k] == v for k, v in fields.items()) for row in report["accounts"]):
            return {"error": "계정이 변경되었습니다. 새로고침하세요."}
        fields["operation"] = kind
        if kind == "purge":
            if action.get("confirm") is not True:
                raise ValueError("confirmation missing")
            fields["confirm"] = "yes"
        request("/accounts", fields)
    else:
        raise ValueError("invalid action")
    return load()


if __name__ == "__main__":
    try:
        result = manage(json.load(sys.stdin))
    except (OSError, ValueError, TypeError, KeyError, http.client.HTTPException):
        result = {"error": "innk 서버 실행 상태와 관리 포트, DB 경로를 확인하세요. 댓글 관리를 지원하는 버전이 필요합니다."}
    print(json.dumps(result, ensure_ascii=False))