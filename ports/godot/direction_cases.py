"""Inherited direction notifications and deferred container sorting."""
import struct

SORT = ("Box", "HBox", "VBox", "Grid", "Flow", "HFlow", "VFlow")
KINDS = SORT + ("Margin", "Center")


def variants(kind):
    return "ColorRect", "VSeparator" if kind.startswith("V") else "HSeparator"


def write_directions(work):
    for kind in KINDS:
        for item in variants(kind):
            scene = f"""[gd_scene format=3]
[node name="Root" type="Control"]
offset_right=27
offset_bottom=26
[node name="Box" type="{kind}Container" parent="."]
layout_direction={2 if item == "ColorRect" else 0}
[node name="Child" type="{item}" parent="Box"]
custom_minimum_size=Vector2(3,9)
"""
            (work / f"direction-{kind}-{item}.tscn").write_text(scene, encoding="utf-8")


def add_directions(camera):
    wait = ("wait", 0, 0, 0)
    sequence = [wait]
    # Switching between inherited and explicit LTR keeps the effective
    # direction. Repeating the same setter sends no notification.
    for direction in (2, 2, 0):
        sequence.extend([("size", 2, 9, 13), ("direction", 0, direction, 0), wait])
    for kind in KINDS:
        for item in variants(kind):
            camera(f"direction {kind} {item}", 128, sequence, f"direction-{kind}-{item}")


def check_directions(frames, views, ref, stride):
    for i, frame in enumerate(frames):
        if not frame.startswith("camera direction "):
            continue
        _, _, kind, item, *operation = frame.split()
        step = int(operation[0]) if operation else 0
        data = views[frame]
        if len(data) != 264 or struct.unpack_from("<I", data, 68) != (3,):
            raise AssertionError(f"missing direction records in {frame}")
        records = list(struct.iter_unpack("<II14f", data[72:]))
        if [r[0] for r in records] != [0, 1, 2]:
            raise AssertionError(f"wrong direction order in {frame}")
        minimum = (4 if item == "VSeparator" else 3, 9)
        # The trace sees the manual size until the next frame. The
        # renderer sees this frame's deferred sort immediately.
        fitted = step < 2 or (kind in SORT and step in (4, 10))
        if records[2][4:6] != (minimum if fitted else (9, 13)):
            raise AssertionError(f"wrong child size in {frame}")
        w, h = minimum if fitted or (kind in SORT and step in (3, 9)) else (9, 13)
        count = {"ColorRect": w * h, "HSeparator": w + 1, "VSeparator": h + 1}[item]
        alpha = ref[i * stride + 35:(i + 1) * stride:4]
        if alpha.count(255) != count:
            raise AssertionError(f"wrong child coverage in {frame}")
