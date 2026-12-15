"""Compare Camera3D queries in Godot SubViewports and the Honk scene tree."""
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


def cases():
    rng = random.Random(80231)
    for name in ("lens", "mount", "shift"):
        edits = [(800, 450, 0, 0), (431, 783, 0, 0), (512, 512, 0, 0),
                 (853, 479, 1, 0, 65.5, 0, 0.125, 48, 0, 0, 1, -2),
                 (853, 479, 1, 1, 65.5, 0, 0.125, 48, 0, 0, 1, -2),
                 (853, 479, 2, 0, 0, 5, 0.25, 40, 0, 0, 1, -2),
                 (853, 479, 2, 1, 0, 5, 0.25, 40, 0, 0, 1, -2),
                 (853, 479, 3, 0, 0, 2, 1, 64, 0.5, 0.25, 0, 0),
                 (853, 479, 3, 1, 0, 2, 1, 64, 0.5, 0.25, 0, 0),
                 (320, 240, 6, 1), (320, 240, 4, 0, 1, 2, 3),
                 (320, 240, 6, 0), (320, 240, 5, 0, -0.25, 0.125, 0.5),
                 (817, 497, 2, 1, 0, 4, -8, 8, 0, 0, 0, 0),
                 (231, 827, 1, 0, 179, 0, 0.125, 500, 0, 0, 0, 0),
                 (803, 451, 1, 1, 1, 0, 1, 12, 0, 0, 0, 0)]
        for i in range(300):
            w, h = rng.randrange(100, 1600), rng.randrange(100, 1200)
            if i % 11 == 5:
                edits.append((w, h, 5, 0, *(rng.randint(-64, 64) / 32 for _ in range(3))))
            elif i % 11 == 7:
                edits.append((w, h, 4, 0, *(rng.randint(-64, 64) / 8 for _ in range(3))))
            else:
                edits.append((w, h, 1 + i % 3, rng.randrange(2), rng.randint(16, 660) / 4,
                              rng.randint(1, 128) / 16, rng.randint(1, 64) / 32, rng.randint(3, 1024),
                              *(rng.randint(-32, 32) / 16 for _ in range(4))))
        yield name, edits


def probes(width, height):
    yield (width / 2, height / 2, 0, 0, 0, -1)
    yield (0, 0, 0.125, 0, 0, 1)
    yield (width, height, 3.5, 1, 2, -5000)
    yield (width * 1.125, -0.75, -2, 1, -0.5, -6)
    yield (53.25, 71.875, 11, -2, 1, -0.05)


def commands(streams):
    def field(s):
        return struct.pack("<I", len(s)) + s.encode("ascii")

    data = bytearray(struct.pack("<I", len(streams)))
    for name, edits in streams:
        data += field(f"res://spatial/{name}.tscn") + field("." if name == "lens" else "Eye")
        data += struct.pack("<I", len(edits))
        for w, h, op, keep, *values in edits:
            data += struct.pack("<4I8f", w, h, op, keep, *values, *([0] * (8 - len(values))))
            tests = list(probes(w, h))
            data += struct.pack("<I", len(tests))
            for p in tests:
                data += struct.pack("<6f", *p)
    return data


def records(streams, data):
    pos = 0
    result = {}
    for name, edits in streams:
        for tick, (w, h, *_) in enumerate(edits):
            key = name, tick
            count = len(list(probes(w, h)))
            row = struct.Struct("<2I60f" + "14f2I" * count)
            values = row.unpack_from(data, pos)
            if key in result or values[0] > 2 or values[1] > 1 or not all(map(math.isfinite, values)):
                raise AssertionError(f"invalid camera data at {key}")
            for i in range(62, len(values), 16):
                if max(values[i+14:i+16]) > 1:
                    raise AssertionError(f"invalid point flags at {key}")
            result[key] = data[pos:pos+row.size]
            pos += row.size
    if pos != len(data) or not result:
        raise AssertionError("wrong camera trace length")
    return result


def check_reference(rows):
    def values(name, tick, start, length):
        return struct.unpack_from(f"<{length}f", rows[name, tick], start * 4)

    if [rows[name, 0][0] for name in ("lens", "mount", "shift")] != [0, 1, 2]:
        raise AssertionError("missing camera projections")
    if values("lens", 0, 65, 3) != (0, 0, -1) or values("lens", 0, 74, 2) != (400, 225):
        raise AssertionError("center ray or point projection")
    if struct.unpack_from("<2I", rows["lens", 0], 76 * 4) != (0, 1):
        raise AssertionError("center point must be visible")
    if struct.unpack_from("<2I", rows["lens", 0], 92 * 4) != (1, 0):
        raise AssertionError("positive z point must be behind the camera")
    if values("lens", 3, 62, 3) != (1, -2, 0) or values("lens", 3, 71, 3) != (0, 0, 0):
        raise AssertionError("offsets and zero-depth behavior")
    for tick in (3, 5, 7):
        if (values("lens", tick, 10, 16) == values("lens", tick+1, 10, 16)) != (tick == 7):
            raise AssertionError(f"aspect handling in projection at {tick}")
    if values("mount", 9, 26, 12) != values("mount", 10, 26, 12):
        raise AssertionError("top-level camera inherited parent movement")


def compare(streams, ref, data):
    expected = records(streams, ref)
    got = records(streams, data)
    for key, a in expected.items():
        b = got[key]
        if a != b:
            i = next(j // 4 for j, pair in enumerate(zip(a, b)) if pair[0] != pair[1])
            raise AssertionError(f"{key} word {i}: {a[i*4:i*4+4].hex()} != {b[i*4:i*4+4].hex()}")
    return len(expected)


def reference(godot, work, streams):
    (work / "project.godot").write_text("config_version=5\n")
    shutil.copytree(HERE / "fixtures/spatial", work / "spatial", dirs_exist_ok=True)
    (work / "edits.bin").write_bytes(commands(streams))
    run([godot, "--headless", "--path", work, "--quit-after", "4", "--script", HERE / "camera_3d_oracle.gd"], work)
    return (work / "reference.bin").read_bytes()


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
            exe = work / "camera.exe"
            run([args.honkc.resolve(), "build", "--trust=unverified", "--no-debug", f"-O{opt}",
                 HERE / "camera_3d_fingerprint.honk", "-o", exe], ROOT)
            output = work / "camera.bin"
            output.unlink(missing_ok=True)
            run([exe], work)
            data = output.read_bytes()
            count = compare(streams, ref, data)
            print(f"PASS -O{opt} {count} Camera3D records {hashlib.sha256(data).hexdigest()}", flush=True)


if __name__ == "__main__":
    main()
