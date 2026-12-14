"""B74. Exercise a temporary client, synthetic history, lifetime counters and engine switching."""
from playwright.sync_api import expect, sync_playwright

from test_visits import DATABASE, sample
from windows_editor import editor, seed, test_workspace


def prepare(folder):
    seed(folder)
    root = folder / "innk"
    with (root / "config.toml").open("a", encoding="utf8") as config:
        config.write(f"\ndatabase='{DATABASE}'\nvisit_details_days=30\ngeoip_db='data/city.mmdb'\n[features]\nvisits=true\n")
    return sample(root)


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
    ui.button("지도 확대").click()
    expect(panel.get_by_test_id("visit-map").locator("svg[role='group']")).to_have_attribute("viewBox", "900 392.5 1800 785")
    ui.button("지도 원래 크기").click()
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
    ui.button("필터 초기화").click()
    counts(6, 27, 18)
    period = panel.get_by_label("통계 기간")
    period.select_option("7")
    expect(panel.get_by_test_id("page-views")).to_have_text("23")
    period.select_option("lifetime")
    counts(None, 181, 82)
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
    ui.choose("Hugo")
    ui.connected("Hugo")
    expect(ui.button("방문 통계")).to_have_count(0)
    print("B74 OK - real IP, region, path, period, pagination, map, old counters, layout and engine controls")


if __name__ == "__main__":
    with test_workspace() as folder:
        prepare(folder)
        with sync_playwright() as pw, editor(pw, folder) as ui:
            exercise(ui)
