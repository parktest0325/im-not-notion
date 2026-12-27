"""B195. Use the Windows editor's real timer and client file, with no external sites."""
import json
from pathlib import Path
import re
import sys

from windows_editor import BINARY, editor, expect, seed, sync_playwright, test_workspace


def open_interval(ui, seconds):
    status = ui.page.locator(".statusbar .saved")
    expect(status).to_have_attribute("title", re.compile(fr"자동저장 설정 \({seconds}초\)"))
    status.click()
    dialog = ui.page.get_by_role("dialog", name="자동저장 설정")
    field = dialog.get_by_label("저장 간격", exact=True)
    expect(field).to_be_focused()
    expect(field).to_have_value(str(seconds))
    return dialog, field


def main(binary=BINARY, output=None):
    with test_workspace() as folder, sync_playwright() as pw:
        seed(folder, binary=binary)
        client = folder / "INN.local.client.json"
        server = folder / "innk/config.toml"
        config = server.read_bytes()
        post = folder / "innk/content/entry.md"
        policy = folder / "innk/content/notes/_index.md"
        private = "---\nvisibility: private\n---\n"
        policy.write_bytes(private.encode())
        with editor(pw, folder) as ui:
            ui.connected("innk")
            page = ui.page
            page.set_viewport_size(dict(width=1100, height=760))
            page.emulate_media(color_scheme="dark")
            ui.item("entry.md").click()
            status = page.locator(".statusbar .saved")
            expect(status).to_contain_text("저장됨")
            original = json.loads(client.read_bytes())
            assert "autosave_seconds" not in original
            dialog, field = open_interval(ui, 5)
            apply = dialog.get_by_role("button", name="적용")
            for invalid in ["", "0", "-1", "1.5", "3601"]:
                field.fill(invalid)
                expect(apply).to_be_disabled()
                expect(dialog.get_by_role("alert")).to_be_visible()
            field.fill("35")
            field.press("Escape")
            expect(dialog).to_have_count(0)
            assert json.loads(client.read_bytes()) == original
            dialog, field = open_interval(ui, 5)
            field.fill("1")
            if output:
                output.mkdir(parents=True, exist_ok=True)
                dialog.screenshot(path=output / "auto-save.png", animations="disabled")
            field.press("Enter")
            expect(dialog).to_have_count(0)
            assert json.loads(client.read_bytes()) == {**original, "autosave_seconds": 1, "save_on_exit": False}
            assert server.read_bytes() == config
            # A dirty document uses the new schedule immediately, including a
            # longer delay. A second timer must not survive the change.
            preview = page.locator(".preview-body")
            code = page.locator(".cm-content")
            preview.press("Enter")
            expect(code).to_be_focused()
            dialog, field = open_interval(ui, 1)
            field.fill("60")
            apply.click()
            expect(code).to_be_focused()
            code.press("Control+End")
            page.keyboard.insert_text("autosave-proof")
            expect(status).to_contain_text("변경 사항 있음")
            page.wait_for_timeout(1400)
            assert "autosave-proof" not in post.read_text(encoding="utf8")
            dialog, field = open_interval(ui, 60)
            field.fill("1")
            field.press("Enter")
            expect(status).to_contain_text("저장됨", timeout=3500)
            assert "autosave-proof" in post.read_text(encoding="utf8")
            code.press("Escape")
            expect(preview).to_be_visible()

            # Settings errors leave both the file and current interval intact.
            good = client.read_bytes()
            try:
                client.write_bytes(b"[")
                dialog, field = open_interval(ui, 1)
                field.fill("15")
                apply.click()
                expect(dialog.get_by_role("alert")).to_contain_text("기존 설정")
                ui.button("취소").click()
                assert client.read_bytes() == b"["
            finally:
                client.write_bytes(good)

            ui.item("notes").click()
            expect(ui.selected).to_have_attribute("title", "/notes/_index.md")
            preview.press("Enter")
            code.press("Control+End")
            page.keyboard.insert_text("manual only")
            expect(status).to_contain_text("수동 저장")
            dialog, field = open_interval(ui, 1)
            expect(dialog).to_contain_text("수동으로만")
            field.fill("2")
            apply.click()
            page.wait_for_timeout(2300)
            assert policy.read_text(encoding="utf8") == private
            expect(status).to_contain_text("수동 저장")
            code.press("Escape")
            ui.button("저장 안 함").click()
            ui.choose("Hugo")
            ui.connected("Hugo")
            assert json.loads(client.read_bytes())["autosave_seconds"] == 2
            assert server.read_bytes() == config

        # A fresh WebView profile intentionally has no localStorage preferences.
        with editor(pw, folder, profile=folder / "second-profile") as ui:
            ui.connected("Hugo")
            ui.item("entry.md").click()
            page = ui.page
            page.emulate_media(color_scheme="light")
            page.set_viewport_size(dict(width=350, height=460))
            dialog, field = open_interval(ui, 2)
            expect(ui.button("적용")).to_be_in_viewport()
            assert dialog.locator(".popup-body").evaluate("e => e.scrollWidth <= e.clientWidth + 1")
            if output:
                dialog.screenshot(path=output / "auto-save-narrow.png", animations="disabled")
            dialog.get_by_role("button", name="기본값 5초").click()
            expect(field).to_have_value("5")
            ui.button("적용").click()
            expect(dialog).to_have_count(0)
            assert json.loads(client.read_bytes())["autosave_seconds"] == 5
            assert server.read_bytes() == config
            assert policy.read_text(encoding="utf8") == private
    print("B195 Windows OK - interval change, rollback, real timer, manual-only, reconnect and restart")


if __name__ == "__main__":
    main(*map(Path, sys.argv[1:]))
