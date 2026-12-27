"""B198. Windows integration test. Rebuilds real INN debug payloads, with no real client settings."""
import ctypes
from ctypes import wintypes
import os
from pathlib import Path
import shutil
import subprocess
import sys
import time

from windows_editor import ROOT, editor, editor_binary, seed, sync_playwright, test_workspace

TARGET = ROOT / "src-tauri/target"
LAUNCHER = TARGET / "standalone-debug/im_not_notion.exe"
BUILDER = TARGET / "debug-tools/release/inn-debug-build.exe"


def rebuild():
    subprocess.run([shutil.which("npm.cmd"), "run", "build:debug"], cwd=ROOT, check=True)
    app = editor_binary(LAUNCHER)
    assert app != LAUNCHER and app.is_file()
    assert not os.path.samefile(app, TARGET / "embedded/standalone-debug" / app.name)
    return app


def check_shortcut(work):
    # Run the installed launcher in a sandbox. This probe records the selected path and argument
    # without opening the user's real INN connections. Run the actual editor separately below.
    source = work / "probe.rs"
    source.write_text("""
fn main() {
    let exe = std::env::current_exe().unwrap();
    let output = std::env::args_os().nth(1).unwrap();
    std::fs::write(output, exe.to_str().unwrap()).unwrap();
}
""", encoding="utf8")
    exe = work / "probe.exe"
    subprocess.run(["rustc", source, "-o", exe], check=True, cwd=work)
    root = work / "테스트 폴더" / "standalone-debug"
    root.mkdir(parents=True)
    shortcut = Path(shutil.copy2(LAUNCHER, root / LAUNCHER.name))
    for build in ("1700000000001", "1700000000002"):
        dest = root / "payloads" / build
        dest.mkdir(parents=True)
        app = Path(shutil.copy2(exe, dest / LAUNCHER.name))
        (root / "current.txt").write_text(build + "\n", encoding="ascii")
        output = work / f"선택된 앱 {build}.txt"
        subprocess.run([shortcut, output], check=True, cwd=work, timeout=5)
        deadline = time.monotonic() + 5
        while not output.exists() or not output.stat().st_size:
            if time.monotonic() > deadline:
                raise TimeoutError(output)
            time.sleep(0.04)
        assert os.path.samefile(app, output.read_text(encoding="utf8"))
    print("B198: one launcher, two selected paths, unrelated cwd and Unicode arguments OK", flush=True)


def verify_live(ui, app):
    pid = wintypes.DWORD()
    ctypes.windll.user32.GetWindowThreadProcessId(ui.hwnd, ctypes.byref(pid))
    assert pid.value and app.is_file()
    try:
        with app.open("r+b"):
            raise AssertionError("The running debug payload was unexpectedly writable")
    except PermissionError:
        pass
    ui.find("본문 확인")
    return pid.value


def main():
    initial = rebuild()  # Install this checkout's launcher before recording its identity.
    shortcut = LAUNCHER.stat()
    with test_workspace() as work:
        check_shortcut(work)
    failure = subprocess.run([BUILDER, sys.executable, "-c", "raise SystemExit(7)"], cwd=ROOT,
                             stderr=subprocess.PIPE)
    assert failure.returncode and b"Tauri build failed" in failure.stderr
    assert initial == editor_binary(LAUNCHER)
    with sync_playwright() as pw, test_workspace() as work:
        # The hardlink locks the very same NTFS image while using the isolated INN.local profile.
        seed(work, binary=LAUNCHER, link_binary=True)
        assert os.path.samefile(initial, work / "INN.local.exe")
        with editor(pw, work) as ui:
            ui.connected("innk")
            pid = verify_live(ui, initial)
            print(f"B198: PID {pid} holds payload {initial.parent.name}", flush=True)
            second = rebuild()
            assert second != initial and verify_live(ui, initial) == pid
            third = rebuild()
            assert len({initial, second, third}) == 3 and second.is_file()
            assert verify_live(ui, initial) == pid
            print(f"B198: same PID {pid} and article after two builds, locked third-oldest skipped", flush=True)
    fourth = rebuild()
    assert not initial.parent.exists() and not second.parent.exists()
    assert fourth != third and third.is_file()
    assert shortcut.st_ino == LAUNCHER.stat().st_ino and shortcut.st_mtime_ns == LAUNCHER.stat().st_mtime_ns
    print(f"B198: unchanged shortcut, failed build safe, retired unlocked versions, kept "
          f"{third.parent.name} and {fourth.parent.name}")


if __name__ == "__main__":
    main()
