"""B178. Compare WebView2 reading-mode commands with an unconfigured Vim.

python tests/windows_vim_selection.py [path-to-im_not_notion.exe] [screenshot-directory]
"""
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys

from playwright.sync_api import expect, sync_playwright
from windows_editor import BINARY, editor, seed, test_workspace
from windows_vim import ex, capture
from windows_vim_reader import reading

ORIGINAL = ["Aaa111", "Bbb222", "Ccc333", "Ddd444", "Eee555", "Fff666", "Ggg777", "Hhh888"]
CASES = (
    "3y<Down>p", "y3<Down>P", "3yjp", "2y2<Down>p", "4j3y<Up>p", "3yyp", "2yy2p",
    "V2jyp", "4jV2kyP", "v2ly3jp", "lvyjP", "l3y$jP", "yy3jVjp", "vly3jv2lp",
    "l<C-v>2jly3jp", "l<C-v>2jly3jP", "l<C-v>2jly3j2p", "l<C-v>2jlyG$p",
    "l<C-v>2jly3j<C-v>jp", "l<C-v>2jly3j<C-v>2jlP", "l<C-v>2jly3jVjp",
    "l<C-v>2jly3jv2lp", "lvly4j<C-v>2jlp", "lyy3j<C-v>2jlp", "lyy3j<C-v>2jlP",
    "l<C-v>2jld", "l<C-v>2jlI@<Esc>", "l<C-v>2jlA@<Esc>",
    "l<C-v>2jlVy3jp", "lV2jl<C-v>y3jp", "lv2jl<C-v>y3jp",
    "l<C-v>2j2lOly3jp", "l<C-v>2j2lojy3jP", "l<C-v>2j2lx", "l<C-v>2j2lc@<Esc>",
    "l<C-v>2jly3jVj2p", "l<C-v>2jly3jvj2p", "l<C-v>2jly3jv2lP",
    "lv$y2jp", "l<C-v>2j$y3jP", "2y<Down>2jp", "lly<Left>2jp",
    "VjOjy3jp", "3yj4jVjp", "2yj4jVjP", "vly3jvlp", "lvly3jvlP",
    "3y<Right>p", "6y<Right>p", "10ylp", "$y<Right>p", "ywp", "2ywp", "yep", "4y$p", "$yhp",
    "yyG2p", "$vjhy2jp", "v6ly2jp", "v$jy2jp", "v3ld", "vlx", "v2lc@<Esc>", "V2jd", "lV2jx",
    "ljVkc@<Esc>", "VjI@<Esc>", "VjA@<Esc>", "l<C-v>2j2ly4j<C-v>j2p",
    "3j3l<C-v>2k2hd", "3j3l<C-v>2k2hA@<Esc>", "l<C-v>2jd", "<C-v>2jI@<Esc>",
    "3j<C-v>2klA@<Esc>", "3j<C-v>2kld", "3j<C-v>2kly3jp", "3j2l<C-v>2khy3jp",
    "lvy2jVjp", "lvy2jVjP", "yy3jv2lp", "yy3jv2lP", "vly3jvjp", "vly3jvjP",
)
MIXED = ["0ABCD", "1EFGH", "2IJKL", "3uvwx", "한글1234", "\txyz", "abcdefgh", "xyz"]
MIXED_CASES = (
    "l<C-v>2jly3jP", "l<C-v>2jly3jp", "l<C-v>2jly3j2p", "l<C-v>2jlyG$p",
    "l<C-v>2jly3j<C-v>2jlp", "l<C-v>2jly3j<C-v>2jlP", "4j<C-v>2jy4kp",
    "4j<C-v>2jly4kp", "4j<C-v>2j$y4kP", "l<C-v>2jy2j3lP", "3j2l<C-v>2j2ly3kP",
    "3jl<C-v>3j2ld", "3jl<C-v>3j2lI@<Esc>", "3jl<C-v>3j2lA@<Esc>",
    "3jl<C-v>3j2lc@<Esc>", "3jl<C-v>3j2ly3kP",
)
RAGGED = ["a1234", "", "c12", "d", "efghi", "f", "ghijk", "h1234"]
RAGGED_CASES = (
    "3y<Down>p", "V2jyp", "l<C-v>2jly4jp", "l<C-v>2jly4j2P", "l<C-v>2j$y4jP",
    "yyjp", "jyyjp", "jV2jykp", "j<C-v>2jly4jp", "l<C-v>2jlyG$p",
)
HANDOFF = (
    "l<C-v>2jly3jp", "3j3l<C-v>2k2hy2jP", "3j<C-v>2kly3jp", "3j2l<C-v>2khy3jp",
    "3j3lV2khy2jP", "vlly2jP", "3j2lv2khy3jp", "l<C-v>2j$y3jP",
    "l<C-v>2jly3j2p", "3j2l<C-v>2khd",
)


def reference(folder, source, cases):
    # Use Vim itself as the oracle. The -Nu NONE and -i NONE switches keep
    # local mappings, plugins, history and the user's registers out of the run.
    git = shutil.which("git")
    binary = shutil.which("vim") or (Path(git).parents[1] / "usr/bin/vim.exe" if git else None)
    if not binary or not Path(binary).is_file():
        raise RuntimeError("These reference checks require Vim or Git for Windows with Vim.")
    script = ["set nocompatible encoding=utf-8 tabstop=4 virtualedit= selection=inclusive", "let results=[]"]
    for case in cases:
        keys = case.replace("<", r"\<")
        script += ["enew!", "call setline(1, " + json.dumps(source, ensure_ascii=False) + ")", "call cursor(1,1)",
                   "call setreg('\"', '', 'v')", f"execute 'normal! ' . \"{keys}\"",
                   "call add(results, json_encode(getline(1,'$')))"]
    script += ["call writefile(results, 'expected.jsonl')", "qa!"]
    (folder / "reference.vim").write_bytes("\n".join(script).encode())
    subprocess.run([binary, "-Nu", "NONE", "-n", "-i", "NONE", "-es", "-S", "reference.vim"],
                   cwd=folder, check=True, timeout=15,
                   creationflags=subprocess.CREATE_NO_WINDOW if os.name == "nt" else 0)
    result = [json.loads(row) for row in (folder / "expected.jsonl").read_text(encoding="utf8").splitlines()]
    assert len(result) == len(cases)
    return dict(zip(cases, result))


def send(page, keys):
    special = {"<Up>": "ArrowUp", "<Down>": "ArrowDown", "<Left>": "ArrowLeft",
               "<Right>": "ArrowRight", "<C-v>": "Control+v",
               "<Esc>": "Escape", "V": "Shift+v", "P": "Shift+p"}
    for key in re.findall(r"<[^>]+>|.", keys):
        page.keyboard.press(special.get(key, key))


def assert_edit(ui, expected, case):
    page = ui.page
    expect(page.locator(".cm-content")).to_be_focused()
    expect(ui.page.locator("#vim-state")).to_have_text("NORMAL")
    actual = page.locator(".cm-content .cm-line").all_text_contents()[5:]
    assert actual == expected, (case, expected, actual)


def compare(ui, source, expected):
    page = ui.page
    for start in ("read", "edit"):
        for case, result in expected.items():
            send(page, "6G")
            if start == "edit":
                page.keyboard.press("Enter")
                expect(page.locator(".cm-content")).to_be_focused()
            send(page, case)
            assert_edit(ui, result, start + " " + case)
            page.keyboard.press("u")
            assert_edit(ui, source, "undo " + start + " " + case)
            ex(ui, "w")
            expect(page.locator(".preview-body")).to_be_focused()


def handoff(ui, folder):
    # Enter switches the surface without changing either selection endpoint.
    page = ui.page
    for case, result in reference(folder, ORIGINAL, HANDOFF).items():
        operation = "y" if "y" in case else "d"
        before, after = case.split(operation, 1)
        send(page, "6G" + before)
        mode = page.locator("#vim-state").inner_text()
        assert mode.startswith("VISUAL")
        page.keyboard.press("Enter")
        expect(page.locator(".cm-content")).to_be_focused()
        expect(ui.page.locator("#vim-state")).to_have_text(mode)
        send(page, operation + after)
        assert_edit(ui, result, "handoff " + case)
        send(page, "u")
        assert_edit(ui, ORIGINAL, "undo handoff " + case)
        ex(ui, "w")
        expect(page.locator(".preview-body")).to_be_focused()


def code_sample(ui, output):
    page = ui.page
    ui.item("latency.md").click()
    reading(ui, 6, 1)
    send(page, "12G24l<C-v>2<Right>3<Down>")
    expect(ui.page.locator("#vim-state")).to_have_text("VISUAL BLOCK")
    expect(page.locator(".read-feedback")).to_have_text("4줄 × 3열")
    assert page.evaluate("[...CSS.highlights.get('inn-vim-block')].map(r => r.toString())") == [
        "112", "164", "102", "129"]
    capture(page, output, "block")
    send(page, "y")
    reading(ui, 12, 25)
    expect(page.locator(".read-feedback")).to_have_text("4줄 블록 복사됨")
    assert not page.evaluate("CSS.highlights.has('inn-vim-block')")


def pictures(ui, root):
    page = ui.page
    ui.item("figure.md").click()
    reading(ui, 6, 1)
    file = root / "figure.md"
    original = file.read_text(encoding="utf8")
    image = page.locator(".preview-img").last
    image.click()
    token = image.get_attribute("data-raw")
    assert token == "![작은 그림](figure.assets/box.png){width=24px}"
    send(page, "<C-v>")
    expect(page.locator("img[data-vim-block]")).to_have_count(1)
    send(page, "y")
    expect(page.locator("img[data-vim-block]")).to_have_count(0)
    send(page, "6GP")
    expect(page.locator(".cm-content")).to_be_focused()
    ex(ui, "w")
    expect(page.locator(".preview-body")).to_be_focused()
    assert file.read_text(encoding="utf8") == original.replace("Alpha alpha", token + "Alpha alpha")


def replace_register(ui):
    # The contents of the unnamed register after replacing a selection are
    # observable on the *next* put. Use two undo commands to check grouping.
    page = ui.page
    for key, inserted in (("p", "Ddd444"), ("P", "Aaa111")):
        send(page, "6Gyy3jV" + key)
        expected = [*ORIGINAL[:3], ORIGINAL[0], *ORIGINAL[4:]]
        assert_edit(ui, expected, "visual " + key)
        send(page, "Gp")
        assert_edit(ui, [*expected, inserted], "register after " + key)
        send(page, "u")
        assert_edit(ui, expected, "undo put after " + key)
        send(page, "u")
        assert_edit(ui, ORIGINAL, "undo replacement " + key)
        ex(ui, "w")
        expect(page.locator(".preview-body")).to_be_focused()


def preview_modes(ui, path):
    page = ui.page
    mode = page.locator("#vim-state")
    original = path.read_bytes(), path.stat().st_mtime_ns
    ui.item(path.name).click()
    reading(ui, 6, 1)
    send(page, "p")
    expect(page.locator(".read-feedback")).to_have_text("복사한 내용 없음")
    send(page, "3y<Down>")
    reading(ui, 6, 1)
    expect(page.locator(".read-feedback")).to_have_text("4줄 복사됨")
    send(page, "3yy")
    expect(page.locator(".read-feedback")).to_have_text("3줄 복사됨")
    send(page, "ly<Esc>v2l")
    expect(mode).to_have_text("VISUAL")
    assert page.evaluate("getSelection().toString()") == "aa1"
    send(page, "V2j")
    expect(mode).to_have_text("VISUAL LINE")
    expect(page.locator("[data-vim-selected]")).to_have_count(3)
    send(page, "<C-v>")
    expect(mode).to_have_text("VISUAL BLOCK")
    assert page.evaluate("[...CSS.highlights.get('inn-vim-block')].map(r => r.toString())") == ["aa1", "bb2", "cc3"]
    send(page, "<C-v>")
    reading(ui, 8, 4)
    assert not page.evaluate("CSS.highlights.has('inn-vim-block')")
    send(page, "Vky")
    reading(ui, 7, 1)
    send(page, "Vj<Esc>v<Esc>")
    reading(ui, 8, 1)
    assert (path.read_bytes(), path.stat().st_mtime_ns) == original


def priority(ui):
    page = ui.page
    preview = page.locator(".preview-body")
    for choice in ("INN", "Vim"):
        ui.button("Vim 모드 설정").click()
        ui.field("단축키 검색").press("Control+v")
        ui.button("Ctrl+V · " + choice).click()
        ui.button("적용").click()
        expect(preview).to_be_focused()
        page.keyboard.press("Control+v")
        expect(ui.page.locator("#vim-state")).to_have_text("READ" if choice == "INN" else "VISUAL BLOCK")
        page.keyboard.press("Escape")


def tabs(ui, root):
    page = ui.page
    send(page, "6G3y<Down>")
    ui.item("entry.md").click()
    reading(ui, 7, 1)
    page.keyboard.press("p")
    expect(page.locator(".cm-content")).to_be_focused()
    ex(ui, "w")
    expect(page.locator(".preview-body")).to_be_focused()
    assert (root / "entry.md").read_text(encoding="utf8").splitlines()[-4:] == ORIGINAL[:4]
    # A yank from the editor survives :w but never crosses connections.
    page.keyboard.press("Enter")
    expect(page.locator(".cm-content")).to_be_focused()
    send(page, "7Gyy")
    ex(ui, "w")
    expect(page.locator(".preview-body")).to_be_focused()
    ui.item("keys.md").click()
    reading(ui, 6, 1)
    page.keyboard.press("p")
    assert_edit(ui, [ORIGINAL[0], "본문 확인", *ORIGINAL[1:]], "editor yank")
    page.keyboard.press("u")
    ex(ui, "w")
    expect(page.locator(".preview-body")).to_be_focused()
    ui.choose("Hugo")
    ui.connected("Hugo")
    ui.item("entry.md").click()
    reading(ui, 4, 1)
    page.keyboard.press("p")
    expect(page.locator(".read-feedback")).to_have_text("복사한 내용 없음")
    reading(ui, 4, 1)


def main():
    binary = Path(sys.argv[1]) if len(sys.argv) > 1 else BINARY
    output = Path(sys.argv[2]) if len(sys.argv) > 2 else None
    with test_workspace() as folder, sync_playwright() as pw:
        seed(folder, binary=binary)
        path = folder / "innk/content/keys.md"
        files = [("keys.md", ORIGINAL, CASES), ("mixed.md", MIXED, MIXED_CASES),
                 ("lines.md", RAGGED, RAGGED_CASES)]
        samples = ["# 블로그 응답 시간 비교", "", "같은 경로에 100번씩 요청하고 중앙값을 비교했다.",
                   "", "~~~text", "METHOD  PATH            BEFORE   AFTER"]
        for route, before, after in [("/blog/", 112, 41), ("/projects/", 164, 57),
                                     ("/tags/", 102, 36), ("/rss.xml", 129, 44)]:
            samples.append(f"GET     {route:<16}{before:3} ms   {after:3} ms")
        samples += ["~~~", "", "## 측정 조건", "", "정적 파일과 본문은 동일하게 유지했다."]
        for index, (name, lines, _) in enumerate([*files, ("latency.md", samples, ())]):
            title = "응답 시간 비교" if name == "latency.md" else "키 동작 확인"
            (path.parent / name).write_text(
                f"---\nid: 36ebab54-ef2c-433f-ae46-dcda8e38d52{index}\ntitle: {title}\nvisibility: draft\n---\n"
                + "\n".join(lines), encoding="utf8")
        errors = []
        with editor(pw, folder) as ui:
            page = ui.page
            page.on("pageerror", lambda error: errors.append(str(error)))
            page.set_viewport_size(dict(width=1050, height=750))
            page.emulate_media(color_scheme="dark")
            ui.connected("innk")
            ui.button("Vim 모드 설정").click()
            ui.field("Vim 모드 사용").check()
            ui.button("적용").click()
            preview_modes(ui, path)
            code_sample(ui, output)
            pictures(ui, path.parent)
            for name, source, cases in files:
                ui.item(name).click()
                expect(page.locator(".preview-body")).to_be_focused()
                compare(ui, source, reference(folder, source, cases))
            ui.item(path.name).click()
            handoff(ui, folder)
            replace_register(ui)
            priority(ui)
            tabs(ui, path.parent)
        assert not errors, errors
    print(f"B178 Windows OK - {sum(len(cases) for _, _, cases in files)} Vim comparisons per mode,"
          f" {len(HANDOFF)} handoffs,"
          " undo, focus, priority, tabs and connection isolation")


if __name__ == "__main__":
    main()
