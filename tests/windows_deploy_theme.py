"""B72. Deploy and reject a broken theme through the real INN desktop application."""
import argparse
from pathlib import Path
import shutil
import zipfile

from playwright.sync_api import expect, sync_playwright

from windows_editor import BINARY, editor, test_workspace
from windows_local_plugins import install


def exercise(ui, folder, label, name, partial, config):
    engine = label.lower()
    root = folder / engine
    theme = root / "themes" / name
    original = (root / config).read_bytes()
    (theme / "old.txt").write_bytes(b"old")
    ui.connected(label)
    ui.button("플러그인").click()
    install(ui, "deploy-theme")
    ui.button("Deploy Theme").click()
    expect(ui.page.locator("#theme_url")).to_have_value("")
    for key in ("deploy_content", "overwrite_toml", "clean_overrides"):
        option = ui.page.locator("#" + key)
        expect(option).to_have_count(int(engine == "hugo"))
        if engine == "hugo":
            expect(option).not_to_be_checked()
    ui.button("실행").click()
    if engine == "hugo":
        expect(ui.page.get_by_text("Hugo 테마 배포", exact=True)).to_be_visible(timeout=45000)
    body = ui.page.locator(".result-body")
    try:
        expect(body).to_contain_text("themes/" + name, timeout=60000)
    except AssertionError:
        print(ui.page.locator("body").inner_text()[-550:])
        raise
    assert not (theme / "old.txt").exists()
    backups = list((folder / "INN.plugins").glob(engine + "-*/data/deploy-theme/*/themes/*/old.txt"))
    assert len(backups) == 1 and backups[0].read_bytes() == b"old"
    ui.page.locator(".popup-content").filter(has=body).locator(".popup-close").click()
    broken = folder / ("잘못된 테마 " + name)
    shutil.copytree(theme, broken)
    (broken / partial).write_bytes(b"{{ if")
    ui.button("Deploy Theme").click()
    ui.page.locator("#theme_url").fill(str(broken))
    ui.button("실행").click()
    expect(ui.page.get_by_text("테마 검증에 실패했습니다.", exact=False).last).to_be_visible(timeout=45000)
    assert (theme / partial).read_bytes() != b"{{ if"
    assert (root / config).read_bytes() == original
    assert not list(root.glob(".inn-theme-*"))
    ui.button("플러그인 탭 닫기").click()
    print("B72 OK", label, "backup, real engine preflight and rejection")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("innk", type=Path)
    archive = parser.parse_args().innk / "target/inn-local-windows-amd64.zip"
    with test_workspace() as folder:
        with zipfile.ZipFile(archive) as file:
            file.extractall(folder)
        shutil.copy2(BINARY, folder / "INN.local.exe")
        with sync_playwright() as pw, editor(pw, folder) as ui:
            previous = ui.menu.inner_text().strip()
            for label, name, partial, config in [
                ("innk", "default", "post.html", "config.toml"),
                ("Hugo", "im-not-notion-theme", "layouts/partials/head.html", "hugo.toml"),
            ]:
                if previous != label:
                    ui.choose(label)
                exercise(ui, folder, label, name, partial, config)
                previous = label


if __name__ == "__main__":
    main()
