"""B70. Start an isolated preview and use the actual two sidebar controls."""
import argparse
from pathlib import Path
import shutil
import sys
import zipfile

from playwright.sync_api import expect, sync_playwright

from windows_editor import BINARY, editor, test_workspace


def restart(ui, label):
    control = ui.button(label + " 재시작")
    expect(control).to_be_enabled()
    control.click()
    confirm = ui.page.get_by_role("dialog", name=label + " 재시작", exact=True)
    expect(confirm.get_by_role("button", name="취소")).to_be_focused()
    confirm.get_by_role("button", name="재시작", exact=True).click()
    expect(ui.page.get_by_text(label + " 서버가 실행 중입니다.", exact=True)).to_be_visible(timeout=60000)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("innk", type=Path)
    repo = parser.parse_args().innk.resolve()
    sys.path.insert(0, str(repo))
    from tools.local_preview.check import ARCHIVE, configure, run, fetch

    with test_workspace() as folder:
        with zipfile.ZipFile(ARCHIVE) as archive:
            archive.extractall(folder)
        shutil.copy2(BINARY, folder / "INN.local.exe")
        shutil.copy2(repo / "tools/local_preview/template/servers.ps1", folder / "servers.ps1")
        hugo, innk, _ = configure(folder)
        try:
            run(folder, "Servers")
            paths = [folder / f"run/{name}.pid" for name in ("innk", "hugo")]
            with sync_playwright() as pw, editor(pw, folder) as ui:
                original = ui.menu.inner_text().strip()
                for index, label in enumerate(("innk", "Hugo")):
                    if original != label:
                        ui.choose(label)
                    ui.connected(label)
                    original = label
                    before = [p.read_bytes() for p in paths]
                    restart(ui, label)
                    after = [p.read_bytes() for p in paths]
                    assert before[index] != after[index]
                    assert before[1-index] == after[1-index]
                    for port in (hugo, innk):
                        assert b"<html" in fetch(port, "/")
        finally:
            run(folder, "Stop")
    print("B70 OK - INN restart buttons, launcher validation, PID and HTTP status")


if __name__ == "__main__":
    main()
