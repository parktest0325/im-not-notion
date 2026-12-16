"""B69/B79. Check the real INN editor against local, SFTP and optional live innk rendering."""
import argparse
import contextlib
import http.client
import html
import json
import shutil
import socket
import subprocess
import time
import tomllib
from pathlib import Path
from urllib.parse import urlencode

from playwright.sync_api import expect, sync_playwright

from loopback_sftp import fixture
from windows_editor import editor, seed, test_workspace

SOURCE = ("---\r\nid: 5ed94156-a9d1-40a9-8a0c-0432425404c1\r\ntitle: VisibilityNeedle\r\n"
          "date: 2026-12-10\r\nvisibility: public # keep\r\n---\r\nLocalFixtureBody\r\n")


@contextlib.contextmanager
def live(root, repo):
    if not repo:
        yield None
        return
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    shutil.copytree(repo / "themes/default", root / "themes/default")
    preview = tomllib.loads((repo / "docs/preview.toml").read_text(encoding="utf8"))
    (root / "config.toml").write_text(
        f'listen="127.0.0.1:{port}"\nbase_url="http://127.0.0.1:{port}"\n'
        'content_dir="published"\nsite_title="INN QA"\ntheme="default"\nhot_reload=true\n'
        'post_password_hash=' + json.dumps(preview["post_password_hash"]) + '\n', encoding="utf8")
    with subprocess.Popen([repo / "target/release/innk.exe", "serve", "--config", "config.toml"],
                          cwd=root, creationflags=subprocess.CREATE_NO_WINDOW) as process:
        try:
            for _ in range(100):
                if process.poll() is not None:
                    raise RuntimeError("innk exited during startup")
                try:
                    with socket.create_connection(("127.0.0.1", port), timeout=0.5):
                        break
                except OSError:
                    time.sleep(0.1)
            yield port
        finally:
            process.terminate()
            process.wait(timeout=10)


def rendered(port, hidden, protected, draft=False):
    if not port:
        return

    def request(path, password=None, status=200):
        conn = http.client.HTTPConnection("127.0.0.1", port, timeout=8)
        try:
            if password is None:
                conn.request("GET", path)
            else:
                conn.request("POST", path, urlencode({"password": password}),
                             {"Content-Type": "application/x-www-form-urlencoded"})
            reply = conn.getresponse()
            assert reply.status == status, (path, reply.status)
            text = reply.read().decode("utf8")
            assert "$argon2" not in text
            return html.unescape(text)
        finally:
            conn.close()

    url = "/blog/sample/"
    for _ in range(50):
        if draft or (("VisibilityNeedle" in request("/blog/")) != hidden
                and ("LocalFixtureBody" in request(url)) != protected):
            break
        time.sleep(0.1)
    for path in ("/blog/", "/blog/?q=VisibilityNeedle", "/rss.xml", "/sitemap.xml"):
        listing = request(path)
        listed = not hidden and not (protected and path == "/sitemap.xml")
        assert (url in listing) == listed, (path, hidden)
        if hidden or protected:
            assert "LocalFixtureBody" not in listing
    if draft:
        for body in (request(url, status=404), request(url, "P@ssw0rd", 404)):
            assert "VisibilityNeedle" not in body and "LocalFixtureBody" not in body
        return
    assert ("LocalFixtureBody" in request(url)) != protected
    if protected:
        assert "LocalFixtureBody" not in request(url, "bad", 403)
        assert "LocalFixtureBody" in request(url, "P@ssw0rd")
        assert "LocalFixtureBody" not in request(url)


def visibility(ui, current, next_state):
    # B80. A direct choice makes each transition exactly one save.
    trigger = ui.button("공개 범위 · " + current)
    trigger.click()
    assert trigger.evaluate("b => getComputedStyle(b, '::after').content") == "none"
    group = ui.page.get_by_role("group", name="공개 범위 선택")
    expect(group.get_by_role("button")).to_have_count(3)
    expect(group.get_by_role("button", name=current)).to_have_attribute("aria-pressed", "true")
    group.get_by_role("button", name=next_state, exact=True).click()
    expect(group).to_have_count(0)
    expect(ui.button("공개 범위 · " + next_state)).to_be_enabled()


def exercise(ui, file, port, protected):
    row = ui.item("sample.md")
    expect(row).not_to_contain_text("숨김")
    expect(row.locator(".protected")).to_have_count(1 if protected else 0)
    row.click()
    before = file.read_bytes()
    rendered(port, False, protected)
    visibility(ui, "공개", "숨김")
    expect(row).to_contain_text("숨김")
    expect(ui.button("공개 범위 · 숨김")).to_be_enabled()
    assert file.read_bytes() == before.replace(b"public #", b'"private" #')
    rendered(port, True, protected)
    visibility(ui, "숨김", "초안")
    expect(row).to_contain_text("초안")
    assert file.read_bytes() == before.replace(b"public #", b'"draft" #')
    if port:
        rendered(port, True, protected, draft=True)
    visibility(ui, "초안", "숨김")
    assert file.read_bytes() == before.replace(b"public #", b'"private" #')
    ui.button("목록 새로고침").click()
    expect(row.locator(".protected")).to_have_count(1 if protected else 0)
    expect(row).to_contain_text("숨김")
    ui.button("검색 보기").click()
    box = ui.field("본문 검색")
    box.fill("LocalFixtureBody")
    box.press("Enter")
    expect(ui.page.locator(".result-file")).to_contain_text("숨김")
    expect(ui.page.locator(".result-file .protection")).to_have_count(1 if protected else 0)
    ui.button("검색 닫기").click()
    ui.page.locator(".preview-body").get_by_text("LocalFixtureBody").dblclick()
    code = ui.page.locator(".cm-content")
    expect(code).to_contain_text('"private"')
    visibility(ui, "숨김", "공개")
    expect(code).to_contain_text('"public"')
    expect(row).not_to_contain_text("숨김")
    assert file.read_bytes() == before.replace(b"public #", b'"public" #')
    rendered(port, False, protected)
    code.press("Escape")
    ui.item("draft.md").click()
    expect(ui.item("draft.md")).to_contain_text("초안")
    expect(ui.button("공개 범위 · 초안")).to_be_enabled()
    ui.button("글 속성").click()
    ui.page.get_by_role("combobox", name="공개 범위").select_option("private")
    expect(ui.item("draft.md")).to_contain_text("숨김", timeout=8500)
    expect(ui.button("공개 범위 · 숨김")).to_be_enabled()
    ui.button("글 속성").click()
    ui.page.locator(".cm-content").press("Escape")


def password_dialog(ui, action, *, cancel_first=False):
    dialog = ui.page.get_by_role("dialog", name=action, exact=True)
    first = dialog.get_by_label("개별 비밀번호", exact=True)
    last = dialog.get_by_label("비밀번호 확인", exact=True)
    expect(first).to_have_attribute("type", "password")
    expect(last).to_have_attribute("type", "password")
    expect(first).to_have_value("")
    expect(last).to_have_value("")
    expect(first).to_be_focused()
    if cancel_first:
        last.press("Enter")
        expect(dialog.get_by_role("alert")).to_contain_text("입력하세요")
        first.fill("P@ssw0rd")
        last.fill("different")
        last.press("Enter")
        expect(dialog.get_by_role("alert")).to_contain_text("일치하지")
        last.press("Escape")
    else:
        first.fill("P@ssw0rd")
        last.fill("P@ssw0rd")
        last.press("Enter")
    expect(dialog).to_have_count(0, timeout=11000)


def expect_lock(ui, kind=None):
    button = ui.button("비밀번호 보호 해제" if kind else "비밀번호 보호")
    expect(button).to_have_attribute("aria-pressed", "true" if kind else "false")
    if kind:
        expect(button).to_have_attribute("data-hint", kind + " 비밀번호 사용 중")
    return button


def unlock_individual(ui, file):
    before = file.read_bytes()
    dialog = ui.page.get_by_role("dialog", name="개별 비밀번호 보호 해제")
    expect_lock(ui, "개별").click()
    dialog.get_by_role("button", name="취소").click()
    assert file.read_bytes() == before
    expect_lock(ui, "개별").click()
    dialog.get_by_role("button", name="보호 해제", exact=True).click()
    expect_lock(ui)
    assert b"password_hash:" not in file.read_bytes()


def shared_protection(ui, file, port):
    # B79. Cover one-click shared passwords in preview, the editor and drafts.
    draft = file.with_name("locked-draft.md")
    ui.item("locked-draft.md").click()
    expect(ui.button("공개 범위 · 초안")).to_be_enabled()
    expect_lock(ui).click()
    expect_lock(ui, "공통")
    expect(ui.item("locked-draft.md")).to_contain_text("보호")
    expect(ui.item("locked-draft.md")).to_contain_text("초안")
    assert b"visibility: draft" in draft.read_bytes() and b"protected: true" in draft.read_bytes()
    ui.button("공개 범위 · 초안").click()
    ui.page.keyboard.press("ArrowUp")
    ui.page.keyboard.press("Escape")
    expect(ui.page.get_by_role("group", name="공개 범위 선택")).to_have_count(0)
    assert b"visibility: draft" in draft.read_bytes()
    expect(ui.button("공개 범위 · 초안")).to_be_enabled()
    ui.item("sample.md").click()
    before = file.read_bytes()
    expect_lock(ui, "공통").click()
    expect_lock(ui)
    assert file.read_bytes() == before.replace(b"protected: true", b"protected: false")
    rendered(port, False, False)
    ui.page.locator(".preview-body").get_by_text("LocalFixtureBody").dblclick()
    code = ui.page.locator(".cm-content")
    expect_lock(ui).click()
    expect_lock(ui, "공통")
    expect(code).to_contain_text("protected: true")
    code.press("Control+z")
    expect(code).to_contain_text("protected: true")
    assert file.read_bytes() == before
    rendered(port, False, True)
    visibility(ui, "공개", "숨김")
    expect(ui.button("공개 범위 · 숨김")).to_be_enabled()
    expect_lock(ui, "공통")
    rendered(port, True, True)
    row = ui.item("sample.md")
    for mode in ("light", "dark"):
        ui.page.emulate_media(color_scheme=mode)
        expect(ui.page.locator("html")).to_have_css("color-scheme", mode)
        expect(row).to_contain_text("보호")
        expect(row).to_contain_text("숨김")
        colors = row.locator(".publication").evaluate_all("els => els.map(e => getComputedStyle(e).color)")
        assert len(set(colors)) == 2
    ui.button("글 속성").click()
    ui.button("개별 비밀번호 설정").click()
    password_dialog(ui, "개별 비밀번호 설정")
    expect_lock(ui, "개별")
    first = file.read_bytes()
    assert b"protected: true" in first and b"$argon2id$" in first and b"P@ssw0rd" not in first
    ui.button("개별 비밀번호 변경").click()
    password_dialog(ui, "개별 비밀번호 변경")
    assert file.read_bytes() != first
    ui.button("글 속성").click()
    unlock_individual(ui, file)
    assert b"protected: false" in file.read_bytes()
    expect(ui.button("공개 범위 · 숨김")).to_be_enabled()
    rendered(port, True, False)
    code.press("Escape")


def typing_during_lock(ui, file):
    # B79/B80. Deliver the save response only after editing the body of this real CodeMirror document.
    page = ui.page
    ui.item(file.name).click()
    page.locator(".preview-body").get_by_text("TypeDuringLock").dblclick()
    code = page.locator(".cm-content")
    page.evaluate("""() => {
        const original = window.fetch.bind(window);
        window.fetch = async (resource, init) => {
            const url = new URL(resource instanceof Request ? resource.url : resource, location.href);
            if (url.hostname !== 'ipc.localhost' || url.pathname !== '/workspace_save')
                return original(resource, init);
            window.fetch = original;
            const response = await original(resource, init);
            await new Promise(resolve => { window.finishLock = resolve; });
            return response;
        };
    }""")
    expect_lock(ui).click()
    page.wait_for_function("typeof window.finishLock === 'function'")
    code.press("Control+End")
    page.keyboard.insert_text("본문 추가")
    page.evaluate("window.finishLock()")
    expect_lock(ui, "공통")
    expect(code).to_contain_text("protected: true")
    expect(code).to_contain_text("본문 추가")
    expect(page.locator(".save-warning")).to_have_count(0)
    expect(page.locator(".statusbar")).to_contain_text("저장됨", timeout=9000)
    saved = file.read_bytes()
    assert b"protected: true\r\n" in saved and saved.endswith("본문 추가".encode())
    code.press("Escape")


def remote_protection(ui, file, local, port):
    # B79. No shared password on this SFTP workspace. Verify the resulting file with real innk.
    ui.item("sample.md").click()
    before = file.read_bytes()
    expect_lock(ui).click()
    password_dialog(ui, "개별 비밀번호 설정", cancel_first=True)
    assert file.read_bytes() == before
    expect_lock(ui).click()
    password_dialog(ui, "개별 비밀번호 설정")
    expect(ui.item("sample.md")).to_contain_text("보호")
    ui.button("목록 새로고침").click()
    expect(ui.item("sample.md")).to_contain_text("보호")
    saved = file.read_bytes()
    assert b'password_hash: "$argon2id$' in saved and b"P@ssw0rd" not in saved
    if port:
        local.write_bytes(saved)
        rendered(port, False, True)
    unlock_individual(ui, file)
    assert file.read_bytes() == before
    expect_lock(ui).click()
    password_dialog(ui, "개별 비밀번호 설정")
    external = file.read_bytes() + b"New author edit\r\n"
    file.write_bytes(external)
    expect_lock(ui, "개별").click()
    ui.button("보호 해제").click()
    expect(ui.button("파일 다시 읽기")).to_be_visible()
    expect_lock(ui, "개별")
    ui.page.wait_for_timeout(5300)
    assert file.read_bytes() == external
    expect_lock(ui, "개별")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--innk", type=Path, help="innk checkout with target/release/innk.exe")
    repo = parser.parse_args().innk
    with test_workspace() as folder:
        seed(folder)
        root = folder / "innk"
        (root / "published").mkdir()
        (root / "config.toml").write_text('content_dir="published"\nbase_url="https://innk.example/"')
        local = root / "published/sample.md"
        remote = folder / "remote/site/content/sample.md"
        for file in (local, remote):
            file.write_bytes(SOURCE.encode())
            file.with_name("draft.md").write_bytes(SOURCE.replace("public", "draft").replace(
                "VisibilityNeedle", "Draft").replace("5ed94156", "1ed94156").replace(
                "LocalFixtureBody", "NotYetPublished").encode())
        local.with_name("locked-draft.md").write_bytes(local.with_name("draft.md").read_bytes().replace(
            b"1ed94156", b"2ed94156"))
        concurrent = local.with_name("concurrent.md")
        concurrent.write_bytes(local.with_name("locked-draft.md").read_bytes().replace(
            b"2ed94156", b"3ed94156").replace(b"NotYetPublished", b"TypeDuringLock"))
        with fixture(folder / "remote") as ssh, sync_playwright() as pw:
            with live(root, repo) as port, editor(pw, folder) as ui:
                ui.connected("innk")
                exercise(ui, local, port, False)
                if repo:
                    local.write_bytes(SOURCE.replace("date: ", "protected: true\r\ndate: ").encode())
                    ui.item("sample.md").click()
                    expect(ui.page.locator(".preview-body")).to_contain_text("protected: true")
                    local.with_name("draft.md").write_bytes(local.with_name("draft.md").read_bytes().replace(
                        b'"private"', b'"draft"'))
                    ui.button("목록 새로고침").click()
                    exercise(ui, local, port, True)
                    shared_protection(ui, local, port)
                    typing_during_lock(ui, concurrent)
                ui.register("개발 서버", ssh)
                exercise(ui, remote, None, False)
                remote_protection(ui, remote, local, port)
        print("B69/B79/B80 OK - shared and individual passwords, stale revisions, local and SFTP state, search, revision, drafts, properties" +
              (", live GET / POST / search / RSS / sitemap" if repo else ""))


if __name__ == "__main__":
    main()
