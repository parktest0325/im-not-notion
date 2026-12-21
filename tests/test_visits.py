"""B74/B75. Synthetic data only. Exercise the same report that is sent to local and SSH Python."""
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
            con.execute("""CREATE TABLE visit_log(id INTEGER PRIMARY KEY,visited_at,ip,country,
                        country_code,region,city,latitude,longitude,path,post_id,title,kind)""")
            con.execute("CREATE TABLE visit_destination(id INTEGER PRIMARY KEY,latitude,longitude,city)")
            con.execute("INSERT INTO visit_destination VALUES (1,37.56,126.98,'Seoul')")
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
                    con.execute("INSERT INTO visit_log VALUES (NULL,?,?,?,?,?,?,?,?,?,?,?,?)",
                                (stamp, *places[i % 6], path, post_id, title, kind))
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

    def report(self, group="events", database=DATABASE, automatic=True, **filters):
        request = dict(root=str(self.root), content="content",
                       config=dict(database=database, enabled=True, details=True, map_auto=automatic, geo=True),
                       query=dict({"group": group, "days": 0, "page": 0}, **filters))
        output = subprocess.run([sys.executable, "-I", "-X", "utf8", "-c", REPORT.read_text(encoding="utf8")],
                                input=json.dumps(request), capture_output=True, encoding="utf8",
                                timeout=10, check=True)
        for value in ("not-in-report", "private-body"):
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

    def test_b74_old_expiration_is_ignored_and_days_are_only_a_filter(self):
        path = sample(self.root)
        with closing(sqlite3.connect(path)) as con:
            con.execute("ALTER TABLE visit_log ADD COLUMN expires_at INTEGER NOT NULL DEFAULT 0")
            con.execute("UPDATE visit_log SET visited_at=1 WHERE id>30")
            con.commit()
        self.assertEqual(self.report(days=7)["events"], 30)
        self.assertEqual(self.report(days=30)["events"], 30)
        self.assertEqual(self.report(days=0)["events"], 36)
        with closing(sqlite3.connect(path)) as con:
            self.assertEqual(con.execute("SELECT count(*) FROM visit_log WHERE expires_at=0").fetchone(), (36,))

    def test_b146_rolling_day_and_country_detail(self):
        path = sample(self.root)
        with closing(sqlite3.connect(path)) as con:
            con.execute("UPDATE visit_log SET visited_at=? WHERE id IN (2,5)", (int(time.time())-86410,))
            con.execute("UPDATE visit_log SET country='South Korea',country_code='KR',region='Seoul',"
                        " city='Downtown',latitude=37.58,longitude=127.01 WHERE id=4")
            con.execute("UPDATE visit_log SET region=NULL,latitude=NULL,longitude=NULL WHERE id=1")
            con.commit()
        self.assertEqual(self.report(days=1)["events"], 28)
        self.assertEqual(self.report(days=7)["events"], 30)
        self.assertEqual(self.report(days=1)["places"], [])
        kr = self.report(days=1, country="South Korea")
        self.assertEqual(sum(r["views"] for r in kr["places"]), 6)
        self.assertEqual(sum(r["views"] for r in kr["points"]), 5)
        self.assertEqual(len(kr["places"]), 3)
        self.assertEqual(self.report(days=1, country="South Korea", region="Seoul", city="Downtown")["events"], 1)

    def test_b146_world_one_route_per_country_before_limit(self):
        path = sample(self.root)
        with closing(sqlite3.connect(path)) as con:
            records = [(int(time.time()), "192.0.2.99", "South Korea", "KR", "테스트", "City" + str(i),
                        35 + i / 1000, 127.3, "/", None, "", "page") for i in range(650)]
            con.executemany("INSERT INTO visit_log VALUES (NULL,?,?,?,?,?,?,?,?,?,?,?,?)", records)
            con.commit()
        day = self.report(days=1)
        self.assertEqual(len(day["points"]), 5)
        self.assertFalse(day["truncated_map"])
        self.assertEqual(len({p["country"] for p in day["points"]}), 5)
        korea = next(p for p in day["points"] if p["country"] == "South Korea")
        self.assertEqual((korea["views"], korea["city"]), (655, "Seoul"))
        selected = self.report(days=1, country="South Korea")
        self.assertTrue(selected["truncated_map"])
        self.assertEqual(len(selected["points"]), 600)
        self.assertEqual(selected["events"], 655)
        self.assertEqual(self.report("locations", country="South Korea")["total"], 651)

    def test_b147_referrer_summary_filters_and_older_servers(self):
        path = sample(self.root)
        self.assertEqual(self.report("referrers")["rows"][0]["referrer"], "legacy")
        self.assertEqual(self.report(referrer="legacy")["total"], 36)
        self.assertEqual(self.report(referrer="direct")["total"], 0)
        with closing(sqlite3.connect(path)) as con:
            con.execute("ALTER TABLE visit_log ADD COLUMN referrer TEXT")
            con.execute("UPDATE visit_log SET referrer='https://search.example' WHERE id<=6")
            con.execute("UPDATE visit_log SET referrer='internal' WHERE id BETWEEN 7 AND 14")
            con.execute("UPDATE visit_log SET referrer='direct' WHERE id BETWEEN 15 AND 20")
            con.commit()
        digest = hashlib.sha256(path.read_bytes()).digest()
        sources = self.report("referrers", days=1)
        self.assertEqual({r["referrer"]: r["events"] for r in sources["rows"]},
                         {"legacy": 10, "https://search.example": 6, "internal": 8, "direct": 6})
        by_site = self.report(referrer="https://search.example")
        self.assertEqual(by_site["visitors"], 6)
        self.assertTrue(all(r["referrer"] == "https://search.example" for r in by_site["rows"]))
        self.assertEqual(self.report("pages", referrer="internal")["events"], 8)
        self.assertEqual(self.report(referrer="direct", country="Japan")["events"], 1)
        self.assertEqual(self.report(referrer="x' OR 1=1 --")["total"], 0)
        self.assertEqual(hashlib.sha256(path.read_bytes()).digest(), digest)

    def test_b75_destination_is_independent_of_filters_and_points(self):
        path = sample(self.root)
        target = dict(latitude=37.56, longitude=126.98, city="Seoul")
        local = self.report(ip="127.0.0.1")
        self.assertEqual(local["points"], [])
        self.assertEqual(local["destination"], target)
        self.assertEqual(self.report(country="Japan")["destination"], target)
        self.assertIsNone(self.report("regions")["destination"])
        self.assertIsNone(self.report(automatic=False)["destination"])
        with closing(sqlite3.connect(path)) as con:
            con.execute("UPDATE visit_destination SET longitude=181")
            con.commit()
        self.assertIsNone(self.report()["destination"])
        with closing(sqlite3.connect(path)) as con:
            con.execute("DROP TABLE visit_destination")
            con.commit()
        self.assertIsNone(self.report()["destination"])
        self.assertEqual(self.report()["events"], 36)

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
