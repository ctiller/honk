"""Isolate Windows graphics processes without changing their Vulkan driver."""
from contextlib import contextmanager
import ctypes as c
from ctypes import wintypes as w
import msvcrt
import os
import subprocess
import tempfile
import uuid

H = c.c_void_p
user = c.windll.user32
kernel = c.windll.kernel32
for api in (user.CreateDesktopW, user.GetThreadDesktop, user.GetDC, user.FindWindowW,
            kernel.CreateJobObjectW):
    api.restype = H


class Startup(c.Structure):
    _fields_ = [("cb", w.DWORD), ("reserved", w.LPWSTR), ("desktop", w.LPWSTR), ("title", w.LPWSTR),
                ("options", w.DWORD * 7), ("flags", w.DWORD), ("show", w.WORD), ("size", w.WORD),
                ("extra", H), ("stdin", H), ("stdout", H), ("stderr", H)]


class Process(c.Structure):
    _fields_ = [("process", H), ("thread", H), ("pid", w.DWORD), ("tid", w.DWORD)]


def check(ok):
    if not ok:
        raise c.WinError()


@contextmanager
def desktop():
    name = "Honk" + uuid.uuid4().hex
    previous = H(user.GetThreadDesktop(kernel.GetCurrentThreadId()))
    check(previous)
    desk = H(user.CreateDesktopW(name, None, None, 0, 0x1ff, None))
    check(desk)
    try:
        check(user.SetThreadDesktop(desk))
        yield name
    finally:
        check(user.SetThreadDesktop(previous))
        check(user.CloseDesktop(desk))


@contextmanager
def child(command, cwd=None, streams=()):
    with desktop() as name:
        job = H(kernel.CreateJobObjectW(None, None))
        check(job)
        p = Process()
        try:
            startup = Startup(cb=c.sizeof(Startup), desktop=name)
            handles = [msvcrt.get_osfhandle(f.fileno()) for f in streams]
            if handles:
                startup.flags = subprocess.STARTF_USESTDHANDLES
                startup.stdin, startup.stdout, startup.stderr = handles
            line = c.create_unicode_buffer(subprocess.list2cmdline(command))
            try:
                for h in handles:
                    os.set_handle_inheritable(h, True)
                # Suspend until the console launcher and its descendants can
                # be stopped together, even on timeout.
                check(kernel.CreateProcessW(None, line, None, None, bool(handles),
                                            subprocess.CREATE_NO_WINDOW | 4, None,
                                            str(cwd) if cwd else None, c.byref(startup), c.byref(p)))
            finally:
                for h in handles:
                    os.set_handle_inheritable(h, False)
            proc = H(p.process)
            check(kernel.AssignProcessToJobObject(job, proc))
            check(kernel.ResumeThread(H(p.thread)) != -1)
            yield proc
        finally:
            if p.process:
                kernel.TerminateJobObject(job, 1)
                if kernel.WaitForSingleObject(H(p.process), 0) != 0:
                    kernel.TerminateProcess(H(p.process), 1)
                    kernel.WaitForSingleObject(H(p.process), 5000)
                kernel.CloseHandle(H(p.thread))
                kernel.CloseHandle(H(p.process))
            kernel.CloseHandle(job)


def run_hidden(command, cwd, timeout):
    with open(os.devnull, "rb") as stdin, tempfile.TemporaryFile() as out, tempfile.TemporaryFile() as err:
        with child(command, cwd, [stdin, out, err]) as proc:
            wait = kernel.WaitForSingleObject(proc, int(timeout * 1000))
            if wait == 258:
                raise subprocess.TimeoutExpired(command, timeout)
            check(wait == 0)
            code = w.DWORD()
            check(kernel.GetExitCodeProcess(proc, c.byref(code)))
        out.seek(0)
        err.seek(0)
        return subprocess.CompletedProcess(command, code.value, out.read(), err.read())
