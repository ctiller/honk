"""Render each project with the same Honk binary and its own Godot references."""
import hashlib
from pathlib import Path
import re
import struct
import subprocess
import sys

if __package__:
    from .trace_records import camera_records, compare, operations, playback_records
else:
    from trace_records import camera_records, compare, operations, playback_records

HERE = Path(__file__).resolve().parent


def string(value):
    data = value.encode("utf-8")
    return struct.pack("<I", len(data)) + data


def camera_writer(result, frames):
    def camera(label, flags, edits, path, queries=b"", *, initial="."):
        name = f"camera {label}"
        frames.append(name)
        data = struct.pack("<II", 1, 12 | flags) + string(f"res://{path}.tscn") + string(initial)
        sequence = bytearray(struct.pack("<I", len(edits)))
        for index, (op, target, a, b) in enumerate(edits, 1):
            frames.append(f"{name} {index} {op} node {target}")
            sequence.extend(struct.pack("<IIii", operations.index(op), target, a, b))
        result[name] = data + queries + sequence

    return camera


def run_x11(command, cwd, timeout):
    # Own the server separately. Killing a wrapper on timeout can leave
    # both the renderer and the X server alive and merge stderr into stdout.
    import os
    import select
    import tempfile
    import time

    end = time.monotonic() + timeout
    with subprocess.Popen(["Xvfb", "-displayfd", "1", "-nolisten", "tcp"],
                          stdout=subprocess.PIPE, stderr=subprocess.DEVNULL) as server:
        try:
            if not select.select([server.stdout], [], [], timeout)[0]:
                raise subprocess.TimeoutExpired(command, timeout)
            display = os.read(server.stdout.fileno(), 32).strip()
            if not display.isdigit():
                raise RuntimeError("Xvfb failed to start")
            env = dict(os.environ, DISPLAY=":" + display.decode())
            env.pop("WAYLAND_DISPLAY", None)
            env.pop("WAYLAND_SOCKET", None)
            # Wayland also tries wayland-0 without WAYLAND_DISPLAY.
            with tempfile.TemporaryDirectory() as runtime:
                env["XDG_RUNTIME_DIR"] = runtime
                return subprocess.run(command, cwd=cwd, capture_output=True, env=env,
                                      timeout=max(0, end - time.monotonic()))
        finally:
            server.terminate()
            try:
                server.wait(timeout=2)
            except subprocess.TimeoutExpired:
                server.kill()


def run(command, cwd, *, timeout=240, offscreen=False):
    # Godot 4.7.2's headless display driver only exposes the dummy renderer.
    # Keep Vulkan and place its window on an isolated display instead.
    if offscreen and sys.platform == "win32":
        if __package__:
            from .hidden_desktop import run_hidden
        else:
            from hidden_desktop import run_hidden
        proc = run_hidden(command, cwd, timeout)
    elif offscreen:
        proc = run_x11(command, cwd, timeout)
    else:
        proc = subprocess.run(command, cwd=cwd, capture_output=True, timeout=timeout)
    if proc.returncode or proc.stderr or b"Validation Error" in proc.stdout or b"VUID-" in proc.stdout:
        raise RuntimeError(f"{command} exited {proc.returncode}\n{proc.stdout!r}\n{proc.stderr!r}")
    return proc.stdout


def capture(godot, work, index):
    oracle = work / f"godot-{index}.bin"
    trace = work / f"trace-{index}.bin"
    cameras = work / f"cameras-{index}.bin"
    log = run([godot, "--verbose", "--gpu-index", str(index), "--rendering-method", "mobile",
               "--rendering-driver", "vulkan", "--audio-driver", "Dummy", "--resolution", "64x64",
               "--disable-vsync", "--fixed-fps", "8", "--path", work, "--script", HERE / "oracle.gd", "--",
               work / "cases.bin", oracle, trace, cameras], work, offscreen=True).decode()
    names = [line.removeprefix("Adapter=") for line in log.splitlines() if line.startswith("Adapter=")]
    if len(names) != 1 or not names[0] or f"Using Device #{index}:" not in log:
        raise RuntimeError(f"could not identify Godot Vulkan device {index}\n{log}")
    supported = re.findall(r"^\s*#(\d+): (.+) - Supported,", log, re.MULTILINE)
    return names[0], supported, oracle.read_bytes(), trace.read_bytes(), cameras.read_bytes()


def prepare(godot, work, frames, corpus, oracle):
    (work / "cases.bin").write_bytes(struct.pack("<I", len(corpus)) + b"".join(corpus.values()))
    # Godot orders adapters independently of the native Vulkan loader.
    name, ref, supported = oracle(godot, work, frames, 0, corpus)
    references = {name: ref}

    def replay(exe, opt, device, label=""):
        (work / "device.bin").write_bytes(struct.pack("<I", device))
        output = work / "honk.bin"
        output.unlink(missing_ok=True)
        trace = work / "playback.bin"
        trace.unlink(missing_ok=True)
        cameras = work / "camera.bin"
        cameras.unlink(missing_ok=True)
        adapter = work / "adapter.txt"
        adapter.unlink(missing_ok=True)
        # As for mesh rendering, shared adapters can take over
        # four minutes to compile pipelines and replay all frames.
        run([exe], work, timeout=720)
        name = adapter.read_text(encoding="utf-8")
        matches = [int(i) for i, desc in supported if desc.endswith(" " + name)]
        if not name or len(matches) != 1:
            raise RuntimeError(f"ambiguous or missing Godot adapter {name!r} in {supported}")
        if name not in references:
            actual, ref, _ = oracle(godot, work, frames, matches[0], corpus)
            if name != actual:
                raise RuntimeError(f"Godot selected {actual!r}, expected {name!r}")
            references[name] = ref
        for stage in ("vertex", "fragment"):
            run(["spirv-val", "--target-env", "vulkan1.1", work / f"{stage}.spv"], work)
        got = output.read_bytes()
        expected, records, views = references[name]
        actual = camera_records(frames, cameras.read_bytes(), corpus)
        for frame, data in views.items():
            if actual[frame] != data:
                raise AssertionError(f"{frame} view Godot={data.hex()} Honk={actual[frame].hex()}")
        playback = trace.read_bytes()
        if not records and playback:
            raise AssertionError("unexpected playback data")
        actual = playback_records(frames, playback) if records else {}
        for frame, data in records.items():
            if actual[frame] != data:
                raise AssertionError(f"{frame} state and signals Godot={data.hex()} Honk={actual[frame].hex()}")
        compare(frames, expected, got)
        print(f"PASS {label}-O{opt} device {device} {name} {len(corpus)} scenes {len(frames)} exact frames "
              f"{len(records)} playback observations {len(views)} camera observations "
              f"{hashlib.sha256(got).hexdigest()}", flush=True)

    return replay
