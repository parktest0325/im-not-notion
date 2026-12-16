"""B74/B75. Exercise a temporary client, synthetic history, lifetime counters and engine switching."""
import json
from playwright.sync_api import expect, sync_playwright

from test_visits import DATABASE, sample
from windows_editor import editor, seed, test_workspace


def prepare(folder):
    seed(folder)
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
    panel.locator("circle.place").filter(has=page.locator("title", has_text="Tokyo")).first.hover()
    expect(map_area.locator(".tooltip")).to_contain_text("Tokyo → 서버")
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
    expect(panel.get_by_label("통계 기간")).to_have_value("7")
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


def exercise(ui):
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
    expect(period).to_have_value("7")
    counts(6, 23, 15)
    exercise_map(ui, panel)
    expect(period).to_have_value("7")
    period.select_option("0")
    counts(6, 27, 18)
    expect(table.locator("tr")).to_have_count(25)
    expect(panel.locator("circle.place")).to_have_count(5)
    expect(table).to_contain_text("127.0.0.1")
    expect(table).to_contain_text("내부 네트워크")
    expect(table).to_contain_text("잠금 화면")
    ui.button("다음 기록").click()
    expect(table.locator("tr")).to_have_count(11)
    ui.button("이전 기록").click()
    expect(table.locator("tr")).to_have_count(25)
    panel.locator("circle.place").filter(has=page.locator("title", has_text="Seoul")).first.click()
    counts(1, 6, 3)
    expect(table.locator("tr")).to_have_count(6)
    expect(table).not_to_contain_text("Tokyo")
    ui.button("필터 초기화").click()
    counts(6, 27, 18)
    ui.button("IP별").click()
    expect(table.locator("tr")).to_have_count(6)
    table.get_by_role("button", name="2001:db8::5", exact=True).click()
    counts(1, 3, 3)
    expect(table).to_contain_text("Tokyo")
    ui.button("필터 초기화").click()
    counts(6, 27, 18)
    ui.button("페이지별").click()
    expect(table.locator("tr")).to_have_count(3)
    table.get_by_role("button", name="Rust와 SQLite", exact=False).click()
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
    expect(period).to_have_value("7")
    counts(6, 23, 15)
    ui.choose("Hugo")
    ui.connected("Hugo")
    expect(ui.button("방문 통계")).to_have_count(0)
    print("B74 OK - real IP, region, path, period, pagination, map, old counters, layout and engine controls")


if __name__ == "__main__":
    with test_workspace() as folder:
        prepare(folder)
        with sync_playwright() as pw, editor(pw, folder) as ui:
            exercise(ui)
