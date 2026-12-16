"""Compare active Camera3D selection, tree links and view data after each edit."""
import argparse
import hashlib
import math
from pathlib import Path
import random
import shutil
import struct
import tempfile

if __package__:
    from .fingerprint import HERE, ROOT, VERSION, run
else:
    from fingerprint import HERE, ROOT, VERSION, run

OPS = ("make", "clear", "assign", "remove", "add", "move", "reparent", "adopt", "visible", "fov", "position")
NAMES = {"bank": ["Bank", "Rack", "A", "B", "C", "D"],
         "switcher": ["Switcher", "West", "Alpha", "Beta", "Child", "East", "Delta", "Echo", "F"],
         "lens": ["Lens"]}
CAMERAS = {"bank": (2, 3, 4, 5), "switcher": (2, 3, 4, 6, 7, 8), "lens": (0,)}


def mixed(rng):
    parents = [-1, 0, 1, 1, 3, 0, 5, 5, 0]

    def ancestors(i):
        while i >= 0:
            yield i
            i = parents[i]

    for _ in range(100):
        op = rng.choice(OPS)
        target = rng.randrange(1, len(parents))
        if op in ("make", "clear", "assign", "fov"):
            target = rng.choice(CAMERAS["switcher"])
        arg = 0
        if op in ("clear", "assign", "visible"):
            arg = rng.randrange(2)
        elif op == "fov":
            arg = rng.randrange(15, 160)
        elif op == "position":
            arg = rng.randrange(12)
        elif op == "move" and parents[target] >= 0:
            arg = rng.randrange(parents.count(parents[target]))
        elif op == "remove" and parents[target] >= 0:
            parents[target] = -1
        elif op in ("add", "remove", "move", "reparent", "adopt"):
            candidates = [i for i in range(len(parents)) if target not in ancestors(i) and i != parents[target]]
            if not candidates:
                op = "remove"
                parents[target] = -1
            else:
                arg = rng.choice(candidates)
                if parents[target] < 0:
                    op = "add"
                elif op != "reparent" or 0 not in ancestors(target) or 0 not in ancestors(arg):
                    op = "adopt"
                parents[target] = arg
        yield op, target, arg


def cases():
    yield "single", "lens", [("clear", 0, 1), ("make", 0, 0), ("assign", 0, 0), ("assign", 0, 1)]
    yield "fallback", "bank", [
        ("move", 5, 0), ("clear", 2, 1), ("remove", 2, 0), ("clear", 3, 1), ("remove", 5, 0),
        ("add", 5, 1), ("clear", 5, 0), ("add", 2, 1), ("assign", 3, 1), ("remove", 1, 0),
        ("add", 1, 0), ("visible", 3, 0), ("position", 1, 7), ("clear", 4, 1)]
    yield "requests", "switcher", [
        ("remove", 1, 0), ("make", 2, 0), ("make", 4, 0), ("fov", 2, 48), ("add", 1, 0),
        ("remove", 1, 0), ("assign", 4, 0), ("assign", 2, 1), ("add", 1, 0), ("reparent", 2, 5),
        ("adopt", 3, 5), ("make", 3, 0), ("remove", 5, 0), ("move", 3, 0), ("add", 5, 1),
        ("clear", 8, 0), ("assign", 8, 1), ("clear", 8, 1)]
    rng = random.Random(7765)
    for i in range(32):
        yield f"mixed-{i}", "switcher", list(mixed(rng))


def commands(streams):
    data = bytearray(struct.pack("<I", len(streams)))
    for _, scene, edits in streams:
        path = f"res://spatial/{scene}.tscn".encode()
        data += struct.pack("<I", len(path)) + path + struct.pack("<I", len(edits))
        for op, target, arg in edits:
            data += struct.pack("<3I", OPS.index(op), target, arg)
    return data


def records(streams, data):
    result = {}
    pos = 0
    for label, scene, edits in streams:
        count, = struct.unpack_from("<I", data, pos)
        pos += 4
        if count != len(NAMES[scene]):
            raise AssertionError(f"{label} node count {count}")
        for name in NAMES[scene]:
            size, = struct.unpack_from("<I", data, pos)
            pos += 4
            if data[pos:pos+size] != name.encode():
                raise AssertionError(f"{label} missing {name}")
            pos += size
        for tick, edit in enumerate([("load",)] + edits):
            key = label, tick, edit
            start = pos
            active, = struct.unpack_from("<i", data, pos)
            pos += 4
            if key in result or (active != -1 and active not in CAMERAS[scene]):
                raise AssertionError(f"{key} invalid camera {active}")
            for node in range(count):
                parent, index, flags = struct.unpack_from("<iiI", data, pos)
                pos += 12
                if not -1 <= parent < count or parent == node or not -1 <= index < count or flags > 15:
                    raise AssertionError(f"{key} invalid node {node}")
                if bool(flags & 2) != (node in CAMERAS[scene]) or (flags & 1 and bool(flags & 4) != (node == active)):
                    raise AssertionError(f"{key} camera flags {node} {flags}")
                if node == active and not flags & 1:
                    raise AssertionError(f"{key} detached active camera")
            if active >= 0:
                if not all(map(math.isfinite, struct.unpack_from("<34f", data, pos))):
                    raise AssertionError(f"{key} nonfinite view")
                pos += 136
            result[key] = data[start:pos]
    if not result or pos != len(data):
        raise AssertionError("wrong selection trace length")
    return result


def check_reference(rows):
    def selected(label):
        return [struct.unpack_from("<i", row)[0] for key, row in rows.items() if key[0] == label]

    if selected("single") != [0, -1, 0, -1, 0]:
        raise AssertionError("single-camera clear")
    if selected("fallback") != [2, 2, 3, 3, 5, 3, 5, -1, -1, 3, -1, 3, 3, 3, 3]:
        raise AssertionError("fallback before and after erasure")
    if selected("requests") != [6, 6, 6, 6, 6, 4, 6, 6, 6, 2, 2, 2, 3, 8, 8, 3, 3, 8, 6]:
        raise AssertionError("tree entry order or detached requests")
    if {key[2][0] for key in rows} != set(OPS) | {"load"}:
        raise AssertionError("missing selection operation")


def reference(godot, work, streams):
    (work / "project.godot").write_text("config_version=5\n")
    shutil.copytree(HERE / "fixtures/spatial", work / "spatial", dirs_exist_ok=True)
    (work / "edits.bin").write_bytes(commands(streams))
    run([godot, "--headless", "--path", work, "--quit-after", "4", "--script", HERE / "selection_oracle.gd"], work)
    return (work / "reference.bin").read_bytes()


def compare(streams, ref, data):
    expected = records(streams, ref)
    got = records(streams, data)
    for key, a in expected.items():
        b = got[key]
        if a != b:
            i = next(j // 4 for j, pair in enumerate(zip(a, b)) if pair[0] != pair[1])
            raise AssertionError(f"{key} word {i}: {a[i*4:i*4+4].hex()} != {b[i*4:i*4+4].hex()}")
    if ref != data:
        raise AssertionError("selection stream mismatch")
    return len(expected)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--godot", type=Path, required=True)
    parser.add_argument("--honkc", type=Path, required=True)
    parser.add_argument("--opt", type=int, choices=range(3), action="append")
    args = parser.parse_args()
    streams = list(cases())
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        godot = args.godot.resolve()
        if run([godot, "--version"], work).decode().strip() != VERSION:
            raise RuntimeError(f"expected Godot {VERSION}")
        ref = reference(godot, work, streams)
        check_reference(records(streams, ref))
        for opt in args.opt or range(3):
            exe = work / "selection.exe"
            run([args.honkc.resolve(), "build", "--trust=unverified", "--no-debug", f"-O{opt}",
                 HERE / "selection_fingerprint.honk", "-o", exe], ROOT)
            output = work / "selection.bin"
            output.unlink(missing_ok=True)
            run([exe], work)
            data = output.read_bytes()
            count = compare(streams, ref, data)
            print(f"PASS -O{opt} {count} selection records {hashlib.sha256(data).hexdigest()}", flush=True)


if __name__ == "__main__":
    main()
