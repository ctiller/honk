"""Probe the comparison launcher on Windows without opening a visible window."""
import ctypes as c
from ctypes import wintypes as w
from pathlib import Path
import subprocess
import sys
import tempfile

from canvas_runner import run
from hidden_render_test import check_renderers
from hidden_desktop import H, check, kernel, run_hidden, user


def name():
    desktop = H(user.GetThreadDesktop(kernel.GetCurrentThreadId()))
    check(desktop)
    buffer = c.create_unicode_buffer(1024)
    length = w.DWORD()
    check(user.GetUserObjectInformationW(desktop, 2, buffer, c.sizeof(buffer), c.byref(length)))
    return buffer.value


def probe():
    original = name()
    script = Path(__file__).resolve()
    with tempfile.TemporaryDirectory(prefix="render test ") as tmp:
        check_renderers(Path(tmp))
        for i in range(2):
            data = run([sys.executable, "-B", script, tmp], tmp, offscreen=True).decode().strip()
            if data == original or not data.startswith("Honk") or name() != original:
                raise ValueError(f"expected an isolated desktop, saw {data!r}")
        failure = run_hidden([sys.executable, "-c", "import sys; print(42); print(43, file=sys.stderr); sys.exit(7)"],
                             tmp, 10)
        if (failure.returncode, failure.stdout.strip(), failure.stderr.strip()) != (7, b"42", b"43"):
            raise ValueError(failure)
        try:
            run_hidden([sys.executable, "-c", "import time; time.sleep(30)"], tmp, 0.1)
        except subprocess.TimeoutExpired:
            pass
        else:
            raise ValueError("timeout ignored")
        if name() != original:
            raise ValueError("launcher did not return to its original desktop")
    print("Private desktop, argument and output capture, status and timeout passed")


if __name__ == "__main__":
    if len(sys.argv) == 1:
        probe()
    elif Path(sys.argv[1]).resolve() == Path.cwd().resolve():
        print(name())
    else:
        raise ValueError("wrong working directory")
