"""B170. Keep filters in the INN client only, across fresh WebViews and site switches."""
from contextlib import closing
from hashlib import sha256
import json
from pathlib import Path
import sqlite3
import sys

from playwright.sync_api import expect, sync_playwright
from windows_editor import BINARY, editor, test_workspace
from windows_visits import include, prepare


def check(binary=BINARY, output=None):
    with test_workspace() as folder, sync_playwright() as pw:
        db = prepare(folder, binary)
        client = folder / "INN.local.client.json"
        config = folder / "innk/config.toml"
        with closing(sqlite3.connect(db)) as con:
            con.executescript("""
                ALTER TABLE visit_log ADD COLUMN client TEXT;
                ALTER TABLE visit_log ADD COLUMN client_name TEXT;
                ALTER TABLE visit_log ADD COLUMN user_agent TEXT;
                ALTER TABLE visit_log ADD COLUMN referrer TEXT;
                ALTER TABLE visit_log ADD COLUMN referrer_url TEXT;
                UPDATE visit_log SET client='browser', user_agent='Never persist this header';
                UPDATE visit_log SET client='bot',client_name='Googlebot' WHERE id IN (1,3);
                UPDATE visit_log SET referrer='https://search.example:8080',
                    referrer_url='https://search.example:8080/a?key=private' WHERE id=5;
            """)
        original = [sha256(p.read_bytes()).digest() for p in (db, config)]

        def settings():
            return json.loads(client.read_text(encoding="utf8"))

        def saved():
            return settings().get("visit_filters", {}).get("innk", {}).get("filters", {})

        def visits(ui, name="innk"):
            ui.connected(name)
            ui.button("방문 통계").click()
            view = ui.page.get_by_role("region", name="방문 분석")
            expect(view.locator("tbody")).to_be_visible()
            expect(view).to_have_attribute("aria-busy", "false")
            expect(view.get_by_label("통계 기간")).to_have_value("1")
            view.get_by_role("button", name="지도 접기").click()
            return view

        def check_restored(ui):
            view = visits(ui)
            expect(view.locator(".excluded")).to_have_count(2)
            expect(view.get_by_label("기록 활동")).to_have_value("read")
            expect(view.get_by_label("기록 경로 시작")).to_have_value("/blog/")
            expect(view.get_by_label("글 제목 또는 경로 검색")).to_have_value("Rust")
            expect(view.get_by_label("IP 주소 검색")).to_have_value("127.0.0.1")
            expect(view.locator("tbody")).to_contain_text("Rust와 SQLite")
            expect(view.get_by_test_id("unique-visitors")).to_have_text("1")
            return view

        with editor(pw, folder) as ui:
            view = visits(ui)
            expect(view.locator(".excluded")).to_have_count(0)
            first = settings()
            for text in ["프로그램 필터 · Googlebot", "2001:db8::5"]:
                view.get_by_role("button", name=text, exact=True).first.click(button="right")
                ui.page.get_by_role("menuitem", name="필터 제외").click()
                expect(view).to_have_attribute("aria-busy", "false")
            include(ui.page, view.get_by_role("button", name="127.0.0.1", exact=True).first)
            expect(view.get_by_test_id("unique-visitors")).to_have_text("1")
            view.get_by_label("기록 활동").select_option("read")
            expect(view).to_have_attribute("aria-busy", "false")
            view.get_by_label("기록 경로 시작").fill("/blog/")
            view.get_by_label("기록 경로 시작").press("Enter")
            expect(view).to_have_attribute("aria-busy", "false")
            view.get_by_label("글 제목 또는 경로 검색").fill("Rust")
            view.get_by_label("글 제목 또는 경로 검색").press("Enter")
            expect(view).to_have_attribute("aria-busy", "false")
            assert saved()["activity"] == "read" and saved()["ip"] == "127.0.0.1", saved()
            assert saved()["prefix"] == "/blog/" and saved()["search"] == "Rust"
            assert [x["value"] for x in saved()["exclude"]] == ["Googlebot", "2001:db8::5"]
            assert {key: val for key, val in settings().items() if key != "visit_filters"} == first
            assert not {"group", "page", "days", "referrer_url", "user_agent", "rows"}.intersection(saved())
            assert "private" not in client.read_text(encoding="utf8")
            assert "Never persist this header" not in client.read_text(encoding="utf8")
            previous = client.stat().st_mtime_ns
            # Failed manual input, grouping and lifetime must leave saved preferences alone.
            view.get_by_label("IP 주소 검색").fill("incorrect")
            view.get_by_label("IP 주소 검색").press("Enter")
            expect(view.get_by_role("alert")).to_contain_text("IP 주소")
            ui.button("페이지별").click()
            expect(view).to_have_attribute("aria-busy", "false")
            period = view.get_by_label("통계 기간")
            period.select_option("lifetime")
            expect(view.get_by_test_id("page-views")).to_have_text("181")
            period.select_option("7")
            expect(view.locator(".excluded")).to_have_count(2)
            expect(view.get_by_test_id("unique-visitors")).to_have_text("1")
            assert previous == client.stat().st_mtime_ns
            ui.button("방문 통계 탭 닫기").click()
            check_restored(ui)
            ui.choose("이전 서버")
            other = visits(ui, "이전 서버")
            expect(other.locator(".excluded")).to_have_count(0)
            expect(other.get_by_label("IP 주소 검색")).to_have_value("")
            other.get_by_label("기록 접속 유형").select_option("no_bots")
            expect(other).to_have_attribute("aria-busy", "false")
            assert settings()["visit_filters"]["older"]["filters"] == {"client":"no_bots"}
            ui.choose("innk")
            ui.connected("innk")

        # A completely fresh browser profile must restore from the client JSON file.
        with editor(pw, folder, profile=folder / "new-profile") as ui:
            ui.page.set_viewport_size(dict(width=1440, height=900))
            view = check_restored(ui)
            if output:
                output.mkdir(parents=True, exist_ok=True)
                ui.page.mouse.move(0, 0)
                view.screenshot(path=str(output / "b170-restored.png"), animations="disabled")
            ui.button("제외 필터 해제 · 프로그램 · Googlebot").click()
            expect(view.locator(".excluded")).to_have_count(1)
            assert [x["value"] for x in saved()["exclude"]] == ["2001:db8::5"]
            ui.button("필터 초기화").click()
            expect(view.get_by_test_id("page-views")).to_have_text("23")
            assert list(settings()["visit_filters"]) == ["older"]
            ui.button("방문 통계 탭 닫기").click()
            view = visits(ui)
            expect(view.locator(".excluded")).to_have_count(0)
            expect(view.get_by_label("IP 주소 검색")).to_have_value("")
            include(ui.page, ui.button("Google 검색 · search.example"))
            expect(view.locator(".filters")).to_contain_text("search.example")
            assert saved()["referrer"] == "https://search.example:8080"
            assert "key=private" not in client.read_text(encoding="utf8")
            ui.button("방문 통계 탭 닫기").click()
            # A failed initial report must retry the saved conditions, never clear them.
            data = db.read_bytes()
            try:
                db.write_bytes(b"not sqlite" * 128)
                ui.button("방문 통계").click()
                expect(view.get_by_role("alert")).to_be_visible()
                expect(ui.button("저장한 필터 초기화")).to_be_visible()
            finally:
                db.write_bytes(data)
            ui.button("통계 새로고침").click()
            expect(view.locator(".filters")).to_contain_text("search.example")
            # Simulate an unreadable settings file while applying a reset. INN
            # must keep the report usable, warn and retry when storage recovers.
            snapshot = client.read_bytes()
            try:
                client.write_bytes(b"{")
                ui.button("유입 · search.example").click()
                expect(view.get_by_test_id("page-views")).to_have_text("23")
                expect(view.get_by_text("현재 필터를 이 기기에 저장하지 못했습니다.", exact=False)).to_be_visible()
                assert client.read_bytes() == b"{"
            finally:
                client.write_bytes(snapshot)
            ui.button("통계 새로고침").click()
            expect(view.get_by_text("현재 필터를 이 기기에 저장하지 못했습니다.", exact=False)).to_have_count(0)
            assert not saved()
            # A recycled ID pointing at a different site and invalid input in
            # the local file must never inject stale conditions into a report.
            ui.button("방문 통계 탭 닫기").click()
            original_settings = settings()
            for override in [{"site":"unrelated"}, {"filters":{"ip":"not an IP"}}]:
                entry = json.loads(snapshot)
                entry["visit_filters"]["innk"].update(override)
                client.write_text(json.dumps(entry), encoding="utf8")
                view = visits(ui)
                expect(view.get_by_test_id("page-views")).to_have_text("23")
                expect(view.locator(".filters")).to_have_count(0)
                ui.button("방문 통계 탭 닫기").click()
            client.write_text(json.dumps(original_settings), encoding="utf8")
        assert original == [sha256(p.read_bytes()).digest() for p in (db, config)]
    print("B170 OK - client preferences, scopes, fresh profile, lifetime, failed input and clear")


if __name__ == "__main__":
    check(*(Path(arg).resolve() for arg in sys.argv[1:]))
