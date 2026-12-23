"""B74/B75. Exercise a temporary client, synthetic history, lifetime counters and engine switching."""
import json
from pathlib import Path
import sqlite3
import sys
import time
from contextlib import closing
from playwright.sync_api import expect, sync_playwright

from test_visits import DATABASE, sample
from windows_editor import BINARY, editor, seed, test_workspace


def include(page, target):
    # B169. Activate a positive filter only through the context menu.
    target.click(button="right")
    menu = page.get_by_role("menu", name="방문 기록 필터")
    menu.get_by_role("menuitem", name="필터 추가").click()
    expect(menu).to_have_count(0)


def prepare(folder, binary=BINARY):
    seed(folder, binary=binary)
    root = folder / "innk"
    with (root / "config.toml").open("a", encoding="utf8") as config:
        config.write(f"\ndatabase='{DATABASE}'\nvisit_details=true\nvisit_map_auto=true\ngeoip_db='data/city.mmdb'\n[features]\nvisits=true\n")
    # A second connection with older counters and no location DB.
    other = folder / "older"
    (other / "content").mkdir(parents=True)
    (other / "config.toml").write_text(
        f"content_dir='content'\ndatabase='{DATABASE}'\n[features]\nvisits=true\n", encoding="utf8")
    sample(other, legacy=True)
    manifest = folder / "INN.local.json"
    entries = json.loads(manifest.read_text(encoding="utf8"))
    entries["sites"].insert(0, dict(id="older", name="이전 서버", root="older", config="config.toml", port=8088))
    manifest.write_text(json.dumps(entries), encoding="utf8")
    return sample(root)


def exercise_map(ui, panel):
    # B75. Use native wheel and pointer input in WebView2, including a non-central anchor.
    page = ui.page
    map_area = panel.get_by_test_id("visit-map")
    svg = map_area.locator("svg[role=group]")
    chart = panel.get_by_test_id("visit-trails")
    server = panel.get_by_test_id("visit-destination")
    scroll = panel.locator(".visits")
    page.emulate_media(reduced_motion="no-preference")
    expect(server).to_be_visible()
    assert server.evaluate("el => el.classList.contains('overlap')"), "Seoul visitor remains visible at the server"
    expect(chart).to_have_attribute("data-still", "false")
    expect(ui.button("도착 위치 설정")).to_contain_text("서버 IP · Seoul")
    assert chart.evaluate("""async el => {
        const delay = () => new Promise(r => setTimeout(r, 180));
        await delay();
        const frame = el.toDataURL();
        await delay();
        return frame !== el.toDataURL();
    }"""), "the comet should move"
    page.emulate_media(reduced_motion="reduce")
    expect(chart).to_have_attribute("data-still", "true")
    assert chart.evaluate("""async el => {
        const delay = () => new Promise(r => setTimeout(r, 140));
        await delay();
        const frame = el.toDataURL();
        await delay();
        const ctx = el.getContext('2d');
        return frame === el.toDataURL() && ctx.getImageData(0,0,el.width,el.height).data.some(x => x);
    }"""), "reduced motion should retain static paths"
    page.emulate_media(reduced_motion="no-preference")

    rect = svg.bounding_box()
    x = round(rect["x"] + rect["width"] * .68)
    y = round(rect["y"] + rect["height"] * .42)
    before = scroll.evaluate("e => e.scrollTop")
    page.mouse.move(x, y)
    page.mouse.wheel(0, -240)
    expect(ui.button("지도 원래 크기")).to_be_enabled()
    left, top, width, height = (float(v) for v in svg.get_attribute("viewBox").split())
    assert 0 < width < 3600 and 0 < height < 1800
    assert abs(left - (3600 - width) * (x - rect["x"]) / rect["width"]) < 1
    assert abs(top - (1800 - height) * (y - rect["y"]) / rect["height"]) < 1
    page.mouse.down()
    page.mouse.move(x + 30, y - 10, steps=5)
    page.mouse.up()
    assert float(svg.get_attribute("viewBox").split()[0]) < left
    assert panel.locator("circle.place").count() == 5
    page.mouse.wheel(0, 420)
    expect(svg).to_have_attribute("viewBox", "0 0 3600 1800")
    page.mouse.wheel(0, 150)
    page.wait_for_timeout(160)
    assert scroll.evaluate("e => e.scrollTop") == before
    ui.button("지도 확대").click()
    expect(svg).to_have_attribute("viewBox", "900 450 1800 900")
    ui.button("지도 원래 크기").click()
    panel.locator("circle.place").filter(has=page.locator("title", has_text="일본")).first.hover()
    expect(map_area.locator(".tooltip")).to_contain_text("일본 → 서버")
    # An explicit zero is a valid coordinate. Empty fields must never imply a Gulf of Guinea default.
    ui.button("도착 위치 설정").click()
    entry = panel.get_by_role("form", name="서버 위치 보정")
    latitude = entry.get_by_label("위도")
    longitude = entry.get_by_label("경도")
    for lat, lon in [("", "0"), ("91", "0"), ("0", "-181")]:
        latitude.fill(lat)
        longitude.fill(lon)
        entry.get_by_role("button", name="적용").click()
        expect(entry.get_by_role("alert")).to_be_visible()
        expect(ui.button("도착 위치 설정")).to_contain_text("서버 IP")
    latitude.fill("0")
    longitude.fill("0")
    entry.get_by_role("button", name="적용").click()
    expect(ui.button("도착 위치 설정")).to_contain_text("직접 지정")
    assert server.evaluate("e => e.style.left === '50%' && e.style.top === '50%'")
    ui.button("방문 통계 탭 닫기").click()
    ui.choose("이전 서버")
    ui.connected("이전 서버")
    ui.button("방문 통계").click()
    expect(ui.button("도착 위치 설정")).to_contain_text("서버 위치 미확인")
    expect(panel.get_by_label("통계 기간")).to_have_value("1")
    expect(panel.get_by_test_id("page-views")).to_have_text("0")
    expect(panel).to_contain_text("이전 집계")
    expect(server).to_have_count(0)
    expect(chart).to_have_count(0)
    panel.get_by_label("통계 기간").select_option("lifetime")
    expect(panel.get_by_test_id("page-views")).to_have_text("181")
    ui.choose("innk")
    ui.connected("innk")
    ui.button("방문 통계").click()
    expect(ui.button("도착 위치 설정")).to_contain_text("직접 지정")
    ui.button("도착 위치 설정").click()
    ui.button("서버 IP로 복원").click()
    expect(ui.button("도착 위치 설정")).to_contain_text("서버 IP · Seoul")
    assert server.evaluate("e => parseFloat(e.style.left) > 80")
    print("B75 OK - wheel, pan, replay, reduced motion, local correction, validation, reset")


def detailed_history(database):
    # B146/B147. Include a tight cluster, two identical coordinates, and a distant server.
    places = [
        ("South Korea", "KR", "경기도", "수원", 37.2636, 127.0286),
        ("South Korea", "KR", "부산광역시", "부산", 35.18, 129.07),
        ("South Korea", "KR", "인천광역시", "인천", 37.4563, 126.7052),
        ("South Korea", "KR", "제주도", "제주", 33.51, 126.52),
        ("South Korea", "KR", "서울", "서울 중구", 37.56, 126.98),
        ("Canada", "CA", "Ontario", "Toronto", 43.65, -79.38),
        ("Singapore", "SG", None, "Singapore", 1.35, 103.81),
        ("Australia", "AU", "Victoria", "Melbourne", -37.81, 144.96),
        ("France", "FR", None, "Paris", 48.86, 2.35),
        ("Egypt", "EG", None, "Cairo", 30.04, 31.24),
        ("India", "IN", None, "Mumbai", 19.08, 72.88),
        ("Kenya", "KE", None, "Nairobi", -1.29, 36.82),
        ("South Africa", "ZA", None, "Cape Town", -33.93, 18.42),
    ]
    with closing(sqlite3.connect(database)) as db:
        db.execute("ALTER TABLE visit_log ADD COLUMN referrer TEXT")
        db.execute("UPDATE visit_log SET referrer='direct' WHERE kind='post'")
        db.execute("UPDATE visit_log SET referrer='internal' WHERE kind='page'")
        for i, place in enumerate(places):
            src = "https://search.example" if i < 5 else "https://news.example"
            db.execute("INSERT INTO visit_log VALUES (NULL,?,?,?,?,?,?,?,?,?,?,?,?,?)",
                       (int(time.time()), f"192.0.2.{101+i}", *place, "/blog/", None, "", "page", src))
        db.commit()


def b146_detail_and_b147_sources(ui, panel, database):
    detailed_history(database)
    ui.button("통계 새로고침").click()
    expect(panel.get_by_test_id("page-views")).to_have_text("36")
    svg = panel.locator("svg[role=group]")
    tracks = panel.get_by_test_id("visit-paths")
    assert tracks.get_attribute("d").count("M") > 5
    assert panel.locator(".rank").count() > 6
    assert panel.locator("circle.place").count() == 13
    panel.locator(".rank", has_text="대한민국").click()
    expect(panel.get_by_test_id("visit-region")).to_be_visible()
    expect(panel.locator(".divisions")).to_have_count(1)
    assert float(svg.get_attribute("viewBox").split()[2]) < 230
    assert panel.locator(".city").count() >= 2
    expect(panel.locator(".rank")).to_have_count(6)
    expect(panel.locator(".rank", has_text="경기도")).to_be_visible()
    expect(panel.get_by_test_id("visit-destination")).to_be_visible()
    assert panel.locator("circle.place").count() == 5
    panel.locator("circle.place").filter(has=ui.page.locator("title", has_text="개 지역")).first.click()
    expect(panel.get_by_label("겹친 접속지")).to_be_visible()
    ui.button("접속지 닫기").click()
    panel.locator(".rank", has_text="부산").click()
    expect(panel.locator("tbody tr")).to_have_count(25)
    expect(panel.get_by_test_id("page-views")).to_have_text("36")
    expect(panel.locator(".filters")).to_have_count(0)
    expect(panel.get_by_test_id("visit-direction")).to_be_visible()
    expect(tracks).to_be_visible()
    ui.button("대한민국 전체").click()
    ui.button("전체 국가").click()
    expect(svg).to_have_attribute("viewBox", "0 0 3600 1800")
    panel.locator(".rank", has_text="독일").click()
    expect(panel.get_by_test_id("visit-direction")).to_be_visible()
    expect(panel.locator(".city", has_text="Berlin")).to_be_visible()
    ui.button("전체 국가").click()
    ui.button("유입 경로").click()
    table = panel.locator("tbody")
    expect(table.locator("tr")).to_have_count(5)
    for key in ["이전 기록", "직접 / 출처 미상", "사이트 내부", "search.example", "news.example"]:
        expect(table).to_contain_text(key)
    # B146/B147. A previous zoom can leave all of a new filter's points off screen.
    ui.button("지도 확대").click()
    expect(svg).to_have_attribute("viewBox", "900 450 1800 900")
    ui.button("IP별").click()
    expect(table).to_contain_text("192.0.2.101")
    ui.button("유입 경로").click()
    expect(table.locator("tr")).to_have_count(5)
    expect(svg).to_have_attribute("viewBox", "900 450 1800 900")
    include(ui.page, table.get_by_role("button", name="Google 검색 · search.example", exact=True))
    expect(table.locator("tr")).to_have_count(5)
    expect(tracks).to_have_attribute("data-count", "1")
    expect(svg).to_have_attribute("viewBox", "0 0 3600 1800")
    expect(panel.get_by_test_id("page-views")).to_have_text("5")
    expect(table).not_to_contain_text("news.example")
    ui.button("필터 초기화").click()
    expect(panel.get_by_test_id("page-views")).to_have_text("36")
    print("B146/B147 OK - 24h, persistent lines, clusters, country and city, direction, referral filtering")


def b150_korean_map(ui, panel):
    # B150/B169. Browse a district without changing any of the report's filters.
    page = ui.page
    page.set_viewport_size(dict(width=1370, height=940))
    svg = panel.locator("svg[role=group]")
    level = panel.get_by_test_id("kr-level")
    admin = panel.locator(".admin-name")
    remote = []

    def network(request):
        from urllib.parse import urlsplit
        url = urlsplit(request.url)
        if url.scheme in ("http", "https") and url.hostname not in ("tauri.localhost", "ipc.localhost"):
            remote.append(url.hostname)

    page.on("request", network)
    expect(level).to_have_count(0)
    panel.locator(".rank", has_text="대한민국").first.click()
    expect(level).to_have_text("시·도")
    panel.locator(".rank", has_text="Seoul").first.click()
    expect(level).to_have_text("시·군·구")
    expect(panel.locator('.district[data-code="11710"]')).to_have_count(1)
    expect(admin.filter(has_text="송파구")).to_be_visible()
    expect(panel.locator("tbody tr")).to_have_count(25)
    expect(panel.get_by_test_id("page-views")).to_have_text("36")
    svg.scroll_into_view_if_needed()
    x, y = svg.evaluate("""e => {
        const p = e.createSVGPoint();
        p.x = (127.12+180)*10; p.y = (90-37.505)*10;
        const q = p.matrixTransform(e.getScreenCTM());
        return [q.x,q.y];
    }""")
    page.mouse.click(x, y)
    page.mouse.move(15, 20)
    expect(level).to_have_text("읍·면·동")
    expect(admin.filter(has_text="송파1동")).to_be_visible()
    assert 0 < panel.locator("path.town").count() < 250
    # The true polygon still identifies Samjeon when the collision filter hides its static label.
    spot = svg.evaluate("""e => {
        const p = e.createSVGPoint();
        p.x = (127.09231+180)*10; p.y = (90-37.50222)*10;
        const q = p.matrixTransform(e.getScreenCTM());
        return [q.x,q.y];
    }""")
    page.mouse.move(*spot)
    expect(panel.get_by_test_id("kr-place")).to_have_text("서울특별시 송파구 삼전동")
    page.mouse.move(10, 10)
    expect(panel.get_by_test_id("kr-place")).to_have_count(0)
    expect(panel.get_by_test_id("page-views")).to_have_text("36")
    expect(panel.locator("tbody tr")).to_have_count(25)
    expect(panel.locator("circle.place")).to_have_count(1)
    arrow = panel.get_by_test_id("visit-direction").bounding_box()
    controls = panel.locator(".chart .controls").bounding_box()
    assert arrow["x"] > controls["x"] + controls["width"]
    initial = svg.get_attribute("viewBox")
    box = svg.bounding_box()
    x = box["x"] + box["width"] * .55
    y = box["y"] + box["height"] * .56
    page.mouse.move(x, y)
    page.mouse.wheel(0, -240)
    expect(ui.button("지도 확대")).to_be_disabled()
    assert float(svg.get_attribute("viewBox").split()[2]) < float(initial.split()[2])
    expect(admin.filter(has_text="삼전동")).to_be_visible()
    page.mouse.down()
    page.mouse.move(x + 130, y - 36, steps=10)
    page.mouse.up()
    expect(ui.button("지도 확대")).to_be_disabled()
    page.mouse.wheel(0, 240)
    expect(ui.button("지도 확대")).to_be_enabled()
    page.emulate_media(color_scheme="dark")
    page.set_viewport_size(dict(width=420, height=550))
    button = ui.button("한국 지도 출처와 이용 조건")
    button.click()
    source = panel.get_by_role("region", name="한국 지도 출처")
    for text in ["SGIS", "공공누리 제1유형", "vuski/admdongkor", "단순화", "CC BY 4.0", "2026-10-01"]:
        expect(source).to_contain_text(text)
    for link in ("https://sgis.kostat.go.kr", "https://github.com/vuski/admdongkor"):
        expect(source).to_contain_text(link)
    assert source.locator("a", has_text="경계 데이터").get_attribute("href").endswith("/LICENSE-DATA")
    assert source.evaluate("e => e.scrollWidth <= e.clientWidth+1")
    assert panel.locator(".visits").evaluate("el => el.scrollWidth <= el.clientWidth + 1")
    page.keyboard.press("Escape")
    expect(source).to_have_count(0)
    expect(button).to_be_focused()
    page.emulate_media(color_scheme="light")
    page.set_viewport_size(dict(width=1190, height=820))
    ui.button("대한민국 전체").click()
    ui.button("전체 국가").click()
    expect(level).to_have_count(0)
    panel.locator(".rank", has_text="독일").click()
    expect(panel.locator(".city", has_text="Berlin")).to_be_visible()
    expect(panel.get_by_test_id("kr-districts")).to_have_count(0)
    expect(level).to_have_count(0)
    ui.button("전체 국가").click()
    page.remove_listener("request", network)
    assert not remote, remote
    print("B150 OK - local Korea, Seoul, Songpa, Samjeon, filter, wheel, pan, attribution, no remote maps")


def exercise(ui, database=None):
    page = ui.page
    page.set_viewport_size(dict(width=1190, height=820))
    ui.connected("innk")
    ui.button("방문 통계").click()
    panel = page.get_by_role("tabpanel", name="방문 통계")
    table = panel.locator("tbody")

    def counts(unique, views, reads):
        if unique is not None:
            expect(panel.get_by_test_id("unique-visitors")).to_have_text(str(unique))
        expect(panel.get_by_test_id("page-views")).to_have_text(str(views))
        expect(panel.get_by_test_id("article-views")).to_have_text(str(reads))

    period = panel.get_by_label("통계 기간")
    expect(period).to_have_value("1")
    counts(6, 23, 15)
    exercise_map(ui, panel)
    expect(period).to_have_value("1")
    period.select_option("0")
    counts(6, 27, 18)
    expect(table.locator("tr")).to_have_count(25)
    expect(panel.locator("circle.place")).to_have_count(5)
    expect(table).to_contain_text("127.0.0.1")
    expect(table).to_contain_text("내부 네트워크")
    expect(table).to_contain_text("잠금 화면")
    ui.button("다음 기록").click()
    expect(table.locator("tr")).to_have_count(11)
    panel.locator("footer").get_by_role("button", name="이전 기록", exact=True).click()
    expect(table.locator("tr")).to_have_count(25)
    korea = panel.locator("circle.place").filter(has=page.locator("title", has_text="대한민국")).first
    korea.click()
    expect(ui.button("전체 국가")).to_be_visible()
    counts(6, 27, 18)
    expect(table.locator("tr")).to_have_count(25)
    ui.button("전체 국가").click()
    include(page, korea)
    counts(1, 6, 3)
    expect(table.locator("tr")).to_have_count(6)
    expect(table).not_to_contain_text("Tokyo")
    ui.button("필터 초기화").click()
    counts(6, 27, 18)
    ui.button("IP별").click()
    expect(table.locator("tr")).to_have_count(6)
    japan = table.get_by_role("button", name="2001:db8::5", exact=True)
    japan.click()
    counts(6, 27, 18)
    assert page.evaluate("window.siteClicks.splice(0)") == ["https://ipinfo.io/2001:db8::5"]
    include(page, japan)
    counts(1, 3, 3)
    expect(table).to_contain_text("Tokyo")
    ui.button("필터 초기화").click()
    counts(6, 27, 18)
    ui.button("페이지별").click()
    expect(table.locator("tr")).to_have_count(3)
    include(page, table.get_by_role("button", name="Rust와 SQLite", exact=False))
    counts(3, 9, 9)
    ui.button("필터 초기화").click()
    counts(6, 27, 18)
    ui.button("지역별").click()
    expect(table.locator("tr")).to_have_count(6)
    panel.get_by_label("IP 주소 검색").fill("127.0.0.1")
    ui.button("IP 검색").click()
    counts(1, 6, 3)
    expect(panel.get_by_test_id("visit-trails")).to_have_count(0)
    ui.button("필터 초기화").click()
    counts(6, 27, 18)
    period.select_option("7")
    expect(panel.get_by_test_id("page-views")).to_have_text("23")
    period.select_option("lifetime")
    counts(None, 181, 82)
    expect(panel.get_by_test_id("visit-trails")).to_have_count(0)
    expect(panel.get_by_test_id("visit-destination")).to_have_count(0)
    expect(table).to_contain_text("한글")
    expect(table).to_contain_text("현재 글을 찾을 수 없음")
    ui.button("지역별 누적").click()
    expect(table).to_contain_text("Boston")
    period.select_option("0")
    counts(6, 27, 18)
    for size in [(1280, 800), (950, 640), (600, 490), (420, 550)]:
        page.set_viewport_size(dict(width=size[0], height=size[1]))
        page.wait_for_timeout(150)
        assert panel.locator(".visits").evaluate("el => el.scrollWidth <= el.clientWidth + 1"), size
    page.set_viewport_size(dict(width=1190, height=820))
    ui.button("방문 통계 탭 닫기").click()
    expect(panel).to_have_count(0)
    ui.button("방문 통계").click()
    expect(period).to_have_value("1")
    counts(6, 23, 15)
    if database:
        b146_detail_and_b147_sources(ui, panel, database)
        b150_korean_map(ui, panel)
    ui.choose("Hugo")
    ui.connected("Hugo")
    expect(ui.button("방문 통계")).to_have_count(0)
    print("B74 OK - real IP, region, path, period, pagination, map, old counters, layout and engine controls")


if __name__ == "__main__":
    with test_workspace() as folder:
        database = prepare(folder, Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else BINARY)
        with sync_playwright() as pw, editor(pw, folder) as ui:
            exercise(ui, database)
