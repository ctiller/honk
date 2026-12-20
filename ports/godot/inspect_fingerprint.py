"""Compare the payload of a saved Honk inspector page with Godot mobile."""
from typing import NamedTuple
import argparse
import base64
import json
from pathlib import Path
import re
import struct
import subprocess
import tempfile

if __package__:
    from .fingerprint import HERE, ROOT, VERSION, project, run
else:
    from fingerprint import HERE, ROOT, VERSION, project, run

CANVASES = (
    ("harbor", 240, 144),
    ("level", 47, 36),
    ("control/boundary", 62, 64),
    ("control/cached", 80, 53),
    ("gradient_linear_linear", 32, 32),
    ("camera", 46, 28),
    ("labels", 15, 11),
)
SPATIAL = (
    ("primitive/stage", 48, 32),
    ("primitive/stage", 192, 128),
    ("spatial/meshes", 64, 32),
    ("primitive/unit", 30, 20),
)
CASES = [(*case, 2) for case in CANVASES] + [(*case, 3) for case in SPATIAL]
START = b"<script id=snapshot type=application/octet-stream>"


def payload(path, page):
    prefix, marker, rest = page.partition(START)
    if not marker or prefix != (HERE / "inspector.html").read_bytes() or not rest.endswith(b"</script>\n"):
        raise ValueError(f"{path}: broken inspector page")
    return base64.b64decode(rest.removesuffix(b"</script>\n"), validate=True)


class Snapshot(NamedTuple):
    path: str
    adapter: str
    width: int
    height: int
    dimension: int
    nodes: list
    pixels: bytes


def unpack(data):
    pos = 0

    def read(fmt):
        nonlocal pos
        values = struct.unpack_from(fmt, data, pos)
        pos += struct.calcsize(fmt)
        return values

    def text():
        size, = read("<I")
        return read(f"<{size}s")[0].decode()

    path, device = text(), text()
    width, height, dimension, count = read("<IIBI")
    nodes = []
    pending = 1
    for _ in range(count):
        name, kind = text(), text()
        children, state = read("<IB")
        if not pending or state > 4:
            raise ValueError(f"{path}: invalid node {name}")
        pending += children - 1
        # Compare floats by value, including the two encodings of zero.
        if state >= 3:
            item = read("<B12f")
        else:
            item = read("<i10f") if state else ()
        nodes.append((name, kind, children, state, item))
    if pending or len(data) - pos != width * height * 4:
        raise ValueError(f"{path}: incomplete tree or wrong pixel count")
    return Snapshot(path, device, width, height, dimension, nodes, data[pos:])


def compare(actual, expected):
    if actual[:5] != expected[:5]:
        raise ValueError(f"header: Honk {actual[:5]} Godot {expected[:5]}")
    for index, (left, right) in enumerate(zip(actual.nodes, expected.nodes, strict=True)):
        if left != right:
            raise ValueError(f"{actual.path} node {index}: Honk {left} Godot {right}")
    if actual.pixels != expected.pixels:
        pos = next(i for i, (x, y) in enumerate(zip(actual.pixels, expected.pixels)) if x != y)
        raise ValueError(f"{actual.path} pixel byte {pos}: Honk {actual.pixels[pos]} Godot {expected.pixels[pos]}")


def reference(godot, work, device, cases=CASES, edits=None, ticks=None):
    flags = []
    fps = "8"
    if ticks is not None:
        if len(ticks) != len(cases) or edits is not None:
            raise ValueError("one tick count per unedited case")
        flags.extend(["--ticks", ",".join(map(str, ticks))])
        fps = "60"
    if edits is not None:
        if len(edits) != len(cases):
            raise ValueError("one edit list per case")
        (work / "edits.json").write_text(json.dumps(edits), encoding="utf-8")
        flags.append("--edits")
    args = [(f"res://{scene}.tscn", str(w), str(h), str(mode)) for scene, w, h, mode in cases]
    log = run([godot, "--verbose", "--gpu-index", str(device), "--rendering-method", "mobile",
               "--rendering-driver", "vulkan", "--audio-driver", "Dummy", "--resolution", "64x64",
               "--disable-vsync", "--fixed-fps", fps, "--path", work, "--script", HERE / "inspect_oracle.gd",
               "--", *flags, *(arg for case in args for arg in case)], work, offscreen=True).decode()
    if f"Using Device #{device}:" not in log:
        raise RuntimeError(f"Godot did not select adapter {device}")
    result = []
    for n in range(len(args)):
        trace = work / f"inspect-{n}.bin"
        result.append(unpack(trace.read_bytes()))
        trace.unlink()
    return result, re.findall(r"^\s*#(\d+): (.+) - Supported,", log, re.MULTILINE)


def check(exe, godot, work, devices):
    first, supported = reference(godot, work, 0)
    traces = {first[0].adapter: first}
    output = work / "scene preview.html"
    seen = set()
    for device in dict.fromkeys(devices):
        for n, (scene, w, h, mode) in enumerate(CASES):
            path = f"res://{scene}.tscn"
            output.write_bytes(b"old")
            flags = ["--3d"] if mode == 3 else []
            run([exe, work, path, output, str(w), str(h), str(device), *flags], work, timeout=720)
            snapshot = unpack(payload(path, output.read_bytes()))
            if n == 0:
                name = snapshot.adapter
                if name in seen:
                    raise RuntimeError(f"multiple device indices selected {name}")
                seen.add(name)
                matches = [int(i) for i, desc in supported if desc.endswith(" " + name)]
                if not name or len(matches) != 1:
                    raise RuntimeError(f"ambiguous or missing Godot adapter {name!r} in {supported}")
                if name not in traces:
                    traces[name], _ = reference(godot, work, matches[0])
            compare(snapshot, traces[name][n])
        print(f"{name}: {len(CASES)} inspector snapshots matched Godot", flush=True)


def paths(exe, work):
    # The ANSI startup conversion can silently replace full-width A with A.
    project = work / "wide Ａ"
    project.mkdir()
    neighbor = work / "wide A"
    neighbor.mkdir()
    for root, name in ((project, "Correct"), (neighbor, "Wrong directory")):
        (root / "Ａ.tscn").write_text(f'[gd_scene format=3]\n[node name="{name}" type="Node2D"]\n')
        (root / "A.tscn").write_text('[gd_scene format=3]\n[node name="Wrong scene" type="Node2D"]\n')
    other = work / "view A.html"
    output = work / "view Ａ.html"
    other.write_bytes(b"neighbor")
    output.write_bytes(b"replace")
    run([exe, project, "res://Ａ.tscn", output, "14", "13"], work)
    if other.read_bytes() != b"neighbor":
        raise ValueError("overwrote a different path")
    actual = unpack(payload(str(output), output.read_bytes()))
    if actual.path != "res://Ａ.tscn" or actual.nodes[0][0] != "Correct":
        raise ValueError("loaded a different scene")


def failures(exe, work):
    output = work / "last.html"
    output.write_bytes(b"keep")
    for path, width, code, diagnostic in [
        ("res://harbor.tscn", "0", 2, b"Usage"),
        ("res://harbor.tscn", "4097", 2, b"Usage"),
        ("res://harbor.tscn", "12px", 2, b"Usage"),
        ("res://../harbor.tscn", "32", 2, b"Usage"),
        ("res://missing.tscn", "32", 3, b"res://missing.tscn: missing or unreadable resource"),
        ("res://broken.tscn", "32", 3, b"broken.tscn:3:"),
    ]:
        proc = subprocess.run([exe, work, path, output, width, "32"], cwd=work, capture_output=True, timeout=30)
        if proc.returncode != code or diagnostic not in proc.stderr or output.read_bytes() != b"keep":
            raise RuntimeError(f"unexpected failure behavior: {proc}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    tool = parser.add_mutually_exclusive_group(required=True)
    tool.add_argument("--honkc", type=Path)
    tool.add_argument("--exe", type=Path)
    parser.add_argument("--godot", type=Path, required=True)
    parser.add_argument("--opt", type=int, choices=range(3), default=0)
    parser.add_argument("--device", type=int, action="append")
    args = parser.parse_args()
    godot = args.godot.resolve()
    with tempfile.TemporaryDirectory(prefix="scene inspector ") as tmp:
        work = Path(tmp)
        if run([godot, "--version"], work).decode().strip() != VERSION:
            raise RuntimeError(f"expected Godot {VERSION}")
        project(godot, work)
        (work / "labels.tscn").write_text(
            '[gd_scene format=3]\n\n[node name="Root" type="Node"]\n'
            '[node name="雪 & <b>" type="Node2D" parent="."]\nvisible = false\nz_index = -13\n',
            encoding="utf-8")
        (work / "broken.tscn").write_text('[gd_scene format=3]\n\n[node name="Bad" type="NoSuchNode"]\n')
        if args.exe:
            exe = args.exe.resolve()
        else:
            exe = work / "inspect.exe"
            run([args.honkc.resolve(), "build", "--backend", "x64", "--trust=unverified", f"-O{args.opt}", "--no-debug",
                 HERE / "inspect.honk", "-o", exe], ROOT, timeout=600)
        paths(exe, work)
        failures(exe, work)
        check(exe, godot, work, args.device or [0, 1])


if __name__ == "__main__":
    main()
