"""Drive the Honk editor on a private Windows desktop and in Chrome."""
import argparse
import ctypes as c
from ctypes import wintypes as w
from pathlib import Path
import shutil
import subprocess
import tempfile
import time
import uuid

from inspect_fingerprint import HERE, VERSION, compare, payload, reference, run, unpack

H = c.c_void_p
user = c.windll.user32
kernel = c.windll.kernel32
for api in (user.CreateDesktopW, user.GetThreadDesktop, user.GetDC, user.FindWindowW):
    api.restype = H


class Startup(c.Structure):
    _fields_ = [("cb", w.DWORD), ("reserved", w.LPWSTR), ("desktop", w.LPWSTR), ("title", w.LPWSTR),
                ("options", w.DWORD * 8), ("extra", H), ("stdin", H), ("stdout", H), ("stderr", H)]


class Process(c.Structure):
    _fields_ = [("process", H), ("thread", H), ("pid", w.DWORD), ("tid", w.DWORD)]


def check(ok):
    if not ok:
        raise c.WinError()


def wait_until(predicate, seconds=20):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        if predicate():
            return
        time.sleep(0.02)
    raise TimeoutError("editor did not respond")


def pixel(win, x, y):
    dc = H(user.GetDC(win))
    check(dc)
    try:
        return c.windll.gdi32.GetPixel(dc, x, y)
    finally:
        user.ReleaseDC(win, dc)


def check_targets(win, width):
    # Directly posted input bypasses Win32 hit testing. Check the real
    # window procedure before driving the client on our private desktop.
    box = w.RECT()
    origin = w.POINT()
    check(user.GetWindowRect(win, c.byref(box)))
    check(user.ClientToScreen(win, c.byref(origin)))
    targets = [
        (origin.x + 32, origin.y + 120, 1),  # HTCLIENT
        (origin.x + width - 70, origin.y + 28, 1),
        (origin.x + 125, origin.y - 15, 2),  # HTCAPTION
        (box.right - 30, origin.y - 15, 20),  # HTCLOSE
        (box.left + 2, origin.y + 60, 10),  # HTLEFT
        (box.right - 3, origin.y + 60, 11),  # HTRIGHT
    ]
    for x, y, expected in targets:
        point = ((y & 65535) << 16) | (x & 65535)
        code = user.SendMessageW(win, 132, 0, point)
        if code != expected:
            raise ValueError(f"WM_NCHITTEST at ({x}, {y}) returned {code}, expected {expected}")


def drive(win, file, spatial, overlap):
    rect = w.RECT()
    check(user.GetClientRect(win, c.byref(rect)))
    width = rect.right
    if width < 820 or rect.bottom < 640:
        raise ValueError("editor client area is too small")

    def click(x, y):
        xy = (y << 16) + x
        check(user.PostMessageW(win, 513, 1, xy))
        check(user.PostMessageW(win, 514, 0, xy))

    def save(index):
        click(width - 85, 28)
        wait_until(file.exists)
        file.replace(str(file) + "." + str(index))

    wait_until(lambda: pixel(win, 18, 20) == 0xbddc63)
    check_targets(win, width)
    if file.exists():
        raise ValueError("unexpected automatic export")
    save(0)
    click(120, 120 + (3 if spatial else 13) * 28)
    click(width - 170, 197)
    save(1)
    click(width - 170, 197)
    click(width - 195, 276)
    for ch in "-1.25" if spatial else "146.5":
        check(user.PostMessageW(win, 258, ord(ch), 0))
    if spatial and not overlap:
        click(width - 70, 276)
        for ch in "0.125":
            check(user.PostMessageW(win, 258, ord(ch), 0))
    click(width - 70, 317)
    save(2)
    click(width - 360, 27)
    save(3)
    click(width - 270, 27)
    save(4)
    click(width - 188, 27)
    save(5)
    if not spatial:
        for i, value in enumerate(("-11", "1.0000000000000001", "1e-400", "+000000000000000000000051"), 6):
            click(width - 195, 393)
            for ch in value:
                check(user.PostMessageW(win, 258, ord(ch), 0))
            click(width - 70, 393)
            save(i)
        click(width - 360, 27)
        save(10)
    # A shrink without further input used to leave stale pixels here.
    check(user.MoveWindow(win, 0, 0, 930, 570, True))
    wait_until(lambda: pixel(win, 723, 64) == 0x302119)


def native(cmd, output, spatial, overlap):
    name = "Honk" + uuid.uuid4().hex
    prev = H(user.GetThreadDesktop(kernel.GetCurrentThreadId()))
    desk = H(user.CreateDesktopW(name, None, None, 0, 0x1ff, None))
    check(desk)
    p = Process()
    try:
        check(user.SetThreadDesktop(desk))
        startup = Startup(cb=c.sizeof(Startup), desktop=name)
        line = c.create_unicode_buffer(subprocess.list2cmdline(cmd))
        check(kernel.CreateProcessW(None, line, None, None, False, 0x08000000, None, None,
                                    c.byref(startup), c.byref(p)))
        proc = H(p.process)
        end = time.monotonic() + 720
        while time.monotonic() < end:
            win = H(user.FindWindowW(None, "Honk Scene Editor"))
            if win:
                break
            if kernel.WaitForSingleObject(proc, 20) == 0:
                raise ValueError("process exited before opening a window")
        else:
            raise TimeoutError("opening native editor")
        drive(win, output, spatial, overlap)
        check(user.PostMessageW(win, 16, 0, 0))
        if kernel.WaitForSingleObject(proc, 5000) != 0:
            raise TimeoutError("closing editor")
        code = w.DWORD()
        check(kernel.GetExitCodeProcess(proc, c.byref(code)))
        if code.value != 0:
            raise ValueError(f"editor exit {code.value}")
    finally:
        if p.process:
            if kernel.WaitForSingleObject(H(p.process), 0) != 0:
                kernel.TerminateProcess(H(p.process), 1)
                kernel.WaitForSingleObject(H(p.process), 5000)
            kernel.CloseHandle(H(p.thread))
            kernel.CloseHandle(H(p.process))
        check(user.SetThreadDesktop(prev))
        check(user.CloseDesktop(desk))


def exercise(exe, godot, work, device, mode, overlap):
    spatial = mode == "3d"
    scene = "primitive/stage" if spatial else "harbor"
    node = "Center" if spatial else "Sailboat"
    hidden = [(node, "hide")]
    shown = hidden + [(node, "show")]
    move = (node, "position3d", -1.25, 0 if overlap else 0.125, 0) if spatial else (node, "position", 146.5, 119)
    moved = shown + [move]
    histories = [[], hidden, moved, shown, moved, []]
    if not spatial:
        changed = [(node, "z", -11)]
        histories.extend([changed, changed, changed, [(node, "z", 51)], changed])
    case = (scene, 240, 144, 3 if spatial else 2)
    desktop = work / "native.html"
    browser = work / "chrome.html"
    native([exe, work, f"res://{scene}.tscn", desktop, "240", "144", str(device),
            *(["--3d"] if spatial else []), "--editor"], desktop, spatial, overlap)
    subprocess.run(["node", HERE / "editor_browser.cjs", exe, work, scene, browser, mode, str(device),
                    "coplanar" if overlap else "separate"],
                   check=True, timeout=960)
    actual = []
    for i in range(len(histories)):
        page = Path(f"{desktop}.{i}").read_bytes()
        if page != Path(f"{browser}.{i}").read_bytes():
            raise ValueError(f"{scene} state {i} differs between Windows and Chrome")
        actual.append(unpack(payload(scene, page)))
    expected, supported = reference(godot, work, 0, [case] * len(histories), histories)
    if expected[0].adapter != actual[0].adapter:
        matches = [int(i) for i, desc in supported if desc.endswith(" " + actual[0].adapter)]
        if len(matches) != 1:
            raise ValueError("no unique Godot adapter")
        expected, _ = reference(godot, work, matches[0], [case] * len(histories), histories)
    for left, right in zip(actual, expected, strict=True):
        compare(left, right)
    if len({state.pixels for state in actual[:6]}) != 3:
        raise ValueError("hide and move must change pixels")
    print(f"{actual[0].adapter}: {scene} matched Windows, Chrome and Godot", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--exe", type=Path, required=True)
    parser.add_argument("--godot", type=Path, required=True)
    parser.add_argument("--device", type=int, default=0)
    parser.add_argument("--mode", choices=("2d", "3d"))
    parser.add_argument("--coplanar", action="store_true",
                        help="reproduce the overlapping box depth difference in the 3D case")
    args = parser.parse_args()
    godot = args.godot.resolve()
    with tempfile.TemporaryDirectory(prefix="scene editor ") as tmp:
        work = Path(tmp)
        if run([godot, "--version"], work).decode().strip() != VERSION:
            raise RuntimeError(f"expected Godot {VERSION}")
        (work / "project.godot").write_text("config_version=5\n")
        shutil.copy(HERE / "fixtures/harbor.tscn", work)
        shutil.copytree(HERE / "fixtures/primitive", work / "primitive")
        for mode in [args.mode] if args.mode else ["2d", "3d"]:
            exercise(args.exe.resolve(), godot, work, args.device, mode, args.coplanar)


if __name__ == "__main__":
    main()
