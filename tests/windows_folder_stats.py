"""B192. Folder properties show the saved article counts and a live policy preview."""
from pathlib import Path
import sys

from windows_editor import BINARY, editor, expect, seed, sync_playwright, test_workspace


def open_properties(ui, path):
    ui.item(path).click(button="right")
    ui.page.locator(".tree-context-menu").get_by_role("button", name="폴더 속성").click()
    dialog = ui.page.get_by_role("dialog", name="폴더 속성")
    expect(dialog.locator(".folder-summary table")).to_be_visible(timeout=10000)
    return dialog


def check(dialog, folders, files, raw, applied=None):
    panel = dialog.locator(".folder-summary")
    expect(panel.locator(".totals strong")).to_have_text([str(folders), str(files)])
    expect(panel.locator("tbody tr").first.locator("td")).to_have_text(list(map(str, raw)))
    assert files == sum(raw)
    if applied is None:
        expect(panel.locator(".applied")).to_have_count(0)
    else:
        expect(panel.locator(".applied td")).to_have_text(list(map(str, applied)))
        assert files == sum(applied)
    assert panel.evaluate("e => e.scrollWidth <= e.clientWidth + 1")


def main(binary=BINARY, output=None):
    with test_workspace() as folder, sync_playwright() as pw:
        seed(folder, binary=binary)
        content = folder / "innk/content"
        target = content / "_memo"
        for path in ("_internal/old", "tips", "empty", "work.assets", ".cache", "tips/images"):
            (target / path).mkdir(parents=True, exist_ok=True)
        (target / "tips/images/photo.jpg").write_bytes(b"placeholder")
        for path, visibility in (
            ("_index", "public"), ("hello", "public"), ("work", "private"), ("ideas", "draft"),
            ("_internal/_index", "private"), ("_internal/secret", "public"),
            ("_internal/old/_index", "draft"), ("_internal/old/early", "private"),
            ("tips/index", "public"), ("work.assets/other", "public"),
            ("_skip", "draft"), (".cache/no", "public"),
        ):
            (target / (path + ".md")).write_text(
                f"---\nvisibility: {visibility}\n---\n", encoding="utf8")
        hugo = folder / "hugo/content/notes"
        (hugo / "_index.md").write_bytes(b"---\ndraft: true\n---\nPage\n")
        (hugo / "one.md").write_bytes(b"+++\ndraft = true\n+++\nArticle\n")
        (hugo / "two.md").write_bytes(b"Plain page")
        original = {p: p.read_bytes() for p in target.rglob("*") if p.is_file()}
        with editor(pw, folder) as ui:
            ui.connected("innk")
            page = ui.page
            page.set_viewport_size(dict(width=1260, height=820))
            dialog = open_properties(ui, "_memo")
            check(dialog, 4, 6, [3, 2, 1], [2, 2, 2])
            toggle = dialog.get_by_role("checkbox", name="하위 포함")
            expect(toggle).to_be_checked()
            toggle.uncheck()
            check(dialog, 3, 3, [1, 1, 1])
            toggle.check()
            dialog.get_by_role("button", name="비공개", exact=True).click()
            check(dialog, 4, 6, [3, 2, 1], [0, 4, 2])
            if output:
                output.mkdir(parents=True, exist_ok=True)
                for theme in ("dark", "light"):
                    page.emulate_media(color_scheme=theme)
                    dialog.screenshot(path=output / f"folder-counts-{theme}.png", animations="disabled")
            dialog.get_by_role("button", name="초안", exact=True).click()
            check(dialog, 4, 6, [3, 2, 1], [0, 0, 6])
            dialog.get_by_role("button", name="취소").click()
            assert all(p.read_bytes() == data for p, data in original.items())
            # A new snapshot on reopen, independent of the revision of _index.md.
            (target / "broken.md").write_bytes(b"---\nvisibility: typo\n---\n")
            dialog = open_properties(ui, "_memo")
            check(dialog, 4, 7, [3, 2, 1, 1], [2, 2, 2, 1])
            expect(dialog.locator(".folder-summary")).to_contain_text("확인 불가")
            page.set_viewport_size(dict(width=375, height=540))
            check(dialog, 4, 7, [3, 2, 1, 1], [2, 2, 2, 1])
            expect(dialog.get_by_role("button", name="저장", exact=True)).to_be_in_viewport()
            dialog.get_by_role("button", name="취소").click()
            page.set_viewport_size(dict(width=1260, height=820))
            ui.item("_memo").click()
            dialog = open_properties(ui, "_memo/empty")
            check(dialog, 0, 0, [0, 0, 0])
            dialog.get_by_role("button", name="취소").click()
            ui.choose("Hugo")
            ui.connected("Hugo")
            dialog = open_properties(ui, "notes")
            check(dialog, 0, 2, [1, 1])
            dialog.get_by_role("checkbox", name="초안").uncheck()
            check(dialog, 0, 2, [1, 1])
            dialog.get_by_role("button", name="취소").click()
            # Counts still work if the folder's own source requires the raw editor.
            (hugo / "_index.md").write_bytes(b"+++\ndraft = false\n+++\nPage")
            dialog = open_properties(ui, "notes")
            check(dialog, 0, 2, [1, 1])
            expect(dialog.get_by_role("button", name="원문 열기")).to_be_visible()
            dialog.get_by_role("button", name="취소").click()
    print("B192 Windows OK - folder totals, direct children, preview, unknown, empty, narrow, Hugo")


if __name__ == "__main__":
    main(*map(Path, sys.argv[1:]))
