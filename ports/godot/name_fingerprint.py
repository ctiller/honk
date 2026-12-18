"""Compare live Node names, paths and resolutions in Godot and Honk."""
import argparse
import hashlib
from pathlib import Path
import shutil
import struct
import tempfile

if __package__:
    from .fingerprint import HERE, ROOT, VERSION, run
else:
    from fingerprint import HERE, ROOT, VERSION, run

OPS = ("rename", "reparent", "adopt", "remove", "add", "readable", "move", "new", "new-readable")
CLASSES = ("Node2D", "Sprite2D", "AnimatedSprite2D", "Control", "ColorRect", "TextureRect",
           "NinePatchRect", "Camera2D", "CanvasLayer", "Parallax2D", "CanvasModulate", "PointLight2D",
           "DirectionalLight2D", "Polygon2D", "Line2D", "Panel", "PanelContainer", "ReferenceRect", "HSeparator", "VSeparator",
           "CenterContainer", "MarginContainer", "AspectRatioContainer", "BoxContainer", "HBoxContainer", "VBoxContainer",
           "GridContainer", "FlowContainer", "HFlowContainer", "VFlowContainer")
PROBES = ("Left/Tip", "Right/Tip", "Right/@Node3D@2", "Right/Tip2", "Right/Tip3", "./Right//Tip/",
          "Right/Tip:position:x", ":position", ":", "Right:", "/root/Rig/Left", "/root/Rig/Right/Tip",
          "../Rig/Right", "/root/新/Right", "./Right/..", "Right/../Left/Tip", "Missing/../Right",
          "/missing/root/Rig", "/./root/Rig", "Right/../..//Rig", "/Rig/Left", "/root/Rig/Left/..")


def cases():
    yield "links", "spatial/rig", 9, [
        ("reparent", 2, 4), ("move", 2, 0), ("rename", 2, "Tip"), ("rename", 2, "Tip"),
        ("rename", 7, "Tip"), ("remove", 7, 0), ("readable", 7, 4), ("rename", 2, "Tip"),
        ("rename", 0, "新"), ("remove", 4, 0), ("rename", 5, "Tip2"), ("add", 4, 1),
        ("adopt", 7, 0), ("rename", 7, 'a.@:%/"b'), ("rename", 7, "@Node3D@2")]
    suffixes = ["Bolt009", "Bolt099", "999", "9" * 64, "Éclair", "零０", "Å000", "子 12", " X ", "\ufeffTip"]
    yield "suffix", "spatial/rig", 9, [
        ("rename", node, name) for name in suffixes for node in (1, 4, 7)]
    yield "canvas", "names", len(CLASSES) + 4, [
        step for i in range(len(CLASSES))
        for step in (("rename", i + 2, "Tip"), ("adopt", i + 2, len(CLASSES) + 2))]
    yield "created", "names", len(CLASSES) + 4, [
        ("new", 0, 0), ("new-readable", 0, 0), ("new-readable", 0, 0),
        ("rename", 1, "Node2D"), ("remove", 1, 0), ("rename", 1, "Node2D"), ("add", 1, 0)]


def project(work):
    (work / "project.godot").write_text("config_version=5\n")
    shutil.copytree(HERE / "fixtures/spatial", work / "spatial")
    scene = ['[gd_scene format=3]', '[sub_resource type="SpriteFrames" id="frames"]',
             'animations = [{"frames": [{"duration": 1.0, "texture": null}], '
             '"loop": 1, "name": &"default", "speed": 4.0}]',
             '[node name="Canvas" type="Node2D"]', '[node name="Left" type="Node2D" parent="."]']
    for cls in CLASSES:
        scene.append(f'[node name="{cls}" type="{cls}" parent="Left"]')
        if cls == "AnimatedSprite2D":
            scene.append('sprite_frames = SubResource("frames")')
    scene += ['[node name="Right" type="Node2D" parent="."]', '[node name="Tip" type="Node2D" parent="Right"]']
    (work / "names.tscn").write_text("\n".join(scene) + "\n")


def commands(streams):
    def field(text):
        raw = text.encode()
        return struct.pack("<I", len(raw)) + raw

    data = bytearray(struct.pack("<I", len(streams)))
    for _, scene, _, edits in streams:
        data += field(f"res://{scene}.tscn") + struct.pack("<I", len(PROBES))
        data += b"".join(map(field, PROBES)) + struct.pack("<I", len(edits))
        for op, target, arg in edits:
            data += struct.pack("<3I", OPS.index(op), target, 0 if op == "rename" else arg)
            if op == "rename":
                data += field(arg)
    return data


def records(streams, data):
    pos = 0

    def number():
        nonlocal pos
        n, = struct.unpack_from("<i", data, pos)
        pos += 4
        return n

    def field():
        nonlocal pos
        size = number()
        if not 0 <= size <= len(data) - pos:
            raise AssertionError(f"invalid text size {size} at {pos}")
        pos += size
        return data[pos-size:pos].decode()

    rows = {}
    probes = {}
    for label, _, count, edits in streams:
        for tick, edit in enumerate([("load",)] + edits):
            count += edit[0] in ("new", "new-readable")
            siblings = set()
            for i in range(count):
                key = label, tick, i
                name, parent, index = field(), number(), number()
                if not name or not -1 <= parent < count or parent == i or key in rows:
                    raise AssertionError(f"invalid node {key}: {name!r}, parent {parent}")
                if parent >= 0:
                    if (parent, name) in siblings:
                        raise AssertionError(f"duplicate sibling {key} {name!r}")
                    siblings.add((parent, name))
                absolute, lookup = field(), number()
                if lookup != (i if absolute else -1):
                    raise AssertionError(f"absolute {key}: {absolute!r} -> {lookup}")
                paths = []
                for j in range(count):
                    path, lookup = field(), number()
                    if lookup != (j if path else -1) or (i == j and path != "."):
                        raise AssertionError(f"relative {key} to {j}: {path!r} -> {lookup}")
                    paths.append(path)
                rows[key] = name, parent, index, absolute, paths
            probes[label, tick] = tuple(number() for _ in PROBES)
    if pos != len(data) or not rows:
        raise AssertionError("incomplete name trace")
    return rows, probes


def check_reference(rows, probes):
    expected = {("links", 1, 2): "@Node3D@2", ("links", 1, 5): "Tip", ("links", 3, 2): "Tip2",
                ("links", 7, 7): "Tip3", ("links", 14, 7): "a______b", ("links", 15, 7): "_Node3D_2",
                ("suffix", 3, 7): "Bolt011", ("suffix", 5, 4): "Bolt100",
                ("suffix", 11, 4): "1" + "0" * 64, ("suffix", 30, 7): "\ufeffTip3",
                ("created", 3, len(CLASSES) + 6): "Node2D2"}
    for i, cls in enumerate(CLASSES):
        expected["canvas", 2 * i + 2, i + 2] = f"@{cls}@{i + 3}"
    for key, name in expected.items():
        if rows[key][0] != name:
            raise AssertionError(f"{key} expected {name!r}, got {rows[key][0]!r}")
    if probes["links", 1][:8] != (-1, 5, 2, -1, -1, 5, 5, 0) or probes["links", 3][2:4] != (-1, 2):
        raise AssertionError("missing name lookup transition")
    if rows["links", 10, 3][3] or rows["links", 10, 3][4][4] != "../..":
        raise AssertionError("detached branch path")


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
        project(work)
        (work / "edits.bin").write_bytes(commands(streams))
        run([godot, "--headless", "--quit-after", "4", "--path", work, "--script", HERE / "name_oracle.gd"], work)
        ref = (work / "reference.bin").read_bytes()
        expected = records(streams, ref)
        check_reference(*expected)
        for opt in args.opt or range(3):
            exe = work / "names.exe"
            run([args.honkc.resolve(), "build", "--trust=unverified", "--no-debug", f"-O{opt}",
                 HERE / "name_fingerprint.honk", "-o", exe], ROOT)
            output = work / "names.bin"
            output.unlink(missing_ok=True)
            run([exe], work)
            data = output.read_bytes()
            for want, got in zip(expected, records(streams, data)):
                for key, value in want.items():
                    if got[key] != value:
                        raise AssertionError(f"{key}: {value!r} != {got[key]!r}")
            if data != ref:
                raise AssertionError("name trace mismatch")
            print(f"PASS -O{opt} {len(expected[0])} node records {len(expected[1])} probe sets "
                  f"{hashlib.sha256(data).hexdigest()}", flush=True)


if __name__ == "__main__":
    main()
