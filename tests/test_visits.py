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

    def report(self, group="events", database=DATABASE, automatic=True, roots=(), map_country=None, routes=None, **filters):
        request = dict(root=str(self.root), content="content", roots=roots, routes=routes,
                       map_country=map_country,
                       config=dict(database=database, enabled=True, details=True, map_auto=automatic, geo=True),
                       query=dict({"group": group, "days": 0, "page": 0}, **filters))
        return self.request(request)

    def request(self, request):
        output = subprocess.run([sys.executable, "-I", "-X", "utf8", "-c", REPORT.read_text(encoding="utf8")],
                                input=json.dumps(request), capture_output=True, encoding="utf8",
                                timeout=10, check=True)
        for value in ("not-in-report", "private-body"):
            self.assertNotIn(value, output.stdout)
        return json.loads(output.stdout)

    def test_b169_map_zoom_only_fetches_points_and_localities(self):
        sample(self.root)
        detail = self.report(map_country="South Korea")
        expected = self.report(country="South Korea")
        for field in ["points", "places", "truncated_map"]:
            self.assertEqual(detail[field], expected[field])
        self.assertEqual(detail["rows"], [])
        self.assertEqual(detail["countries"], [])
        self.assertIsNone(detail["destination"])
        self.assertEqual(detail["all_views"], 0)
        self.assertFalse(self.report(map_country="South Korea",
                                     exclude=[dict(field="ip", value="192.0.2.1")])["points"])
        self.assertEqual(self.report()["visitors"], 6)
        for group in ("events", "pages", "addresses"):
            data = self.report(group)
            for row in data["rows"]:
                if row["kind"] == "page":
                    self.assertIsNone(row["post_id"])
                else:
                    self.assertEqual(row["post_id"], ENTRY if row["path"] == "/blog/entry/" else OTHER)

    def test_b169_resolve_article_by_url_then_identity_only_when_requested(self):
        content = self.root / "content"
        def find(tag, name="entry"):
            return self.request(dict(root=str(self.root), content="content", resolve_post={
                "paths": [name + ".md", name + "/index.md"], "id": tag
            }))
        self.assertEqual(find(ENTRY), "entry.md")
        self.assertEqual(find(None), "entry.md")
        self.assertIsNone(find(OTHER))
        self.assertIsNone(find(None, "../outside"))
        moved = content / "projects/한 글/index.md"
        moved.parent.mkdir(parents=True)
        (content / "entry.md").rename(moved)
        (content / "entry.md").write_text(f"---\nid: {OTHER}\n---\nnew", encoding="utf8")
        self.assertEqual(find(ENTRY), "projects/한 글/index.md")
        self.assertEqual(find(ENTRY, "projects/한 글"), "projects/한 글/index.md")
        self.assertEqual(find(OTHER), "entry.md")
        self.assertIsNone(find(None, "old-name"))
        header = moved.read_bytes()
        moved.unlink()
        for bad in [".hidden/a.md", "one.assets/memo.md", "notes/_index.md", "_archive/a.md"]:
            target = content / bad
            target.parent.mkdir(exist_ok=True)
            target.write_bytes(header)
        self.assertIsNone(find(ENTRY))
        (content / "bad.md").write_text(f"---\ntitle: ignored\n---\nid: {ENTRY}", encoding="utf8")
        self.assertIsNone(find(ENTRY))
        (content / "long.md").write_text("\ufeff---\ndescription: " + "x" * 20000 +
                                         f"\nid: '{ENTRY}' # UUID\n---\nprivate-body", encoding="utf8")
        self.assertEqual(find(ENTRY), "long.md")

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

    def test_b159_referrer_address_is_not_a_group_or_filter(self):
        path = sample(self.root)
        # B159. The same host can be represented by a pre-migration origin and
        # new visits on different schemes, ports, paths and query strings.
        with closing(sqlite3.connect(path)) as con:
            con.executescript("""
                ALTER TABLE visit_log ADD COLUMN referrer TEXT;
                ALTER TABLE visit_log ADD COLUMN source_kind TEXT;
                UPDATE visit_log SET referrer='https://example.org' WHERE id<=2;
                UPDATE visit_log SET referrer='http://example.org:8080' WHERE id=3;
            """)
        self.assertEqual(self.report(referrer="http://example.org")["events"], 3)
        self.assertIsNone(self.report(referrer="https://example.org")["rows"][0]["referrer_url"])
        with closing(sqlite3.connect(path)) as con:
            con.executescript("""
                ALTER TABLE visit_log ADD COLUMN referrer_url TEXT;
                UPDATE visit_log SET source_kind='external' WHERE id IN (2,3);
                UPDATE visit_log SET referrer_url='https://example.org/a?id=11' WHERE id=2;
                UPDATE visit_log SET referrer_url='http://example.org:8080/b?id=12' WHERE id=3;
                UPDATE visit_log SET referrer='https://news.example.org' WHERE id=4;
                UPDATE visit_log SET referrer='https://example.org.test' WHERE id=5;
                UPDATE visit_log SET referrer='http://[2001:db8::1]:8000' WHERE id=6;
                UPDATE visit_log SET referrer='https://[2001:db8::1]' WHERE id=7;
                UPDATE visit_log SET referrer='internal' WHERE id=8;
                UPDATE visit_log SET referrer='https://internal' WHERE id=9;
                UPDATE visit_log SET referrer='https://example.org',referrer_url='https://example.org/later-page' WHERE id=35;
            """)
        by_site = self.report("referrers", days=1, referrer="https://example.org")
        self.assertEqual((by_site["total"], by_site["events"], by_site["visitors"]), (1, 3, 3))
        self.assertEqual(by_site["rows"][0]["referrer_url"], "http://example.org:8080/b?id=12")
        self.assertEqual(self.report("referrers", days=1, source="external")["total"], 5)
        for key in ("http://example.org:8080", "https://EXAMPLE.ORG", "https://example.org"):
            visits = self.report(referrer=key, days=1)
            self.assertEqual([r["referrer_url"] for r in visits["rows"]],
                             [None, "https://example.org/a?id=11", "http://example.org:8080/b?id=12"])
            self.assertEqual(sum(p["views"] for p in visits["points"]), 3)
            self.assertEqual(sum(c["views"] for c in visits["countries"]), 3)
            self.assertNotIn("later-page", json.dumps(visits))
        for key, expected in (("https://[2001:db8::1]", 2), ("https://internal", 1), ("internal", 1),
                              ("https://news.example.org", 1), ("https://example.org.test", 1),
                              ("https://example.org", 4), ("https://example.orgx", 0)):
            self.assertEqual(self.report(referrer=key)["events"], expected)
        for group in ("addresses", "pages", "locations", "regions", "posts"):
            report = json.dumps(self.report(group))
            self.assertNotIn("referrer_url", report)
            self.assertNotIn("id=11", report)
        self.assertNotIn("later-page", json.dumps(self.report()))
        self.assertIn("later-page", json.dumps(self.report(page=1)))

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

    def test_b154_actions_filters_aggregation_and_legacy_gaps(self):
        path = sample(self.root, empty=True)
        with closing(sqlite3.connect(path)) as con:
            for column in ["referrer TEXT", "activity TEXT", "is_private INTEGER",
                           "source_kind TEXT", "client TEXT"]:
                con.execute("ALTER TABLE visit_log ADD COLUMN " + column)
            cases = [
                ("post", "private_read", 1, "inn", "browser", "inn"),
                ("post", "private_read", 1, "withheld", "browser", "direct"),
                ("post", "private_read", 1, "external", "bot", "https://search.example"),
                ("post", "public_read", 0, "direct", "browser", "direct"),
                ("locked", "protected_view", 1, "internal", "browser", "internal"),
                ("locked", "password_failed", 1, "missing", "unknown", "direct"),
                ("unlock", "password_read", 1, "internal", "browser", "internal"),
                ("unlock", "shared_read", 0, "external", "browser", "https://search.example"),
                ("page", "page_view", None, "invalid", "other", "direct"),
                ("post", None, None, None, None, "direct"),
                ("unlock", None, None, None, None, None),
            ]
            for i, (kind, activity, private, source, client, referrer) in enumerate(cases):
                url = "/blog/%ED%95%9C%EA%B8%80/a_b%7E/" if i < 3 else "/blog/notes/"
                con.execute("""INSERT INTO visit_log VALUES (NULL,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)""",
                            (int(time.time()), "192.0.2." + str(i+1), "South Korea", "KR", "서울", "Seoul",
                             37.56, 126.98, url, ENTRY, "한글 Rust" if i < 3 else "Title", kind,
                             referrer, activity, private, source, client))
            con.commit()
        digest = hashlib.sha256(path.read_bytes()).digest()
        view = self.report(days=1)
        self.assertEqual((view["events"], view["views"], view["reads"], view["failures"]), (11, 7, 8, 1))
        self.assertEqual([r["activity"] for r in view["rows"][:2]], ["protected_read", "read"])
        self.assertIsNone(view["rows"][1]["is_private"])
        self.assertEqual(self.report(activity="read")["events"], 8)
        self.assertEqual(self.report(activity="protected_read")["events"], 3)
        self.assertEqual(self.report(activity="protected_view")["events"], 1)
        self.assertEqual(self.report(activity="article")["events"], 10)
        self.assertEqual(self.report(scope="protected")["events"], 5)
        self.assertEqual(self.report(scope="unprotected")["events"], 5)
        self.assertEqual(self.report(scope="public")["events"], 2)
        self.assertEqual(self.report(scope="private")["events"], 6)
        self.assertEqual(self.report(client="no_bots")["events"], 10)
        self.assertEqual(self.report(source="not_inn")["events"], 10)
        self.assertEqual(self.report(client="bot")["events"], 1)
        self.assertEqual(self.report(source="inn")["events"], 1)
        self.assertEqual(self.report(search="rust")["events"], 3)
        self.assertEqual(self.report(search="한글/a_b~")["events"], 3)
        self.assertEqual(self.report(search="한글/a%b")["events"], 0)
        self.assertEqual(self.report(search=ENTRY[3:15])["events"], 11)
        self.assertEqual(self.report(search="' OR 1=1 --")["events"], 0)
        self.assertEqual(self.report(prefix="/blog/_")["events"], 0)
        self.assertEqual(self.report(prefix="/blog/%ED%95%9C")["events"], 3)
        combined = dict(activity="private_read", source="not_inn", client="no_bots", scope="private",
                        search="한글", prefix="/blog/한글/a_b~", country="South Korea")
        self.assertEqual(self.report(**combined)["rows"][0]["ip"], "192.0.2.2")
        for group in ["events", "pages", "addresses", "locations", "referrers"]:
            data = self.report(group, **combined)
            self.assertEqual((data["events"], data["total"], data["points"][0]["views"],
                              data["places"][0]["views"], data["countries"][0]["views"]), (1, 1, 1, 1, 1))
            failed = self.report(group, activity="password_failed")
            self.assertEqual((failed["events"], failed["views"], failed["reads"], failed["failures"]), (1, 0, 0, 1))
            if group != "events":
                self.assertEqual(failed["rows"][0]["failures"], 1)
        origins = self.report("referrers")
        self.assertEqual({r["source_kind"] for r in origins["rows"]}, {
            "legacy", "inn", "direct", "invalid", "internal", "external", "withheld", "missing", "unattributed"})
        for row in origins["rows"]:
            src = row["source_kind"]
            match = (dict(referrer=row["referrer"]) if src in ("legacy", "external", "internal", "unattributed")
                     else dict(source=src))
            self.assertEqual(self.report(**match)["events"], row["events"])
        self.assertEqual(hashlib.sha256(path.read_bytes()).digest(), digest)

    def test_b154_old_records_do_not_assume_visibility_or_source(self):
        sample(self.root)
        self.assertEqual(self.report(activity="public_read")["events"], 0)
        self.assertEqual(self.report(scope="private")["events"], 0)
        self.assertEqual(self.report(source="inn")["events"], 0)
        self.assertEqual(self.report(activity="password_failed")["events"], 0)
        self.assertEqual(self.report(activity="protected_read")["events"], 9)
        old = self.report()["rows"][0]
        self.assertEqual((old["source_kind"], old["client"], old["is_private"]), ("legacy", "legacy", None))

    def test_b157_program_names_legacy_columns_and_filtered_totals(self):
        path = sample(self.root)
        with closing(sqlite3.connect(path)) as con:
            con.executescript("""
                ALTER TABLE visit_log ADD COLUMN client TEXT;
                UPDATE visit_log SET client='bot' WHERE id IN (1,2,3,4,7,31);
            """)
        older = self.report(client="bot")
        self.assertEqual(older["events"], 6)
        self.assertTrue(all(r["client_name"] is None and "client_match" not in r for r in older["rows"]))
        self.assertEqual(self.report(client_name="Googlebot")["events"], 0)
        with closing(sqlite3.connect(path)) as con:
            con.executescript("""
                ALTER TABLE visit_log ADD COLUMN client_name TEXT;
                ALTER TABLE visit_log ADD COLUMN client_match TEXT;
                UPDATE visit_log SET client_match='Googlebot',client_name='Googlebot' WHERE id IN (1,7,31);
                UPDATE visit_log SET client_match='kakaotalk-scrap',client_name='카카오톡 미리보기' WHERE id=2;
                UPDATE visit_log SET client_match='bot/' WHERE id=3;
            """)
        digest = hashlib.sha256(path.read_bytes()).digest()
        bots = self.report(client="bot")
        self.assertEqual(bots["events"], 6)
        names = {r["id"]: r["client_name"] for r in bots["rows"]}
        self.assertEqual(names[1], "Googlebot")
        self.assertEqual(names[2], "카카오톡 미리보기")
        self.assertIsNone(names[3])
        self.assertIsNone(names[4])
        # An upgraded DB may have an unused column. The report omits it entirely.
        self.assertTrue(all("client_match" not in row for row in bots["rows"]))
        self.assertNotIn("kakaotalk-scrap", json.dumps(bots))
        for group in ("events", "pages", "addresses", "locations", "referrers"):
            result = self.report(group, days=1, client_name="Googlebot", country="South Korea")
            self.assertEqual((result["events"], result["visitors"], result["views"], result["reads"]),
                             (2, 1, 2, 1))
            for field in ("points", "places", "countries"):
                self.assertEqual([point["views"] for point in result[field]], [2])
        self.assertEqual(self.report(client_name="Googlebot")["events"], 3)
        self.assertEqual(self.report(client_name="카카오톡 미리보기")["events"], 1)
        self.assertEqual(self.report(client_name="Googlebot", client="no_bots")["events"], 0)
        self.assertEqual(self.report(client_name="Googlebot%")["events"], 0)
        self.assertEqual(self.report(client_name="' OR 1=1 --")["events"], 0)
        self.assertEqual(hashlib.sha256(path.read_bytes()).digest(), digest)

    def test_b160_exclusions_precede_paging_totals_and_maps(self):
        path = sample(self.root)
        facebook = dict(field="client_name", value="Facebook 미리보기")
        site = dict(field="referrer", value="https://links.example")
        ip = dict(field="ip", value="192.0.2.1")
        # No client_name or referrer columns yet. NULL must not exclude a visitor.
        self.assertEqual(self.report(exclude=[facebook, site])["events"], 36)
        with closing(sqlite3.connect(path)) as con:
            con.executescript("""
                ALTER TABLE visit_log ADD COLUMN client TEXT;
                ALTER TABLE visit_log ADD COLUMN client_name TEXT;
                ALTER TABLE visit_log ADD COLUMN referrer TEXT;
                ALTER TABLE visit_log ADD COLUMN source_kind TEXT;
                UPDATE visit_log SET client='bot' WHERE id IN (1,2,3,4,5,32);
                UPDATE visit_log SET client_name='Facebook 미리보기' WHERE id IN (1,2,32);
                UPDATE visit_log SET client_name='Googlebot' WHERE id IN (3,4);
                UPDATE visit_log SET referrer='https://links.example' WHERE id IN (3,25);
                UPDATE visit_log SET referrer='http://links.example:8080' WHERE id IN (4,5);
                UPDATE visit_log SET referrer='https://news.links.example' WHERE id=6;
                UPDATE visit_log SET referrer='direct', source_kind='missing' WHERE id=8;
                UPDATE visit_log SET referrer='direct', source_kind='direct' WHERE id=9;
            """)
        before = hashlib.sha256(path.read_bytes()).digest()
        result = self.report(client="bot", exclude=[facebook])
        self.assertEqual([r["id"] for r in result["rows"]], [3, 4, 5])
        self.assertEqual(self.report(exclude=[facebook, dict(field="client_name", value="Googlebot")])["events"], 31)
        self.assertEqual(self.report(exclude=[dict(field="client", value="bot")])["events"], 30)
        self.assertEqual(self.report(exclude=[dict(field="source", value="missing")])["events"], 35)
        self.assertEqual(self.report(exclude=[dict(field="referrer", value="x' OR 1=1 --")])["events"], 36)
        self.assertEqual(self.report(referrer=site["value"], exclude=[ip])["events"], 3)
        self.assertEqual(self.report(days=1, exclude=[facebook])["total"], 28)
        all_rows = self.report()["rows"] + self.report(page=1)["rows"]
        expected = [r for r in all_rows if r["id"] not in {1,2,3,4,5,25,32} and r["ip"] != ip["value"]]
        first = self.report(exclude=[facebook, site])
        last = self.report(exclude=[facebook, site], page=1)
        self.assertEqual(len(first["rows"]), 25)
        self.assertEqual(len(last["rows"]), 4)
        self.assertEqual({r["id"] for r in first["rows"]+last["rows"]},
                         set(range(1,37)) - {1,2,3,4,5,25,32})
        for group in ("events", "pages", "locations", "addresses", "referrers"):
            report = self.report(group, exclude=[facebook, site, ip])
            self.assertEqual(report["events"], len(expected))
            self.assertEqual(report["visitors"], len({r["ip"] for r in expected}))
            self.assertEqual(report["views"], sum(r["kind"] != "unlock" for r in expected))
            self.assertEqual(report["reads"], sum(r["kind"] in ("post","unlock") for r in expected))
            self.assertEqual(sum(x["views"] for x in report["countries"]), len(expected))
            self.assertEqual(sum(x["views"] for x in report["points"]),
                             sum(r["ip"] != "127.0.0.1" for r in expected))
            if group == "referrers":
                self.assertIn("https://news.links.example", [r["referrer"] for r in report["rows"]])
        self.assertEqual(self.report(exclude=[facebook, site, ip], page=3)["page"], 0)
        self.assertEqual(hashlib.sha256(path.read_bytes()).digest(), before)

    def test_b160_exclude_location_activity_path_and_private_state(self):
        path = sample(self.root)
        with closing(sqlite3.connect(path)) as con:
            con.executescript("""
                ALTER TABLE visit_log ADD COLUMN is_private INTEGER;
                ALTER TABLE visit_log ADD COLUMN activity TEXT;
                UPDATE visit_log SET is_private=1 WHERE id=1;
                UPDATE visit_log SET activity='password_failed' WHERE id=3;
                UPDATE visit_log SET region='Other' WHERE id=7;
            """)
        def omit(field, value, **kw):
            return self.report(exclude=[dict(field=field, value=value, **kw)])
        self.assertEqual(omit("scope", "private")["events"], 35)
        self.assertEqual(omit("country", "South Korea", region="서울", city="Seoul")["events"], 31)
        self.assertEqual(omit("country", "Japan", region="Tokyo", city="Tokyo")["events"], 30)
        self.assertEqual(omit("country", "로컬", region="", city="내부 네트워크")["events"], 30)
        self.assertEqual(omit("path", "/blog/entry/")["events"], 27)
        self.assertEqual(omit("activity", "read")["events"], 18)
        self.assertEqual(omit("activity", "protected_view")["failures"], 1)
        self.assertEqual(omit("activity", "protected_view")["events"], 28)
        self.assertEqual(omit("activity", "password_failed")["failures"], 0)
        self.assertEqual(omit("activity", "password_failed")["events"], 35)

    def test_b158_user_agent_is_limited_to_one_activity_page(self):
        path = sample(self.root)
        self.assertTrue(all(row["user_agent"] is None for row in self.report()["rows"]))
        agent = "Mozilla/5.0 (compatible; Googlebot/2.1; +https://example.test/ua-test)"
        with closing(sqlite3.connect(path)) as con:
            con.executescript("""
                ALTER TABLE visit_log ADD COLUMN client TEXT;
                ALTER TABLE visit_log ADD COLUMN user_agent TEXT;
            """)
            con.execute("UPDATE visit_log SET client='bot',user_agent=? WHERE id=1", (agent,))
            con.execute("UPDATE visit_log SET client='browser',user_agent='other-page-only' WHERE id=32")
            con.commit()
        digest = hashlib.sha256(path.read_bytes()).digest()
        first = self.report()
        self.assertEqual(first["rows"][0]["user_agent"], agent)
        self.assertNotIn("other-page-only", json.dumps(first))
        self.assertIn("other-page-only", json.dumps(self.report(page=1)))
        self.assertEqual(self.report(client="bot")["rows"][0]["user_agent"], agent)
        for group in ("addresses", "pages", "locations", "referrers", "regions", "posts"):
            report = self.report(group)
            self.assertNotIn("user_agent", json.dumps(report))
            self.assertNotIn("ua-test", json.dumps(report))
        self.assertEqual(hashlib.sha256(path.read_bytes()).digest(), digest)

    def test_b156_legacy_path_uses_declared_roots(self):
        sample(self.root, legacy=True)
        root = self.root / "content"
        (root / "research/first").mkdir(parents=True)
        (root / "entry.md").rename(root / "research/first/index.md")
        self.assertEqual(self.report("posts", roots=["research"])["rows"][0]["path"], "/research/first/")
        self.assertEqual(self.report("posts", roots=["res"])["rows"][0]["path"], "/blog/research/first/")

    def test_b187_stored_id_uses_the_root_before_index_and_alias_resolution(self):
        sample(self.root, legacy=True)
        root = self.root / "content"
        (root / "blog/archive/log/item").mkdir(parents=True)
        routes = [["blog", "/blog/", [["archive/log", "/blog/log/"]]],
                  ["archive", "/blog/archive/", []]]
        source = root / "entry.md"
        for name, url in [("blog/index.md", "/blog/index/"),
                          ("blog/archive/log/item/index.md", "/blog/log/item/"),
                          ("blog/archive/log/index.md", "/blog/log/"),
                          ("blog/archive/log.md", "/blog/log/")]:
            source = source.rename(root / name)
            self.assertEqual(self.report("posts", routes=routes)["rows"][0]["path"], url)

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
