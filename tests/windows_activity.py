"""B152/B153/B154. Real INN, browser, SQLite and a disposable innk. No live destinations.

python tests/windows_activity.py <innk.exe> <themes> [INN.exe] [screenshot directory]
"""
from contextlib import closing
import json
from pathlib import Path
import re
import shutil
import sqlite3
import subprocess
import sys
import time
from urllib.request import Request, urlopen

from windows_community import port
from windows_editor import BINARY, editor, expect, seed, sync_playwright, test_workspace
from windows_visits import include


def configure(folder, web, admin, themes):
    root = folder / "innk"
    shutil.copytree(themes / "default", root / "themes/default")
    path = folder / "INN.local.json"
    profile = json.loads(path.read_text(encoding="utf8"))
    profile["sites"][1]["port"] = web
    path.write_text(json.dumps(profile), encoding="utf8")
    base = f"http://127.0.0.1:{web}"
    cfg = root / "config.toml"
    cfg.write_text(
        f'listen="127.0.0.1:{web}"\nmanagement_port={admin}\nsite_title="INN Test"\n'
        f'theme="default"\ncontent_dir="content"\nbase_url="{base}"\n'
        'database="data/blog.sqlite3"\nvisit_details=true\nvisit_user_agent="all"\nvisit_referrer="full"\n'
        'sections=[{id="research",label="연구 기록",layout="list"}]\n'
        'post_password_hash="$argon2id$v=19$m=19456,t=2,p=1$PD97QhT0/X6NCKBEVUYavQ$GXOYSg9ojyauhQAOhSf/oHXU+Ce+Mxf4ntvT9gUf9Ro"\n'
        '[features]\nvisits=true\ncomments=false\nguestbook=false\n', encoding="utf8")
    for n, (name, title, scope, lock) in enumerate([
        ("private", "개인 서버 점검 노트", "private", "false"),
        ("잠금", "데이터베이스 이관 기록", "private", "true"),
        ("post", "SQLite의 인덱스 설계", "public", "false"),
    ], 1):
        (root / ("content/" + name + ".md")).write_text(
            f"---\nid: 10000000-0000-4000-8000-00000000000{n}\nvisibility: {scope}\n"
            f"protected: {lock}\ntitle: {title}\n---\nBody {name}", encoding="utf8")
    (root / "content/research").mkdir()
    (root / "content/research/first.md").write_text(
        "---\ntitle: 네트워크 실험\nvisibility: public\n---\nTest B156", encoding="utf8")
    (root / "data").mkdir(exist_ok=True)
    return root, base


def visit(ui, tab, base, name, path):
    ui.item(name + ".md").click()
    button = ui.button("사이트 보기")
    expect(button).to_have_attribute("data-hint", base + path)
    button.click()
    ui.page.wait_for_function("window.siteClicks.length > 0", timeout=10000)
    link, = ui.page.evaluate("window.siteClicks.splice(0)")
    assert re.fullmatch(re.escape(base) + "/_inn/open/[0-9a-f-]{36}", link), link
    assert tab.goto(link).status == 200
    assert tab.url == base + path, tab.url
    assert tab.request.get(link).status == 404


def exercise(ui, tab, root, base, screenshots):
    ui.connected("innk")
    page = ui.page
    errors = []
    page.on("pageerror", lambda error: errors.append(str(error)))
    page.set_viewport_size(dict(width=1440, height=960))
    visit(ui, tab, base, "private", "/blog/private/")
    expect(tab.locator("body")).to_contain_text("Body private")
    assert tab.reload().status == 200
    lock = "/blog/%EC%9E%A0%EA%B8%88/"
    visit(ui, tab, base, "잠금", lock)
    expect(tab.locator("body")).not_to_contain_text("Body 잠금")
    for pw in ["incorrect", "P@ssw0rd"]:
        field = tab.locator('input[name="password"]').first
        field.fill(pw)
        with tab.expect_navigation() as nav:
            field.press("Enter")
        assert nav.value.status == (403 if pw == "incorrect" else 200)
    expect(tab.locator("body")).to_contain_text("Body 잠금")
    assert all(c["name"] != "innk_visit" for c in tab.context.cookies())
    with urlopen(Request(base + "/blog/post/", headers={
            "User-Agent": "Mozilla/5.0 (compatible; ExampleBot/1.2)",
            "Referer": "https://search.example/posts/intro?q=sqlite&token=never-store"})) as result:
        assert result.status == 200
    with urlopen(Request(base + "/blog/private/?from=inn", headers={
            "User-Agent": "Mozilla/5.0", "Sec-Fetch-Site": "cross-site"})) as result:
        assert result.status == 200
    with closing(sqlite3.connect(root / "data/blog.sqlite3")) as db:
        records = db.execute("SELECT activity,source_kind,referrer,client FROM visit_log ORDER BY id").fetchall()
        assert len(records) == 7, records
        assert records[0][:3] == ("private_read", "inn", "inn")
        assert records[1][1] != "inn"
        assert [row[:2] for row in records[2:5]] == [
            ("protected_view", "inn"), ("password_failed", "inn"), ("password_read", "inn")]
        assert records[5] == ("public_read", "external", "https://search.example", "bot")
        assert records[6] == ("private_read", "withheld", "direct", "browser")

    def capture(name):
        if screenshots:
            screenshots.mkdir(exist_ok=True, parents=True)
            page.screenshot(path=str(screenshots / (name + ".png")))

    ui.button("방문 통계").click()
    panel = page.get_by_role("region", name="방문 분석")
    table = panel.get_by_role("table", name="방문 활동 기록")
    label = lambda name: panel.get_by_label(name, exact=True)
    button = lambda name: panel.get_by_role("button", name=name, exact=True)

    def counts(records, views, reads, failures):
        expect(panel).to_have_attribute("aria-busy", "false")
        expect(table.locator("tbody [data-activity]")).to_have_count(records)
        for key, value in [("page-views", views), ("article-views", reads), ("password-failures", failures)]:
            expect(panel.get_by_test_id(key)).to_have_text(str(value))

    expect(table).to_be_visible(timeout=12000)
    button("지도 접기").click()
    counts(7, 5, 5, 1)
    expect(table).to_contain_text("search.example")
    # B159/B169. Full address in the tooltip, no query in the browser search.
    address = button("Google 검색 · search.example")
    expect(address).to_have_text("search.example")
    expect(table).not_to_contain_text("q=sqlite")
    address.hover()
    tooltip = page.get_by_role("tooltip")
    expect(tooltip).to_contain_text("https://search.example/posts/intro?q=sqlite&token=***")
    expect(tooltip).to_contain_text("도메인과 경로만 Google에서 검색")
    expect(tooltip).not_to_contain_text("never-store")
    expect(tooltip.locator("a")).to_have_count(0)
    expect(address).to_have_attribute("aria-describedby", "visit-referrer")
    capture("b159-source")
    page.keyboard.press("Escape")
    expect(tooltip).to_have_count(0)
    address.click()
    assert page.evaluate("window.siteClicks.splice(0)") == ["https://www.google.com/search?q=search.example%2Fposts%2Fintro"]
    counts(7, 5, 5, 1)
    expect(table).to_contain_text("주소 미전달")
    expect(table).to_contain_text("비밀번호 열람")
    expect(table).to_contain_text("비공개")
    capture("b154-activity")
    button("유입 경로").click()
    expect(button("유입 경로")).to_have_attribute("aria-pressed", "true")
    expect(table).to_have_count(0)
    expect(button("유입 경로 · INN")).to_be_visible()
    expect(button("유입 경로 · 직접 실행 추정")).to_be_visible()
    expect(button("유입 경로 · 외부 이동 · 주소 미전달")).to_be_visible()
    button("유입 경로 · INN").click()
    expect(button("유입 경로")).to_have_attribute("aria-pressed", "true")
    assert page.evaluate("window.siteClicks.length") == 0
    include(page, button("유입 경로 · INN"))
    counts(4, 2, 2, 1)
    expect(label("기록 유입")).to_have_value("inn")
    button("필터 초기화").click()
    counts(7, 5, 5, 1)
    for width in (880, 520, 420):
        page.set_viewport_size(dict(width=width, height=730))
        page.wait_for_timeout(150)
        capture(f"b154-narrow-{width}")
        extra = panel.evaluate("""e=>[...e.querySelectorAll('*')].filter(n=>n.getBoundingClientRect().right>e.getBoundingClientRect().right+1)
            .map(n=>[n.tagName, n.className, n.getBoundingClientRect().width]).slice(0,6)""")
        assert panel.evaluate("e=>e.scrollWidth <= e.clientWidth+1"), (width,extra)
    page.set_viewport_size(dict(width=1440, height=960))
    button("비밀번호 실패 기록").click()
    counts(7, 5, 5, 1)
    include(page, button("비밀번호 실패 기록"))
    counts(1, 0, 0, 1)
    expect(table).to_contain_text("데이터베이스 이관 기록")
    expect(table).to_contain_text("INN")
    button("필터 초기화").click()
    counts(7, 5, 5, 1)
    label("글 제목 또는 경로 검색").fill("이관")
    expect(label("글 제목 또는 경로 검색")).to_have_value("이관")
    button("글 검색").click()
    counts(3, 1, 1, 1)
    expect(button("조건으로 알림 만들기")).to_be_disabled()
    button("글 검색 지우기").click()
    counts(7, 5, 5, 1)
    label("기록 활동").select_option("private_read")
    counts(3, 3, 3, 0)
    label("기록 유입").select_option("not_inn")
    counts(2, 2, 2, 0)
    label("기록 접속 유형").select_option("no_bots")
    counts(2, 2, 2, 0)
    label("기록 경로 시작").fill("/blog/priv")
    label("기록 경로 시작").press("Enter")
    counts(2, 2, 2, 0)
    button("조건으로 알림 만들기").click()
    channel = page.get_by_role("tabpanel", name="알림 설정")
    use = channel.get_by_role("button", name="이 조건만 사용")
    expect(use).to_be_visible(timeout=10000)
    capture("b152-import")
    use.click()
    for name, value in [("활동", "private_read"), ("유입", "not_inn"), ("글 범위", "any"),
                        ("접속 유형", "no_bots"), ("경로 시작", "/blog/priv")]:
        expect(channel.get_by_label("규칙 1 " + name, exact=True)).to_have_value(value)
    expect(channel.get_by_label("알림 사용", exact=True)).not_to_be_checked()
    expect(channel.get_by_test_id("notification-preview")).to_contain_text("비공개 글 열람")
    capture("b152-rules")
    assert not (root / "data/notifications.json").exists()
    assert not list((root / "data").glob(".innk-*.tmp"))
    # B156. A configured section uses the same authenticated opening path as blog posts.
    ui.button("연구 기록").click()
    visit(ui, tab, base, "research/first", "/research/first/")
    expect(tab.locator("body")).to_contain_text("Test B156")
    assert tab.goto(base + "/research/").status == 200
    with closing(sqlite3.connect(root / "data/blog.sqlite3")) as db:
        assert db.execute("SELECT source_kind FROM visit_log WHERE path='/research/first/'").fetchone() == ("inn",)
    ui.button("방문 통계").click()
    expect(panel).to_be_visible()
    button("필터 초기화").click()
    expect(table).to_contain_text("연구 기록")
    # B157. Use the real HTTP recorder and simulate one pre-update bot row.
    for agent in ("curl/8.9", "GPTBot/32", "Mozilla/5.0 Googlebot/2.1", "kakaotalk-scrap/123"):
        with urlopen(Request(base + "/blog/post/", headers={"User-Agent": agent})) as result:
            assert result.status == 200
    with closing(sqlite3.connect(root / "data/blog.sqlite3")) as db:
        db.execute("UPDATE visit_log SET client_name=NULL,user_agent=NULL WHERE client_name='curl'")
        db.commit()
    label("기록 접속 유형").select_option("bot")
    counts(5, 5, 5, 0)
    for name in ["Googlebot", "GPTBot", "카카오톡 미리보기"]:
        expect(button("프로그램 필터 · " + name)).to_be_visible()
    for text in ["근거", "프로그램 미확인", "이전 기록", "새 기록", "User-Agent", "kakaotalk-scrap"]:
        expect(table).not_to_contain_text(text)
    expect(table.get_by_role("button", name="자동화 추정", exact=True)).to_have_count(5)
    # The legacy and unidentified rows use exactly the same plain label.
    assert [s.strip() for s in table.locator(".client").all_text_contents()].count("자동화 추정") == 2
    expect(table.locator("[aria-expanded]")).to_have_count(0)
    capture("b157-automation")
    # B158. Inspect the stored request header in the WebView without a new query.
    hint = page.get_by_role("tooltip")
    client_buttons = table.get_by_role("button", name="자동화 추정", exact=True)
    client_buttons.nth(3).hover()  # Historical row with no captured header.
    expect(hint).to_have_count(0)
    client_buttons.last.hover()
    expect(hint).to_contain_text("Mozilla/5.0 (compatible; ExampleBot/1.2)")
    page.keyboard.press("Escape")
    expect(hint).to_have_count(0)
    button("프로그램 필터 · Googlebot").focus()
    expect(hint).to_contain_text("Mozilla/5.0 Googlebot/2.1")
    expect(button("프로그램 필터 · Googlebot")).to_have_attribute("aria-describedby", "visit-user-agent")
    button("프로그램 필터 · Googlebot").blur()
    expect(hint).to_have_count(0)
    client_buttons.first.hover()
    expect(hint).to_contain_text("kakaotalk-scrap/123")
    capture("b158-agent")
    for width in (1220, 880, 520, 420):
        page.mouse.move(30, 50)
        page.set_viewport_size(dict(width=width, height=760))
        page.wait_for_timeout(120)
        assert panel.evaluate("e=>e.scrollWidth <= e.clientWidth+1"), width
        expect(button("프로그램 필터 · 카카오톡 미리보기")).to_be_visible()
        assert table.locator(".program").evaluate_all("buttons=>buttons.every(b=>b.scrollWidth <= b.clientWidth+1)"), width
        if width == 520:
            capture("b157-narrow")
        button("프로그램 필터 · Googlebot").hover()
        expect(hint).to_contain_text("Mozilla/5.0 Googlebot/2.1")
        assert hint.evaluate("""el => {const r=el.getBoundingClientRect();
            return r.left>=0 && r.top>=0 && r.right<=innerWidth && r.bottom<=innerHeight}"""), width
        if width == 420:
            capture("b158-narrow")
    page.set_viewport_size(dict(width=1440, height=960))
    button("프로그램 필터 · Googlebot").click()
    counts(5, 5, 5, 0)
    include(page, button("프로그램 필터 · Googlebot"))
    counts(1, 1, 1, 0)
    expect(hint).to_have_count(0)
    expect(table).not_to_contain_text("User-Agent")
    expect(table).to_contain_text("Googlebot")
    expect(button("조건으로 알림 만들기")).to_be_disabled()
    button("프로그램 필터 해제 · Googlebot").click()
    counts(5, 5, 5, 0)
    expect(button("조건으로 알림 만들기")).to_be_enabled()
    include(page, button("프로그램 필터 · GPTBot"))
    counts(1, 1, 1, 0)
    include(page, button("자동화 추정"))
    counts(5, 5, 5, 0)
    expect(button("프로그램 필터 해제 · GPTBot")).to_have_count(0)
    include(page, button("프로그램 필터 · 카카오톡 미리보기"))
    counts(1, 1, 1, 0)
    label("기록 활동").select_option("public_read")
    expect(panel).to_have_attribute("aria-busy", "false")
    expect(button("프로그램 필터 해제 · 카카오톡 미리보기")).to_be_visible()
    label("기록 접속 유형").select_option("no_bots")
    expect(button("프로그램 필터 해제 · 카카오톡 미리보기")).to_have_count(0)
    counts(1, 1, 1, 0)
    expect(table).to_contain_text("네트워크 실험")
    expect(table).not_to_contain_text("자동화 추정")
    button("브라우저").hover()
    expect(hint).to_contain_text("Mozilla/5.0 Chrome/135.0 Safari/537.36")
    button("필터 초기화").click()
    expect(hint).to_have_count(0)
    # A long, untrusted header must wrap and remain literal, including markup.
    odd = 'OddApp/1.0 <img id="ua-untrusted" src=x> & ' + "a" * 1800
    with urlopen(Request(base + "/blog/post/", headers={"User-Agent": odd})) as response:
        assert response.status == 200
    label("기록 접속 유형").select_option("other")
    counts(1, 1, 1, 0)
    page.set_viewport_size(dict(width=420, height=730))
    button("기타").hover()
    expect(hint).to_contain_text(odd)
    expect(hint.locator("img")).to_have_count(0)
    assert hint.evaluate("""el => {const r=el.getBoundingClientRect();return r.left>=0 && r.top>=0 &&
        r.right<=innerWidth && r.bottom<=innerHeight && el.scrollWidth<=el.clientWidth+1}""")
    hint.hover()
    hint.evaluate("el=>el.scrollTop=el.scrollHeight")
    expect(hint).to_be_visible()
    page.mouse.move(2, 2)  # Outside even a full-width tooltip.
    expect(hint).to_have_count(0)
    # B159. Exercise two real URLs on the same host and a separate subdomain.
    page.set_viewport_size(dict(width=1300, height=870))
    for source in ("https://news.search.example/test", "http://search.example:8080/path?id=42"):
        with urlopen(Request(base + "/blog/post/", headers={"Referer": source})) as result:
            assert result.status == 200
    button("필터 초기화").click()
    expect(address).to_have_count(2)
    expect(address.first).to_have_text("search.example")
    address.first.focus()
    expect(tooltip).to_contain_text("http://search.example:8080/path?id=42")
    address.first.click()
    assert page.evaluate("window.siteClicks.splice(0)") == ["https://www.google.com/search?q=search.example%2Fpath"]
    include(page, address.first)
    counts(2, 2, 2, 0)
    expect(tooltip).to_have_count(0)
    expect(table).not_to_contain_text("news.search.example")
    expect(table).not_to_contain_text("8080")
    expect(panel.get_by_role("button", name="유입 · search.example")).to_be_visible()
    address.last.hover()
    expect(tooltip).to_contain_text("q=sqlite&token=***")
    capture("b159-filter")
    button("필터 초기화").click()
    button("유입 경로").click()
    expect(address).to_have_count(1)
    expect(button("Google 검색 · news.search.example")).to_be_visible()
    address.hover()
    expect(tooltip).to_contain_text("최근 방문의 Referer")
    expect(tooltip).to_contain_text("http://search.example:8080/path?id=42")
    address.click()
    assert page.evaluate("window.siteClicks.splice(0)") == ["https://www.google.com/search?q=search.example%2Fpath"]
    include(page, address)
    counts(2, 2, 2, 0)
    expect(tooltip).to_have_count(0)
    assert not (root / "data/notifications.json").exists()
    assert not errors, errors


def check(innk, themes, binary=BINARY, screenshots=None):
    with test_workspace() as folder, sync_playwright() as pw:
        seed(folder, binary=binary)
        web, admin = port(), port()
        while web == admin:
            admin = port()
        root, base = configure(folder, web, admin, themes)
        proc = subprocess.Popen([innk, "serve"], cwd=root, creationflags=subprocess.CREATE_NO_WINDOW)
        try:
            for _ in range(100):
                assert proc.poll() is None, "innk exited"
                try:
                    with urlopen(Request(base + "/", method="HEAD"), timeout=1):
                        break
                except OSError:
                    time.sleep(0.1)
            else:
                raise AssertionError("cannot load fixture")
            with editor(pw, folder) as ui:
                browser = pw.chromium.launch(channel="chrome", headless=True)
                try:
                    # Use a normal browser hint here. A separate request exercises bot classification.
                    tab = browser.new_page(user_agent="Mozilla/5.0 Chrome/135.0 Safari/537.36")
                    exercise(ui, tab, root, base, screenshots)
                finally:
                    browser.close()
        finally:
            proc.terminate()
            proc.wait(timeout=8)
    print("B152/B153/B154/B156/B157/B158/B159 OK", binary)


if __name__ == "__main__":
    check(*(Path(arg).resolve() for arg in sys.argv[1:]))
