"""Compare Godot Node3D observations with Honk for the same scene edits."""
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

OPS = ("position", "rotation", "scale", "order", "rotate", "translate", "scale-local",
       "quaternion", "orthonormalize", "identity", "global-position", "global-rotation",
       "global-rotate", "global-translate", "global-scale", "look-at", "top", "visible",
       "disable-scale", "reparent", "adopt", "remove", "add")
NAMES = {"rig": ["Rig", "Left", "Tip", "Pivot", "Right", "Tip", "Pivot", "Marker", "Socket"],
         "arm": ["Arm", "Tip", "Pivot"],
         "orders": ["Orders", "XYZ", "XZY", "YXZ", "YZX", "ZXY", "ZYX"]}


def cases():
    yield "inherit", "rig", [
        ("position", 0, 0, 2, -1, 4), ("visible", 0, 0), ("visible", 7, 1),
        ("visible", 0, 1), ("top", 4, 0), ("top", 2, 1), ("translate", 1, 0, 1, 2, 3),
        ("top", 2, 0), ("top", 2, 0), ("identity", 0, 0), ("orthonormalize", 2, 0)]
    yield "links", "rig", [
        ("reparent", 2, 4), ("adopt", 3, 1), ("reparent", 4, 7), ("top", 4, 0),
        ("remove", 4, 0), ("rotation", 4, 0, 0.5, -0.125, 0.25), ("add", 4, 1),
        ("reparent", 5, 0), ("top", 4, 1), ("adopt", 4, 0)]
    yield "scale", "arm", [
        ("disable-scale", 0, 1), ("position", 0, 0, 3, -1, 4), ("disable-scale", 0, 0),
        ("disable-scale", 1, 1), ("scale", 0, 0, -2, 1, 0.5), ("global-scale", 1, 0, 2, 3, 4),
        ("scale-local", 2, 0, -1, -2, -3), ("disable-scale", 1, 0), ("identity", 0, 0)]
    yield "orientation", "rig", [
        ("look-at", 1, 0, -1, -3, 6), ("look-at", 3, 1, 5, 2, -7),
        ("global-position", 2, 0, -2, -4, 8), ("global-rotation", 2, 0, 1, 0.25, -1),
        ("global-translate", 2, 0, 1, -2, -3), ("quaternion", 1, 0, 0.5, 0.5, -0.5, 0.5),
        ("rotate", 1, 0, 0, 1, 0, 0.5), ("rotate", 2, 1, 1, 0, 0, -1),
        ("global-rotate", 3, 0, 0, 0, 1, 0.25), ("orthonormalize", 1, 0)]
    for i, middle in enumerate((1, 2, 0, 2, 0, 1)):
        edits = []
        for sign in (1, -1):
            angles = [0.25, -0.5, 0.125]
            angles[middle] = sign * math.pi / 2
            edits.extend([("rotation", i+1, 0, *angles), ("orthonormalize", i+1, 0),
                          ("order", i+1, (i+1) % 6), ("order", i+1, i)])
        yield f"order-{i}", "orders", edits
    rng = random.Random(301)
    for stream in range(12):
        edits = []
        for step in range(32):
            target = rng.randrange(9)
            op = rng.choice(("position", "rotation", "scale", "translate", "rotate",
                             "global-rotate", "global-position", "global-translate", "order", "visible"))
            if op in ("rotate", "global-rotate"):
                axis = rng.choice([(1, 0, 0), (0, 1, 0), (0, 0, 1)])
                edits.append((op, target, rng.randrange(2), *axis, rng.randint(-32, 32) / 16))
            elif op in ("order", "visible"):
                edits.append((op, target, rng.randrange(6 if op == "order" else 2)))
            elif op == "scale":
                edits.append((op, target, 0, *(rng.choice((0.5, 1, -1, 1.5)) for _ in range(3))))
            else:
                edits.append((op, target, 0, *(rng.randint(-32, 32) / 16 for _ in range(3))))
        yield f"random-{stream}", "rig", edits
    # Include signed zero on scaled axes, rotations of reflected bases
    # and writes to previously cached world transforms.
    rng = random.Random(77712)
    for stream in range(72):
        edits = []
        for _ in range(44):
            op = rng.choice(OPS[:19])
            target = rng.randrange(9)
            values = [rng.randint(-256, 256) / 64 for _ in range(3)]
            arg = 0
            if op in ("rotate", "global-rotate"):
                axis = rng.choice(((1, 0, 0), (0, 1, 0), (0, 0, 1), (0.6, 0.8, 0)))
                values = [*axis, values[0]]
                arg = rng.randrange(2)
            elif op in ("scale", "global-scale", "scale-local"):
                values = [rng.choice((0.5, -0.75, 1, 2, -1)) for _ in range(3)]
            elif op == "quaternion":
                values = rng.choice(((0.5, 0.5, 0.5, 0.5), (0.6, 0, 0, 0.8),
                                     (0, 0.70710678, 0, 0.70710678), (0, 0, 1, 0)))
            elif op == "order":
                arg = rng.randrange(6)
            elif op in ("top", "visible", "look-at", "disable-scale"):
                arg = rng.randrange(2)
            edits.append((op, target, arg, *values))
        yield f"mixed-{stream}", "rig", edits


def commands(streams):
    data = bytearray(struct.pack("<I", len(streams)))
    for label, scene, edits in streams:
        path = f"res://spatial/{scene}.tscn".encode()
        data += struct.pack("<I", len(path)) + path + struct.pack("<I", len(edits))
        for op, target, arg, *values in edits:
            data += struct.pack("<3I4f", OPS.index(op), target, arg, *values, *([0] * (4-len(values))))
    return data


def records(streams, data):
    pos = 0
    result = {}
    for label, scene, edits in streams:
        count, = struct.unpack_from("<I", data, pos)
        pos += 4
        names = []
        for _ in range(count):
            length, = struct.unpack_from("<I", data, pos)
            pos += 4
            names.append(data[pos:pos+length].decode())
            pos += length
        if names != NAMES[scene]:
            raise AssertionError(f"{label} tree: {names}")
        for tick, edit in enumerate([("load",)] + edits):
            for node, name in enumerate(names):
                key = (label, tick, edit[0], node, name)
                start = pos
                parent, flags, order = struct.unpack_from("<iII", data, pos)
                if not -1 <= parent < count or parent == node or flags > 31 or order > 5 or key in result:
                    raise AssertionError(f"invalid node state {key}")
                width = 52 if flags & 1 else 18
                values = struct.unpack_from(f"<{width}f", data, pos + 12)
                if not all(map(math.isfinite, values)):
                    raise AssertionError(f"nonfinite transform {key}")
                pos += 12 + 4 * width
                result[key] = data[start:pos]
    if pos != len(data) or not result:
        raise AssertionError("incomplete spatial trace")
    return result


def check_reference(streams, ref):
    # Independently check that all matrix conventions and changes are
    # observable. The first row of Tip is (1, 0.25, -0.125).
    def state(label, tick, node):
        name, edits = cases_by_name[label]
        op = edits[tick-1][0] if tick else "load"
        return ref[(label, tick, op, node, NAMES[name][node])]

    cases_by_name = {label: (name, edits) for label, name, edits in streams}
    if len(cases_by_name) != len(streams) or {edit[0] for _, _, edits in streams for edit in edits} != set(OPS):
        raise AssertionError("incomplete Node3D operation set")
    if len({state("order-0", 0, i)[12:48] for i in range(1, 7)}) != 6:
        raise AssertionError("missing rotation orders")
    if struct.unpack_from("<9f", state("inherit", 0, 2), 12) != (1, 0, 0, 0.25, 1, 0, -0.125, 0.5, 1):
        raise AssertionError("lost shear or transposed matrix")
    if state("inherit", 0, 1)[84:132] == state("inherit", 1, 1)[84:132]:
        raise AssertionError("child did not inherit root movement")
    if state("inherit", 0, 4)[84:132] != state("inherit", 1, 4)[84:132] or state("inherit", 2, 4)[4] & 4:
        raise AssertionError("top-level inheritance mismatch")
    if state("scale", 0, 0)[84:120] != state("scale", 1, 0)[84:120] or state("scale", 1, 0)[84:120] == state("scale", 2, 0)[84:120]:
        raise AssertionError("lost deferred disable_scale effect")
    if len(state("links", 5, 5)) != 84 or len(state("links", 7, 5)) != 220:
        raise AssertionError("expected detached and reattached descendants")


def reference(godot, work, streams):
    (work / "project.godot").write_text("config_version=5\n")
    shutil.copytree(HERE / "fixtures/spatial", work / "spatial", dirs_exist_ok=True)
    (work / "edits.bin").write_bytes(commands(streams))
    run([godot, "--headless", "--path", work, "--script", HERE / "spatial_oracle.gd"], work)
    return (work / "reference.bin").read_bytes()


def compare(streams, expected, actual):
    ref = records(streams, expected)
    got = records(streams, actual)
    for key, a in ref.items():
        b = got[key]
        if a != b:
            i = next((j // 4 for j, pair in enumerate(zip(a, b)) if pair[0] != pair[1]), 1)
            raise AssertionError(f"{key} word {i}: {a[i*4:i*4+4].hex()} != {b[i*4:i*4+4].hex()}")
    if expected != actual:
        raise AssertionError("spatial stream mismatch")
    return len(ref)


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
        check_reference(streams, records(streams, ref))
        for opt in args.opt or range(3):
            exe = work / "spatial.exe"
            run([args.honkc.resolve(), "build", "--trust=unverified", "--no-debug", f"-O{opt}",
                 HERE / "spatial_fingerprint.honk", "-o", exe], ROOT)
            output = work / "spatial.bin"
            output.unlink(missing_ok=True)
            run([exe], work)
            data = output.read_bytes()
            count = compare(streams, ref, data)
            print(f"PASS -O{opt} {len(streams)} streams {count} node records {hashlib.sha256(data).hexdigest()}", flush=True)


if __name__ == "__main__":
    main()
