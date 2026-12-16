"""B76. Check the Windows shell and actual INN window icons after both --no-bundle builds."""
import ctypes as c
from ctypes import wintypes as w
import struct

from playwright.sync_api import sync_playwright

from windows_editor import ROOT, editor, seed, test_workspace

user = c.windll.user32
gdi = c.windll.gdi32
gdi.CreateCompatibleDC.restype = w.HDC
gdi.CreateDIBSection.restype = w.HBITMAP
gdi.SelectObject.restype = w.HANDLE
user.SendMessageW.restype = w.HICON


def pixels(icon):
    """Draw both shell and window icons at the same size in a top-down BGRA bitmap."""
    assert icon
    dc = w.HDC(gdi.CreateCompatibleDC(None))
    header = struct.pack("<IiiHH6I", 40, 32, -32, 1, 32, 0, 0, 0, 0, 0, 0)
    data = c.c_void_p()
    bitmap = w.HBITMAP(gdi.CreateDIBSection(dc, header, 0, c.byref(data), None, 0))
    previous = w.HANDLE(gdi.SelectObject(dc, bitmap))
    try:
        assert data and user.DrawIconEx(dc, 0, 0, icon, 32, 32, 0, None, 3)
        gdi.GdiFlush()
        return c.string_at(data, 32 * 32 * 4)
    finally:
        gdi.SelectObject(dc, previous)
        gdi.DeleteObject(bitmap)
        gdi.DeleteDC(dc)


def shell_icon(file):
    icon = w.HICON()
    assert c.windll.shell32.ExtractIconExW(str(file), 0, c.byref(icon), None, 1) == 1
    try:
        return pixels(icon)
    finally:
        user.DestroyIcon(icon)


def check_badge(bgra, debug):
    assert sum(a > 128 for a in bgra[3::4]) > 256, "Empty icon"
    red = [(i % 32, i // 32) for i, (b, g, r, a) in enumerate(struct.iter_unpack("4B", bgra))
           if a > 128 and r > 160 and g < 110 and b < 120]
    if debug:
        assert len(red) > 32 and all(x >= 16 and y >= 16 for x, y in red), red
    else:
        assert not red, red


if __name__ == "__main__":
    with sync_playwright() as pw:
        for profile, source in [("debug", "debug.ico"), ("release", "nottion.ico")]:
            binary = ROOT / "src-tauri/target" / profile / "im_not_notion.exe"
            shell = shell_icon(binary)
            assert shell == shell_icon(ROOT / "src-tauri/icons" / source), profile
            check_badge(shell, profile == "debug")
            # Both processes have the same name and local manifest. Only the Cargo profile differs.
            with test_workspace() as folder:
                seed(folder, binary=binary)
                with editor(pw, folder) as ui:
                    ui.connected("innk")
                    icon = user.SendMessageW(w.HWND(ui.hwnd), 0x007F, 0, 0)  # WM_GETICON, ICON_SMALL
                    check_badge(pixels(w.HICON(icon)), profile == "debug")
            print(f"{profile}: shell and window icons OK ({source})")
