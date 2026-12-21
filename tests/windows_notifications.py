"""B151. Exercise INN and a disposable innk with no database or outbound requests.

Run python tests/windows_notifications.py <innk.exe> <themes> [INN.exe] [screenshot directory].
"""
import json
from pathlib import Path
import shutil
import subprocess
import sys
import time
from urllib.request import urlopen

from windows_community import port
from windows_editor import BINARY, editor, expect, seed, sync_playwright, test_workspace


def exercise(ui, root, folder, screenshots=None):
    ui.connected("innk")
    page = ui.page
    errors = []
    page.on("pageerror", lambda e: errors.append(type(e).__name__))
    page.set_viewport_size(dict(width=1410, height=936))
    ui.button("알림 설정").click()
    panel = page.get_by_role("tabpanel", name="알림 설정")
    label = lambda name: panel.get_by_label(name, exact=True)
    button = lambda name: panel.get_by_role("button", name=name, exact=True)
    preview = panel.get_by_test_id("notification-preview")
    dialog = page.get_by_role("dialog")
    saved = root / "data/notifications.json"
    expect(label("봇 토큰")).to_be_visible(timeout=12000)
    expect(label("알림 사용")).not_to_be_checked()
    # B151. The live state must stay visible beside Test and Save.
    hint = panel.locator("#delivery-hint")
    expect(hint).to_contain_text("테스트만 가능")
    expect(label("알림 사용")).to_be_in_viewport()
    expect(button("메시지 양식에 글 제목 삽입")).to_be_disabled()
    assert not saved.exists()
    # B155. Check both the automatic footer and manual insertion in Telegram.
    ip = label("접속 IP 포함")
    place_ip = button("메시지 양식에 접속 IP 삽입")
    expect(ip).not_to_be_checked()
    expect(place_ip).to_be_disabled()
    ip.check()
    expect(preview).to_contain_text("IP 203.0.113.42")
    message = label("메시지 양식")
    message.fill("{{event}} · ")
    place_ip.click()
    expect(message).to_have_value("{{event}} · {{ip}}")
    expect(preview).to_contain_text("보호 글 열람 · 203.0.113.42")
    assert preview.text_content().count("203.0.113.42") == 1
    place = label("접속 지역 포함")
    expect(place).not_to_be_checked()
    expect(button("메시지 양식에 도시 삽입")).to_be_disabled()
    place.check()
    expect(panel.get_by_text("방문 통계가 꺼져 있어", exact=False)).to_be_visible()
    example = "South Korea · Gyeonggi-do · Seongnam"
    expect(preview).to_contain_text("지역 " + example)
    ip.uncheck()
    message.fill("{{event}} · ")
    button("메시지 양식에 도시 삽입").click()
    expect(preview).to_have_text("보호 글 열람 · Seongnam")
    expect(preview).not_to_contain_text("203.0.113.42")
    ip.check()
    message.fill("{{event}} · {{access}}\nIP {{ip}}\n")
    for i, unit in enumerate(["국가", "시·도", "도시"]):
        if i:
            message.press_sequentially(" · ")
        button("메시지 양식에 " + unit + " 삽입").click()
    expect(message).to_have_value("{{event}} · {{access}}\nIP {{ip}}\n{{country}} · {{region}} · {{city}}")
    expect(preview).to_contain_text(example)
    assert preview.text_content().count("Seongnam") == 1
    if screenshots:
        screenshots.mkdir(exist_ok=True, parents=True)
        page.screenshot(path=str(screenshots / "b155-telegram.png"))
    place.uncheck()
    expect(preview).not_to_contain_text("Seongnam")
    ip.uncheck()
    expect(preview).not_to_contain_text("203.0.113.42")
    button("기본 양식").click()
    button("웹훅 채널 추가").click()
    label("채널 이름").fill("글 열람 알림")
    label("글 제목 포함").check()
    # B152. Existing channels open in the common rule editor on current innk.
    expect(label("규칙 1 활동")).to_have_value("protected_read")
    label("또는 규칙 추가").select_option("private_read")
    label("규칙 2 유입").select_option("not_inn")
    label("규칙 2 접속 유형").select_option("no_bots")
    label("규칙 2 경로 시작").fill("/blog/os/")
    label("규칙 2 글 범위").select_option("public")
    expect(button("저장")).to_be_disabled()
    label("규칙 2 글 범위").select_option("any")
    label("미리보기 이벤트").select_option("private_read")
    message = label("메시지 양식")
    message.fill("읽음: 여기에 · {{event}}")
    message.evaluate("e => e.setSelectionRange(4, 7)")
    button("메시지 양식에 글 제목 삽입").click()
    expect(message).to_have_value("읽음: {{title}} · {{event}}")
    label("JSON 양식 선택").select_option("discord")
    expect(preview).to_contain_text("비공개 글 열람")
    sample = json.loads(preview.text_content())
    assert sample["content"] == '읽음: 예시 글 "서버 운영 기록" · 비공개 글 열람'
    assert sample["allowed_mentions"] == {"parse": []}
    label("글 제목 포함").uncheck()
    expect(preview).not_to_contain_text("서버 운영 기록")
    label("웹훅 JSON 본문").fill('{"content": "{{bad}}"}')
    expect(button("저장")).to_be_disabled()
    label("JSON 양식 선택").select_option("slack")
    ip.check()
    expect(preview).to_contain_text("IP 203.0.113.42")
    body = label("웹훅 JSON 본문")
    body.fill('{"event":"{{activity}}"}')
    expect(button("저장")).to_be_disabled()
    body.fill('{"message":"{{message}}","ip":""}')
    body.evaluate("e => e.setSelectionRange(e.value.length-2, e.value.length-2)")
    button("웹훅 JSON 본문에 접속 IP 삽입").click()
    expect(preview).to_contain_text("203.0.113.42")
    result = json.loads(preview.text_content())
    assert result["ip"] == "203.0.113.42" and result["message"].endswith("비공개 글 열람")
    ip.uncheck()
    expect(preview).not_to_contain_text("203.0.113.42")
    place.check()
    expect(preview).to_contain_text("지역 " + example)
    body.fill('{"where":"{{city}}","activity":"{{activity}}"}')
    expect(preview).to_contain_text("Seongnam")
    assert json.loads(preview.text_content()) == {"where": "Seongnam", "activity": "private_read"}
    ip.check()
    expect(button("저장")).to_be_disabled()
    label("JSON 양식 선택").select_option("slack")
    label("웹훅 주소").fill("https://127.0.0.1/invalid")
    button("저장").click()
    expect(panel.get_by_role("alert")).to_contain_text("HTTPS")
    assert not saved.exists()
    destination = "https://hooks.example.org/test-only"
    token = "not-a-real-secret"
    label("웹훅 주소").fill(destination)
    label("Bearer 인증 사용").check()
    label("Bearer 토큰").fill(token)
    button("테스트 전송").click()
    expect(dialog.get_by_role("button", name="예시 전송")).to_be_visible()
    ui.button("취소").click()
    assert not saved.exists()
    button("저장").click()
    status = panel.get_by_role("status")
    expect(status).to_contain_text("끈 상태로 저장")
    expect(hint).to_contain_text("테스트만 가능")
    expect(label("웹훅 주소")).to_have_value("")
    expect(label("Bearer 토큰")).to_have_value("")
    button("알림 새로고침").click()
    expect(status).to_have_count(0)
    expect(label("채널 이름")).to_have_value("글 열람 알림")
    expect(place).to_be_checked()
    expect(preview).to_contain_text("지역 " + example)
    expect(ip).to_be_checked()
    expect(preview).to_contain_text("IP 203.0.113.42")
    assert destination not in panel.inner_html() and token not in panel.inner_html()
    label("알림 사용").check()
    expect(hint).to_contain_text("아직 꺼져")
    expect(panel.locator(".toggle")).to_contain_text("켜기 · 저장 필요")
    assert json.loads(saved.read_text(encoding="utf8"))["channels"][0]["enabled"] is False
    page.keyboard.press("Control+s")
    expect(status).to_contain_text("서버에 적용")
    expect(hint).to_contain_text("조건에 맞는 새 방문")
    label("채널 이름").fill("수정 중")
    expect(hint).to_contain_text("기존 설정")
    label("채널 이름").fill("글 열람 알림")
    channel, = json.loads(saved.read_text(encoding="utf8"))["channels"]
    assert channel["target"]["url"] == destination and channel["target"]["bearer"] == token
    assert channel["enabled"] and channel["include_title"] is False and channel["include_ip"] is True
    assert channel["include_location"] is True
    assert not channel.get("events")
    assert [item["when"] for item in channel["rules"]] == ["protected_read", "private_read"]
    assert channel["rules"][1] == dict(when="private_read", scope="any", source="not_inn",
                                       client="no_bots", path="/blog/os/")
    label("알림 사용").uncheck()
    expect(hint).to_contain_text("저장할 때까지 방문 알림이 계속")
    expect(panel.locator(".toggle")).to_contain_text("끄기 · 저장 필요")
    assert json.loads(saved.read_text(encoding="utf8"))["channels"][0]["enabled"] is True
    place.uncheck()
    ip.uncheck()
    button("저장").click()
    expect(status).to_contain_text("끈 상태로 저장")
    channel, = json.loads(saved.read_text(encoding="utf8"))["channels"]
    assert channel["include_ip"] is False and channel["include_location"] is False
    page.set_viewport_size(dict(width=420, height=560))
    panel.locator(".scroll").evaluate("e => e.scrollTop=e.scrollHeight")
    expect(label("알림 사용")).to_be_in_viewport()
    expect(hint).to_be_in_viewport()
    expect(button("저장")).to_be_in_viewport()
    expect(hint).to_contain_text("테스트만 가능")
    assert panel.locator(".scroll").evaluate("e => e.scrollWidth <= e.clientWidth")
    button("알림 채널 삭제").click()
    dialog.get_by_role("button", name="채널 삭제").click()
    expect(status).to_contain_text("채널을 삭제")
    assert json.loads(saved.read_text(encoding="utf8"))["channels"] == []
    assert not list((root / "data").glob(".innk-notify-*.tmp"))
    page.set_viewport_size(dict(width=1100, height=760))
    ui.choose("Hugo")
    ui.connected("Hugo")
    expect(ui.button("알림 설정")).to_have_count(0)
    for path in folder.glob("*.json"):
        text = path.read_text(encoding="utf8")
        assert destination not in text and token not in text
    assert not errors, errors


def check(innk, themes, binary=BINARY, screenshots=None):
    with test_workspace() as folder, sync_playwright() as pw:
        seed(folder, binary=binary)
        root = folder / "innk"
        shutil.copytree(themes / "default", root / "themes/default")
        web, admin = port(), port()
        while web == admin:
            admin = port()
        cfg = root / "config.toml"
        config = (
            f'listen="127.0.0.1:{web}"\nmanagement_port={admin}\nsite_title="INN Test"\n'
            'theme="default"\ncontent_dir="content"\nbase_url="https://innk.example/"\n'
            '[features]\nvisits=false\ncomments=false\nguestbook=false\n'
        )
        cfg.write_text(config, encoding="utf8")
        proc = subprocess.Popen([innk, "serve"], cwd=root, creationflags=subprocess.CREATE_NO_WINDOW)
        try:
            for _ in range(100):
                assert proc.poll() is None, "innk exited"
                try:
                    with urlopen(f"http://127.0.0.1:{web}/", timeout=1):
                        break
                except OSError:
                    time.sleep(0.1)
            else:
                raise AssertionError("cannot load fixture")
            with editor(pw, folder) as ui:
                exercise(ui, root, folder, screenshots)
            assert cfg.read_text(encoding="utf8") == config
        finally:
            proc.terminate()
            proc.wait(timeout=8)
    print("B151/B152/B155 OK", binary)


if __name__ == "__main__":
    check(*(Path(arg).resolve() for arg in sys.argv[1:]))
