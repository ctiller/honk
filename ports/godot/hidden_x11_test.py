"""Check Xvfb isolation, separate diagnostics and renderer timeout cleanup."""
import ctypes as c
import os
from pathlib import Path
import socket
import struct
import subprocess
import sys
import tempfile
import time

from canvas_runner import run
from hidden_render_test import check_renderers


def renderer():
    if "WAYLAND_DISPLAY" in os.environ or "WAYLAND_SOCKET" in os.environ:
        raise ValueError("inherited Wayland display")
    wayland = c.CDLL("libwayland-client.so.0")
    wayland.wl_display_connect.restype = c.c_void_p
    if wayland.wl_display_connect(None):
        raise ValueError("connected to parent Wayland display")
    x11 = c.CDLL("libX11.so.6")
    x11.XOpenDisplay.restype = c.c_void_p
    display = c.c_void_p(x11.XOpenDisplay(None))
    if not display:
        raise ValueError("no X connection")
    fd = x11.XConnectionNumber(display)
    with socket.fromfd(fd, socket.AF_UNIX, socket.SOCK_STREAM) as conn:
        pid, _, _ = struct.unpack("3i", conn.getsockopt(socket.SOL_SOCKET, socket.SO_PEERCRED, 12))
    x11.XCloseDisplay(display)
    server = Path(f"/proc/{pid}")
    if (server / "comm").read_text().strip() != "Xvfb" or int((server / "stat").read_text().split()[3]) != os.getppid():
        raise ValueError("expected a private Xvfb process")
    Path("server").write_text(str(server))
    if sys.argv[1] == "delay":
        time.sleep(2)
        Path("ran").touch()
    else:
        print("diagnostic", file=sys.stderr)


def probe(work):
    args = [sys.executable, "-B", Path(__file__).resolve()]
    for mode in ("stderr", "delay"):
        try:
            run([*args, mode], work, timeout=1.5, offscreen=True)
        except subprocess.TimeoutExpired:
            if mode != "delay":
                raise
        except RuntimeError as error:
            if mode != "stderr" or not str(error).endswith(repr(b"diagnostic\n")):
                raise
        else:
            raise ValueError(f"unexpected success for {mode}")
        marker = work / "server"
        if Path(marker.read_text()).exists():
            raise ValueError("Xvfb survived")
        marker.unlink()
    time.sleep(2)
    if (work / "ran").exists():
        raise ValueError("renderer survived timeout")


if __name__ == "__main__":
    if len(sys.argv) > 1:
        renderer()
    else:
        with tempfile.TemporaryDirectory() as directory:
            work = Path(directory)
            check_renderers(work)
            os.environ["XDG_RUNTIME_DIR"] = directory
            os.environ["WAYLAND_DISPLAY"] = "wayland-0"
            with socket.socket(socket.AF_UNIX) as listener:
                listener.bind(str(work / "wayland-0"))
                listener.listen()
                probe(work)
        print("Xvfb, stderr and timeout passed")
