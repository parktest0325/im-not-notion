"""B160. Exercise context filters in a real isolated INN WebView, with only synthetic visits."""
from contextlib import closing
import hashlib
from pathlib import Path
import sqlite3
import sys

from playwright.sync_api import expect, sync_playwright
from windows_editor import BINARY, editor, test_workspace
from windows_visits import prepare


def exercise(ui, output):
    ui.connected("innk")
    page = ui.page
    errors = []
    page.on("pageerror", lambda err: errors.append(str(err)))
    page.set_viewport_size(dict(width=1410, height=890))
    ui.button("방문 통계").click()
    panel = page.get_by_role("region", name="방문 분석")
    table = panel.get_by_role("table", name="방문 활동 기록")
    menu = page.get_by_role("menu", name="방문 기록 필터")
    button = lambda name: panel.get_by_role("button", name=name, exact=True)
    item = lambda name: menu.get_by_role("menuitem", name=name, exact=True)
    hint = page.get_by_role("tooltip")
    expect(table).to_be_visible(timeout=15000)
    button("지도 접기").click()

    def capture(name):
        if output:
            output.mkdir(exist_ok=True, parents=True)
            box = panel.bounding_box()
            # Include the floating menu, which lives outside the scroll container.
            page.screenshot(path=str(output / (name + ".png")), clip={
                "x": box["x"], "y": box["y"], "width": box["width"], "height": min(box["height"], 620)
            })

    def ready():
        expect(menu).to_have_count(0)
        expect(panel).to_have_attribute("aria-busy", "false")
        expect(panel.get_by_role("alert")).to_have_count(0)

    def open_menu(target, label):
        target.click(button="right")
        expect(menu).to_be_visible()
        expect(menu).to_contain_text(label)
        expect(hint).to_have_count(0)
        assert menu.evaluate("""n=>{const r=n.getBoundingClientRect();return r.left>=0 && r.top>=0 &&
            r.bottom<=innerHeight && r.right<=innerWidth && n.scrollWidth<=n.clientWidth+1}""")

    facebook = button("프로그램 필터 · Facebook 미리보기").first
    google = button("프로그램 필터 · Googlebot").first
    host = button("Google 검색 · search.example").first
    target_ip = "192.0.2.1"
    facebook.hover()
    expect(hint).to_contain_text("facebookexternalhit/1.1")
    open_menu(facebook, "프로그램 · Facebook 미리보기")
    # B169. A late WebView2 event for an already completed scroll must not
    # close the menu. A real movement of the source row must dismiss it.
    panel.dispatch_event("scroll")
    page.evaluate("() => new Promise(requestAnimationFrame)")
    expect(menu).to_be_visible()
    capture("menu")
    page.keyboard.press("Escape")
    expect(menu).to_have_count(0)
    expect(facebook).to_be_focused()
    open_menu(facebook, "프로그램 · Facebook 미리보기")
    panel.evaluate("e => e.scrollBy(0, e.scrollTop ? -32 : 32)")
    expect(menu).to_have_count(0)
    facebook.press("Shift+F10")
    expect(item("필터 추가")).to_be_focused()
    page.keyboard.press("ArrowDown")
    expect(item("필터 제외")).to_be_focused()
    page.keyboard.press("Enter")
    ready()
    expect(facebook).to_have_count(0)
    expect(google).to_be_visible()
    expect(button("제외 필터 해제 · 프로그램 · Facebook 미리보기")).to_be_visible()
    expect(button("조건으로 알림 만들기")).to_be_disabled()
    expect(panel.get_by_test_id("page-views")).to_have_text("21")

    open_menu(host, "유입 · search.example")
    item("필터 제외").click()
    ready()
    expect(host).to_have_count(0)
    expect(button("Google 검색 · news.search.example").first).to_be_visible()
    expect(google).to_be_visible()
    expect(table).not_to_contain_text("8080")
    button("IP별").click()
    ready()
    open_menu(button(target_ip), "IP · " + target_ip)
    item("필터 제외").click()
    ready()
    expect(button(target_ip)).to_have_count(0)
    expect(button("IP별")).to_have_attribute("aria-pressed", "true")
    expect(panel.get_by_test_id("unique-visitors")).to_have_text("5")
    button("방문 기록").click()
    ready()
    expect(table).not_to_contain_text(target_ip)
    expect(google).to_be_visible()
    capture("excluded")

    # Adding a program must leave the other exclusions in place.
    open_menu(google, "Googlebot")
    item("필터 추가").click()
    ready()
    expect(button("프로그램 필터 해제 · Googlebot")).to_be_visible()
    expect(panel.locator(".excluded")).to_have_count(3)
    expect(table.locator("tbody tr")).to_have_count(1)
    # Flip a selected program directly. No contradictory positive is left behind.
    open_menu(google, "Googlebot")
    item("필터 제외").click()
    ready()
    expect(google).to_have_count(0)
    expect(button("프로그램 필터 해제 · Googlebot")).to_have_count(0)
    expect(panel.locator(".excluded")).to_have_count(4)
    button("제외 필터 해제 · 프로그램 · Facebook 미리보기").click()
    ready()
    expect(facebook).to_be_visible()
    expect(google).to_have_count(0)
    button("필터 초기화").click()
    ready()
    expect(panel.locator(".excluded")).to_have_count(0)
    expect(panel.get_by_test_id("page-views")).to_have_text("23")
    expect(button("조건으로 알림 만들기")).to_be_enabled()

    button("유입 경로").click()
    ready()
    open_menu(host, "search.example")
    item("필터 추가").click()
    ready()
    expect(table.locator("tbody tr")).to_have_count(2)
    expect(button("유입 · search.example")).to_be_visible()
    open_menu(host, "search.example")
    item("필터 제외").click()
    ready()
    expect(button("유입 · search.example")).to_have_count(0)
    expect(host).to_have_count(0)
    expect(button("Google 검색 · news.search.example").first).to_be_visible()
    expect(panel.locator(".excluded")).to_have_count(1)
    button("필터 초기화").click()
    ready()

    # A type and a specific program have deliberately different scopes.
    open_menu(button("자동화 추정").first, "접속 유형 · 자동화 추정")
    item("필터 제외").click()
    ready()
    expect(facebook).to_have_count(0)
    expect(google).to_have_count(0)
    expect(panel.get_by_test_id("page-views")).to_have_text("20")
    button("필터 초기화").click()
    ready()

    button("지도 펼치기").click()
    japan = panel.locator(".rank", has_text="일본")
    open_menu(japan, "지역 · 일본")
    item("필터 제외").click()
    ready()
    expect(japan).to_have_count(0)
    expect(panel.locator(".rank", has_text="대한민국")).to_be_visible()
    expect(table).not_to_contain_text("Tokyo")
    expect(panel.get_by_test_id("unique-visitors")).to_have_text("5")
    button("필터 초기화").click()
    ready()
    expect(japan).to_be_visible()
    button("지도 접기").click()

    page.set_viewport_size(dict(width=440, height=730))
    open_menu(facebook, "Facebook 미리보기")
    page.mouse.click(300, 17)  # Empty space in the tab strip, outside the menu and sidebar.
    expect(menu).to_have_count(0)
    expect(panel.locator(".excluded")).to_have_count(0)
    open_menu(facebook, "Facebook 미리보기")
    item("필터 제외").click()
    ready()
    assert panel.evaluate("n=>n.scrollWidth <= n.clientWidth+1")
    assert page.evaluate("window.siteClicks") == [], "Right-click and Shift+F10 never open a browser"
    assert not errors, errors


def check(binary=BINARY, output=None):
    with test_workspace() as folder, sync_playwright() as pw:
        db = prepare(folder, binary)
        with closing(sqlite3.connect(db)) as con:
            con.executescript("""
            ALTER TABLE visit_log ADD COLUMN client TEXT;
            ALTER TABLE visit_log ADD COLUMN client_name TEXT;
            ALTER TABLE visit_log ADD COLUMN user_agent TEXT;
            ALTER TABLE visit_log ADD COLUMN referrer TEXT;
            ALTER TABLE visit_log ADD COLUMN referrer_url TEXT;
            UPDATE visit_log SET client='browser',user_agent='Mozilla/5.0';
            UPDATE visit_log SET client='bot',client_name='Facebook 미리보기',
                user_agent='facebookexternalhit/1.1' WHERE id IN (1,2);
            UPDATE visit_log SET client='bot',client_name='Googlebot',user_agent='Googlebot/2.1' WHERE id=3;
            UPDATE visit_log SET referrer='https://search.example',referrer_url='https://search.example/a?x=1' WHERE id=4;
            UPDATE visit_log SET referrer='http://search.example:8080',referrer_url='http://search.example:8080/b' WHERE id=5;
            UPDATE visit_log SET referrer='https://news.search.example' WHERE id=6;
            """)
        digest = hashlib.sha256(db.read_bytes()).digest()
        with editor(pw, folder) as ui:
            exercise(ui, output)
        assert digest == hashlib.sha256(db.read_bytes()).digest()
    print("B160 OK: menu, keyboard, program, IP, domain, combined conditions, direction, reset and read-only DB")


if __name__ == "__main__":
    check(*(Path(arg).resolve() for arg in sys.argv[1:]))
