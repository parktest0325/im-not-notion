"""B92, B93. Test the real desktop editor against a disposable local innk app."""
import json
import shutil
import socket
import sqlite3
import subprocess
import sys
import time
from pathlib import Path
from urllib.request import urlopen
from windows_editor import BINARY, editor, expect, seed, sync_playwright, test_workspace


def port():
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        return sock.getsockname()[1]


def check(innk, themes, binary=BINARY):
    with test_workspace() as folder, sync_playwright() as pw:
        seed(folder, binary=binary)
        root = folder / "innk"
        posts = root / "content"
        (posts / "project").mkdir()
        (posts / "project/dev.md").write_text("---\ntitle: dev\n---\nhello", encoding="utf8")
        (posts / "projects").mkdir()
        (posts / "projects/demo.md").write_text("---\ntitle: Demo\nvisibility: public\n---\nhello", encoding="utf8")
        shutil.copytree(themes / "default", root / "themes/default")
        web, admin = port(), port()
        assert web != admin
        (root / "config.toml").write_text(
            f'listen="127.0.0.1:{web}"\nmanagement_port={admin}\nsite_title="Test"\n'
            'theme="default"\ncontent_dir="content"\nbase_url="https://innk.example/"\n'
            'database="test.db"\n[features]\ncomments=true\nguestbook=true\n', encoding="utf8")
        proc = subprocess.Popen([innk, "serve"], cwd=root, creationflags=subprocess.CREATE_NO_WINDOW)
        try:
            for _ in range(80):
                assert proc.poll() is None, "innk exited"
                try:
                    with urlopen(f"http://127.0.0.1:{admin}/community.json", timeout=2) as response:
                        assert json.load(response)["messages"] == []
                        break
                except OSError:
                    time.sleep(0.1)
            db = sqlite3.connect(root / "test.db")
            db.execute("INSERT INTO messages(topic,name,message,provider,subject) VALUES('/guestbook/', 'TestUser','hello guest','github','123')")
            db.execute("INSERT INTO messages(topic,name,message) VALUES('locked:unknown','Private','must stay hidden')")
            db.commit()
            db.close()
            with editor(pw, folder) as ui:
                ui.connected("innk")
                p = ui.page
                expect(ui.item("project")).to_be_visible()
                expect(ui.item("projects")).to_have_count(0)
                ui.button("프로젝트").click()
                ui.item("projects/demo.md").click()
                expect(ui.selected).to_have_attribute("title", "/projects/demo.md")
                ui.button("블로그").click()
                ui.item("project").click()
                ui.item("project/dev.md").click()
                expect(ui.selected).to_have_attribute("title", "/project/dev.md")
                ui.button("댓글·방명록").click()
                panel = p.get_by_role("tabpanel", name="댓글·방명록")
                expect(panel).to_contain_text("보호되었거나", timeout=10000)
                expect(panel).not_to_contain_text("must stay hidden")
                panel.get_by_role("navigation").get_by_role("button", name="방명록").click()
                expect(panel).to_contain_text("hello guest")
                ui.button("#1 삭제").click()
                ui.button("취소").click()
                panel.get_by_role("navigation").get_by_role("button", name="계정").click()
                for label in ("차단", "차단 해제", "전체 삭제"):
                    panel.get_by_role("button", name=label, exact=True).click()
                    p.get_by_role("dialog").get_by_role("button", name=label, exact=True).click()
                    expect(p.get_by_role("dialog")).to_have_count(0)
                expect(panel).to_contain_text("관리할 로그인 계정이 없습니다")
                panel.get_by_role("navigation").get_by_role("button", name="댓글").click()
                ui.button("#2 삭제").click()
                p.get_by_role("dialog").get_by_role("button", name="삭제", exact=True).click()
                expect(panel).to_contain_text("아직 댓글이 없습니다")
                ui.choose("Hugo")
                ui.connected("Hugo")
                expect(ui.button("댓글·방명록")).to_have_count(0)
            with urlopen(f"http://127.0.0.1:{admin}/community.json") as response:
                assert json.load(response)["messages"] == []
        finally:
            proc.terminate()
            proc.wait(timeout=5)
    print("B92 B93 OK", binary)


if __name__ == "__main__":
    check(*(Path(arg).resolve() for arg in sys.argv[1:]))