"""B182/B183. Drive the actual editor and Git for Windows with a disposable loopback SSH host."""
import argparse
from contextlib import contextmanager
import os
from pathlib import Path
import shutil
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

from playwright.sync_api import expect, sync_playwright
from windows_archives import add, edit, save
from windows_editor import BINARY, editor, seed, test_workspace
from windows_local_plugins import install
from windows_wayback import close_result


@contextmanager
def loopback():
    from git_fixture import key, seed as seed_git, server

    with TemporaryDirectory(prefix="inn-git-") as tmp:
        root = Path(tmp).resolve()
        work = seed_git(root)
        public = key(root)
        home = root / "home"
        ssh = home / ".ssh"
        ssh.mkdir(parents=True)
        shutil.copy2(root / "archive_ed25519", ssh / "id_ed25519")
        with server(root, public) as (url, known, attempts):
            (ssh / "known_hosts").write_text(known + "\n", encoding="ascii")
            # Git for Windows reads this fixture's SSH key and isolated known_hosts.
            with patch.dict(os.environ, HOME=str(home)):
                yield root / "vault.git", work, url, attempts


def exercise(ui, vault, work, url, attempts):
    from git_fixture import git

    page = ui.page

    def dialog(title):
        return page.get_by_role("dialog", name=title, exact=True)

    def pick(title, index):
        box = dialog(title)
        box.get_by_role("radio").nth(index).check()
        box.get_by_role("button", name="제출", exact=True).click()
        expect(box).to_have_count(0)

    ui.button("플러그인").click()
    install(ui, "wayback")
    ui.button("Git 보관 설정").click()
    target = dialog("보관 저장소 SSH 주소")
    target.get_by_role("textbox").fill(url + "vault.git")
    target.get_by_role("button", name="제출", exact=True).click()
    close_result(ui, url + "vault.git")
    assert not attempts

    ui.button("Git 저장소 보관").click()
    page.locator("#repository").fill(url + "source.git")
    page.locator("#folder").fill("tools/editor")
    page.locator("#title").fill("코드 보관")
    ui.button("실행").click()
    confirm = dialog("Git 저장소 보관").filter(has_text=url + "vault.git")
    expect(confirm).to_be_visible()
    assert not attempts
    confirm.get_by_role("button", name="확인").click()
    close_result(ui, "tools/editor")
    assert git(vault, "show", "main:tools/editor/story") == "start"

    (work / "story").write_text("next\n", encoding="utf8")
    git(work, "commit", "-am", "next")
    git(work, "push", "../source.git", "main")
    ui.button("Git 보관 관리").click()
    pick("Git 보관 관리", 1)
    pick("코드 보관", 0)
    close_result(ui, "tools/editor")
    assert git(vault, "show", "main:tools/editor/story") == "next"

    ui.button("Git 보관 관리").click()
    pick("Git 보관 관리", 0)
    close_result(ui, "변경 없음")
    assert attempts.count(("git-receive-pack", "/vault.git")) == 2
    ui.button("플러그인 탭 닫기").click()
    ui.button("아카이브").click()
    ui.item("archive/git").click()
    ui.item("archive/git/코드-보관.md").click()
    expect(page.locator(".preview-body")).to_contain_text("tools/editor")
    expect(page.locator(".preview-body")).not_to_contain_text("git@")
    print("B182 Windows OK - explicit push, refresh, unchanged, and the corresponding explorer note")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, default=BINARY)
    parser.add_argument("--plugins", type=Path, default=Path(__file__).resolve().parents[2] / "im-not-notion-plugins")
    args = parser.parse_args()
    sys.path.insert(0, str(args.plugins.resolve() / "tests"))
    with loopback() as data, test_workspace() as folder, sync_playwright() as pw:
        seed(folder, binary=args.binary)
        shutil.copytree(args.plugins / "wayback", folder / "plugins/wayback",
                        ignore=shutil.ignore_patterns(".*", "__pycache__"))
        with editor(pw, folder) as ui:
            ui.connected("innk")
            edit(ui, "innk")
            add(ui, 1, "archive", "아카이브")
            save(ui, "innk")
            exercise(ui, *data)


if __name__ == "__main__":
    main()
