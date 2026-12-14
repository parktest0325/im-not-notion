"""B74. Synthetic data only. Exercise the same report that is sent to local and SSH Python."""
from contextlib import closing
import hashlib
import json
from pathlib import Path
import sqlite3
import subprocess
import sys
import tempfile
import time
import unittest

REPORT = Path(__file__).resolve().parents[1] / "src-tauri/src/services/visitor_report.py"
ENTRY = "9b596637-349e-4d35-8948-3c2c85bc2980"
OTHER = "23ce4561-33f7-45cb-b0d1-102a1cfb9bb8"
DATABASE = "data/방문 기록.sqlite3"


def sample(root, *, legacy=False, empty=False):
    db = root / DATABASE
    db.parent.mkdir(exist_ok=True, parents=True)
    with closing(sqlite3.connect(db)) as con:
        con.executescript("""
        CREATE TABLE region_views(country,city,views);
        CREATE TABLE post_views(post_id,views);
        CREATE TABLE messages(message);
        INSERT INTO messages VALUES ('not-in-report');
        """)
        if not empty:
            con.execute("INSERT INTO region_views VALUES ('South Korea','Seoul',123)")
            con.execute("INSERT INTO region_views VALUES ('United States','Boston',58)")
            con.execute("INSERT INTO post_views VALUES (?,71)", (ENTRY,))
            con.execute("INSERT INTO post_views VALUES (?,11)", (OTHER,))
        if not legacy:
            con.execute("""CREATE TABLE visit_log(id INTEGER PRIMARY KEY,visited_at,expires_at,ip,country,
                        country_code,region,city,latitude,longitude,path,post_id,title,kind)""")
            now = int(time.time())
            places = [
                ("192.0.2.1", "South Korea", "KR", "서울", "Seoul", 37.56, 126.98),
                ("2001:db8::5", "Japan", "JP", "Tokyo", "Tokyo", 35.68, 139.76),
                ("198.51.100.9", "United States", "US", "Massachusetts", "Boston", 42.36, -71.05),
                ("203.0.113.2", "Germany", "DE", "Berlin", "Berlin", 52.52, 13.40),
                ("127.0.0.1", "로컬", None, None, "내부 네트워크", None, None),
                ("192.0.2.20", "Brazil", "BR", "São Paulo", "São Paulo", -23.55, -46.64),
            ]
            if not empty:
                for i in range(36):
                    kind = ["post", "page", "locked", "unlock"][i % 4]
                    path, post_id, title = ("/blog/entry/", ENTRY, "Rust와 SQLite")
                    if kind == "page":
                        path, post_id, title = ("/blog/", None, "")
                    elif kind in ("locked", "unlock"):
                        path, post_id, title = ("/blog/notes/guide/", OTHER, "서버 관리 노트")
                    stamp = now - (i * 600 if i < 30 else 8 * 86400 + i)
                    con.execute("INSERT INTO visit_log VALUES (NULL,?,?,?,?,?,?,?,?,?,?,?,?,?)",
                                (stamp, now + 86400, *places[i % 6], path, post_id, title, kind))
                con.execute("INSERT INTO visit_log VALUES (NULL,?,?,?,?,?,?,?,?,?,?,?,?,?)",
                            (now-9999, now-1, *places[0], "/expired/", ENTRY, "Expired", "post"))
        con.commit()
    return db


class VisitReports(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        (self.root / "content").mkdir()
        (self.root / "content/entry.md").write_text(
            f'---\nid: "{ENTRY}"\ntitle: "이동한 글"\n---\nprivate-body', encoding="utf8")

    def report(self, group="events", database=DATABASE, **filters):
        request = dict(root=str(self.root), content="content",
                       config=dict(database=database, enabled=True, days=30, geo=True),
                       query=dict({"group": group, "days": 0, "page": 0}, **filters))
        output = subprocess.run([sys.executable, "-I", "-X", "utf8", "-c", REPORT.read_text(encoding="utf8")],
                                input=json.dumps(request), capture_output=True, encoding="utf8",
                                timeout=10, check=True)
        for value in ("not-in-report", "private-body", "/expired/"):
            self.assertNotIn(value, output.stdout)
        return json.loads(output.stdout)

    def test_b74_range_ip_grouping_and_pages_are_read_only(self):
        path = sample(self.root)
        digest = hashlib.sha256(path.read_bytes()).digest()
        report = self.report()
        self.assertEqual([report[k] for k in ("visitors", "views", "reads", "events")], [6, 27, 18, 36])
        self.assertEqual(len(report["points"]), 5)
        self.assertEqual(len(report["rows"]), 25)
        self.assertEqual(len(self.report(page=1)["rows"]), 11)
        self.assertEqual(self.report(days=7)["events"], 30)
        self.assertEqual(self.report("addresses")["total"], 6)
        self.assertEqual(self.report("pages", ip="192.0.2.1")["total"], 2)
        self.assertEqual(self.report("locations", country="Japan")["rows"][0]["events"], 6)
        self.assertEqual(self.report(region="", city="내부 네트워크")["events"], 6)
        self.assertEqual(self.report(path="/blog/entry/")["reads"], 9)
        self.assertEqual(self.report(country="missing")["total"], 0)
        self.assertEqual(hashlib.sha256(path.read_bytes()).digest(), digest)

    def test_b74_legacy_statistics_and_missing_db(self):
        self.assertFalse(self.report()["available"])
        self.assertFalse((self.root / DATABASE).exists())
        sample(self.root, legacy=True)
        legacy = self.report("posts")
        self.assertEqual((legacy["all_views"], legacy["all_reads"]), (181, 82))
        self.assertFalse(legacy["has_history"])
        self.assertEqual(legacy["rows"][0]["title"], "이동한 글")
        self.assertEqual(legacy["rows"][1]["post_id"], OTHER)
        self.assertEqual(self.report("regions")["total"], 2)
        self.assertFalse(self.report()["points"])
        with self.assertRaises(subprocess.CalledProcessError):
            self.report(database="../other.sqlite3")


if __name__ == "__main__":
    unittest.main()
