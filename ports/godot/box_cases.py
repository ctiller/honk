"""Godot box layout probes. Edits alternate with a deferred layout read."""
import struct

CASES = {
    "redraw": ("HBoxContainer", "theme_override_constants/separation=-16777217", [(3, 1)] * 3, [
        ("alignment", 0, 1, 0), ("alignment", 0, 2, 0), ("direction", 0, 3, 0), ("separation", 0, 2, 0)]),
    "horizontal": ("HBoxContainer", "", [(1, 1), (1, 1), (1, 1)], [
        ("alignment", 0, 1, 0), ("alignment", 0, 2, 0), ("direction", 0, 3, 0),
        ("alignment", 0, 0, 0), ("separation", 0, -1, 0), ("move", 3, 0, 0)]),
    "vertical": ("VBoxContainer", "theme_override_constants/separation=1", [(4, 1), (8, 1), (0, 1)], [
        ("alignment", 0, 2, 0), ("direction", 0, 3, 0), ("size-flags", 2, 0, 3),
        ("separation", 0, 3, 0), ("visible", 1, 0, 0), ("visible", 1, 1, 0)]),
    "stretch": ("BoxContainer", "theme_override_constants/separation=1", [(3, 3), (3, 3), (3, 3)], [
        ("stretch-ratio", 3, 10, 0), ("stretch-ratio", 2, 2, 0), ("vertical", 0, 1, 0), ("maximum", 3, 9, 6),
        ("vertical", 0, 0, 0), ("size", 0, 28, 29)]),
    "clip": ("HBoxContainer", "custom_maximum_size=Vector2(18,18)\ntheme_override_constants/separation=2", [(3, 1), (3, 1), (3, 1)], [
        ("minimum", 2, 13, 5), ("direction", 0, 3, 0), ("propagate", 0, 0, 0), ("propagate", 0, 1, 0),
        ("maximum", 0, 24, 15), ("visible", 1, 0, 0)]),
    "rotate": ("BoxContainer", "vertical=true\nalignment=1", [(1, 1), (1, 4), (1, 8)], [
        ("size", 0, 8, 13), ("vertical", 0, 0, 0), ("separation", 0, 1, 0), ("vertical", 0, 1, 0),
        ("minimum", 3, 11, 6), ("size-flags", 2, 3, 6)]),
}


NESTED = {
    "bounded": ("HBoxContainer", (16, 21, 20, 4, 3), (1, 1, 9, 4), [(5, 2, 1, 1), (3, 12, 1, 1), (6, 5, 1, 1)]),
    "center": ("CenterContainer", (16, 21, -1, 4, 2), (1, 1, -1, None), [(10, 8, 1, 1), (6, 11, 1, 1)]),
    "rows": ("HBoxContainer", (16, 24, -1, 1, 2), (1, 1, -1, 4), [(6, 10, 3, 3), (7, 9, 3, 8), (8, 3, 3, 1)]),
    "reveal": ("HBoxContainer", (16, 24, 24, 1, 3), (1, 1, -1, 4), [(6, 10, 3, 3), (7, 9, 3, 8), (8, 3, 3, 1)]),
    "column": ("VBoxContainer", (11, 14, 25, 0, 2), (3, 8, 8, 2), [(9, 5, 1, 8), (6, 9, 4, 8), (9, 4, 1, 8)]),
}
RESIZE = [
    ("maximum", 0, 18, 21), ("direction", 0, 3, 0), ("minimum", 2, 11, 7), ("maximum", 1, 15, 16),
    ("visible", 3, 0, 0), ("visible", 3, 1, 0), ("maximum", 0, -1, -1), ("maximum", 0, 9, 8),
]
EDITS = {name: case[-1] for name, case in CASES.items()} | dict.fromkeys(NESTED, RESIZE)
RELEASE = {
    "flow-row": ("HBox", 0, ("Center", "Center", "Flow")),
    "grid-row": ("HBox", 0, ("Center", "Center", "Grid")),
    "flow-column": ("VBox", 0, ("Center", "Center", "Flow")),
    "grid-column": ("VBox", 0, ("Center", "Center", "Grid")),
    "center-row": ("HBox", 0, ("Center", "Center", "Center")),
    "rtl-flow": ("HBox", 3, ("HFlow", "HBox", "HFlow")),
    "rtl-grid": ("HBox", 3, ("Grid", "HBox", "HBox")),
    "rtl-box": ("HBox", 3, ("HBox", "HBox", "HBox")),
}
for name, (parent, _, _) in RELEASE.items():
    cap = (18, 13) if parent == "HBox" else (13, 18)
    EDITS[name] = [("maximum", 0, *cap), ("visible", 1, 0, 0), ("maximum", 0, -1, -1), ("visible", 1, 1, 0)]
# A resize while hidden can consume the invalid minimum before release.
RESIZED = {
    "cached-grid": (16, 2, ("HBox", "HBox", "Grid"), 19, 5),
    "cached-flow": (26, 2, ("HBox", "HBox", "HFlow"), 19, 5),
    "cached-rtl": (16, 3, ("HBox", "Grid", "HBox"), 16, 3),
}
for name, (_, direction, slots, limit, child) in RESIZED.items():
    RELEASE[name] = ("HBox", direction, slots)
    EDITS[name] = [("maximum", 0, limit, 13), ("visible", child, 0, 0), ("size", 0, 11, 18),
                   ("maximum", 0, -1, -1), ("visible", child, 1, 0)]
LIMITS = {
    "limit-y": ("VBoxContainer", (25, 22), (15, 23), (8, 10), "VBoxContainer", (1, 4), (4, 6), (9, 9)),
    "limit-x": ("HBoxContainer", (20, 17), (-1, -1), (4, 11), "HBoxContainer", (4, 8), (4, 3), (7, 3)),
    "limit-both": ("VBoxContainer", (27, 30), (15, -1), (3, 7), "HBoxContainer", (8, 4), (9, 8), (3, 2)),
}
for case in LIMITS:
    EDITS[case] = [("maximum", 0, 15, 17), ("maximum", 0, 23, 19), ("maximum", 0, 12, 22),
                   ("maximum", 0, 22, 13), ("direction", 0, 3, 0), ("maximum", 0, -1, -1)]
EDITS["rejoin"] = [("remove", 1, 0, 0), ("maximum", 1, 20, 15), ("add", 1, 0, 0),
                   ("maximum", 0, 17, 23), ("direction", 0, 3, 0), ("maximum", 0, -1, -1)]
EDITS["wrapper"] = [
    ("visible", 1, 0, 0), ("visible", 1, 1, 0), ("wait", 0, 0, 0),
    ("visible", 2, 0, 0), ("visible", 2, 1, 0), ("visible", 0, 0, 0), ("visible", 0, 1, 0),
    ("size-flags", 1, 4, 1), ("separation", 2, 1, 0), ("maximum", 2, 15, -1), ("size-flags", 1, 0, 1),
]
EDITS["stack"] = [
    ("separation", 2, 1, 0), ("wait", 0, 0, 0), ("separation", 2, 4, 0), ("minimum", 3, 6, 8),
    ("separation", 2, 0, 0), ("visible", 4, 0, 0), ("visible", 4, 1, 0),
]
EDITS["bounded"] = [("visible", 1, 0, 0), ("visible", 1, 1, 0), ("direction", 0, 2, 0), ("separation", 1, 1, 0)]
EDITS["center"] = [("maximum", 0, 18, 18), ("maximum", 1, 8, 12), ("direction", 0, 3, 0), ("maximum", 0, 13, 13)]
EDITS["reveal"] = [("visible", 1, 0, 0), ("visible", 1, 1, 0), ("wait", 0, 0, 0),
                   ("direction", 0, 2, 0), ("maximum", 0, 16, 19)]
EDITS["hidden"] = [
    ("visible", 0, 0, 0), ("vertical", 0, 1, 0), ("visible", 0, 1, 0),
    ("visible", 0, 0, 0), ("vertical", 0, 0, 0), ("visible", 0, 1, 0),
    ("visible", 0, 0, 0), ("minimum", 1, 4, 12), ("visible", 0, 1, 0),
    ("visible", 0, 0, 0), ("separation", 0, 2, 0), ("visible", 0, 1, 0),
]
REDRAWS = [("wait", 0, 0, 0), ("clip-contents", 0, 1, 0), ("pivot", 0, 2, 4),
           ("filter", 0, 2, 0), ("repeat", 0, 1, 0), ("anchor-edge", 0, 1, 0)]


def write_boxes(work):
    for name, (parent, direction, slots) in RELEASE.items():
        horizontal = parent == "HBox"
        width, height = (16, 24) if horizontal else (24, 16)
        if name in RESIZED:
            width = RESIZED[name][0]
        scene = f"""[gd_scene format=3]
[node name="Box" type="{parent}Container"]
layout_direction={direction}
offset_right={width}
offset_bottom={height}
"""
        for i, (w, h, color) in enumerate([(3, 7, "1,0,0"), (5, 10, "0,1,0"), (8, 4, "0,0,1")]):
            size = (w, h) if horizontal else (h, w)
            scene += f"""
[node name="Slot{i}" type="{slots[i]}Container" parent="."]
layout_mode=2
size_flags_horizontal={3 if horizontal and i < 2 else 1}
size_flags_vertical={3 if not horizontal and i < 2 else 1}

[node name="Tile" type="ColorRect" parent="Slot{i}"]
layout_mode=2
custom_minimum_size=Vector2{size}
color=Color({color},1)
"""
        (work / f"box-{name}.tscn").write_text(scene, encoding="utf-8")
    for name, (parent, size, cap, first, inner, flags, a, b) in LIMITS.items():
        scene = f"""[gd_scene format=3]
[node name="Parent" type="{parent}"]
offset_right={size[0]}
offset_bottom={size[1]}
custom_maximum_size=Vector2{cap}
[node name="First" type="ColorRect" parent="."]
layout_mode=2
custom_minimum_size=Vector2{first}
color=Color(0,0,1,1)
[node name="Inner" type="{inner}" parent="."]
layout_mode=2
size_flags_horizontal={flags[0]}
size_flags_vertical={flags[1]}
[node name="A" type="ColorRect" parent="Inner"]
layout_mode=2
custom_minimum_size=Vector2{a}
color=Color(1,0,0,1)
[node name="B" type="ColorRect" parent="Inner"]
layout_mode=2
custom_minimum_size=Vector2{b}
color=Color(0,1,0,1)
"""
        (work / f"box-{name}.tscn").write_text(scene, encoding="utf-8")

    (work / "box-rejoin.tscn").write_text("""[gd_scene format=3]
[node name="Parent" type="VBoxContainer"]
offset_right=18
offset_bottom=15
layout_direction=2
custom_maximum_size=Vector2(-1,23)
[node name="Inner" type="VBoxContainer" parent="."]
layout_mode=2
size_flags_horizontal=8
size_flags_vertical=4
[node name="C0" type="ColorRect" parent="Inner"]
layout_mode=2
custom_minimum_size=Vector2(3,7)
color=Color(1,0,0,1)
[node name="C1" type="ColorRect" parent="Inner"]
layout_mode=2
custom_minimum_size=Vector2(4,7)
color=Color(0,1,0,1)
[node name="Other" type="ColorRect" parent="."]
layout_mode=2
custom_minimum_size=Vector2(7,15)
color=Color(0,0,1,1)
""", encoding="utf-8")
    (work / "box-wrapper.tscn").write_text("""[gd_scene format=3]
[node name="Parent" type="MarginContainer"]
offset_right=24
offset_bottom=22
[node name="Middle" type="MarginContainer" parent="."]
layout_mode=2
size_flags_horizontal=8
[node name="Inner" type="BoxContainer" parent="Middle"]
layout_mode=2
custom_maximum_size=Vector2(10,-1)
[node name="Child0" type="ColorRect" parent="Middle/Inner"]
layout_mode=2
custom_minimum_size=Vector2(10,6)
color=Color(1,0,0,1)
[node name="Child1" type="ColorRect" parent="Middle/Inner"]
layout_mode=2
custom_minimum_size=Vector2(4,2)
color=Color(0,1,0,1)
""", encoding="utf-8")
    (work / "box-stack.tscn").write_text("""[gd_scene format=3]
[node name="Parent" type="HBoxContainer"]
offset_right=20
offset_bottom=15
[node name="Middle" type="VBoxContainer" parent="."]
layout_mode=2
custom_maximum_size=Vector2(17,-1)
[node name="Inner" type="HBoxContainer" parent="Middle"]
layout_mode=2
theme_override_constants/separation=3
[node name="Child0" type="ColorRect" parent="Middle/Inner"]
layout_mode=2
custom_minimum_size=Vector2(11,8)
color=Color(1,0,0,1)
[node name="Child1" type="ColorRect" parent="Middle/Inner"]
layout_mode=2
custom_minimum_size=Vector2(10,8)
color=Color(0,1,0,1)
[node name="Child2" type="ColorRect" parent="Middle"]
layout_mode=2
custom_minimum_size=Vector2(7,6)
color=Color(0,0,1,1)
""", encoding="utf-8")
    (work / "box-hidden.tscn").write_text("""[gd_scene format=3]

[node name="Root" type="BoxContainer"]
offset_right=10
custom_maximum_size=Vector2(15,-1)

[node name="A" type="ColorRect" parent="."]
layout_mode=2
custom_minimum_size=Vector2(7,3)
color=Color(1,0,0,1)

[node name="B" type="ColorRect" parent="."]
layout_mode=2
custom_minimum_size=Vector2(11,9)
color=Color(0,1,0,1)
""", encoding="utf-8")
    (work / "box-color.tscn").write_text("""[gd_scene format=3]

[node name="Strip" type="ColorRect"]
offset_left=-150010
offset_right=-10
offset_bottom=11
""", encoding="utf-8")
    for name, (kind, outer, inner, children) in NESTED.items():
        width, height, limit, gap, direction = outer
        horizontal, vertical, child_limit, spacing = inner
        scene = f"""[gd_scene format=3]

[node name="Parent" type="HBoxContainer"]
offset_right={width}
offset_bottom={height}
custom_maximum_size=Vector2({limit},-1)
layout_direction={direction}
theme_override_constants/separation={gap}

[node name="Inner" type="{kind}" parent="."]
layout_mode=2
size_flags_horizontal={horizontal}
size_flags_vertical={vertical}
custom_maximum_size=Vector2({child_limit},-1)
"""
        if spacing is not None:
            scene += f"theme_override_constants/separation={spacing}\n"
        for i, (w, h, x, y) in enumerate(children):
            color = ("1,0,0", "0,1,0", "0,0,1")[i]
            scene += f"""
[node name="Child{i}" type="ColorRect" parent="{'.' if i == len(children) - 1 else 'Inner'}"]
layout_mode=2
custom_minimum_size=Vector2({w},{h})
size_flags_horizontal={x}
size_flags_vertical={y}
color=Color({color},1)
"""
        (work / f"box-{name}.tscn").write_text(scene, encoding="utf-8")
    for name, (kind, props, flags, _) in CASES.items():
        scene = f"""[gd_scene format=3]

[node name="Box" type="{kind}"]
offset_left=2
offset_top=3
offset_right=29
offset_bottom=28
{props}
"""
        for i, (color, size, ratio) in enumerate([("1,0,0", "4,3", 1), ("0,1,0", "6,4", 2), ("0,0,1", "3,5", 1)]):
            x, y = flags[i]
            scene += f"""
[node name="Child{i}" type="ColorRect" parent="."]
layout_mode=2
custom_minimum_size=Vector2({size})
size_flags_horizontal={x}
size_flags_vertical={y}
size_flags_stretch_ratio={ratio}
color=Color({color},1)
"""
        (work / f"box-{name}.tscn").write_text(scene, encoding="utf-8")


def add_boxes(camera):
    wait = ("wait", 0, 0, 0)
    for edit in REDRAWS:
        camera(f"redraw {edit[0]}", 128, [wait, ("size", 0, 150001, 11), wait,
               edit, wait, ("position", 0, -149980, 0), wait], "box-color")
    for name, edits in EDITS.items():
        sequence = [wait]
        for edit in edits:
            sequence.extend((edit, wait))
        for flags in (0, 259):
            camera(f"box {name} {flags}", flags | 128, sequence, f"box-{name}")


def check_boxes(frames, views, ref, stride):
    # Even steps read the setters, odd steps include deferred sorting.
    expected = {
        ("flow-row", 5, 0): (0, 0, 17, 10),
        ("flow-row", 7, 0): (0, 0, 17, 10),
        ("grid-row", 5, 0): (0, 0, 17, 10),
        ("grid-row", 7, 0): (0, 0, 17, 10),
        ("grid-column", 5, 0): (0, 0, 10, 17),
        ("grid-column", 7, 0): (0, 0, 10, 17),
        ("flow-column", 5, 0): (0, 0, 13, 17),
        ("flow-column", 7, 0): (0, 0, 24, 17),
        ("center-row", 5, 0): (0, 0, 17, 13),
        ("center-row", 7, 0): (0, 0, 17, 24),
        ("rtl-flow", 7, 1): (14, 0, 3, 13),
        ("rtl-flow", 8, 2): (0, 0, 3, 7),
        ("rtl-grid", 7, 1): (14, 0, 3, 13),
        ("rtl-grid", 8, 2): (0, 0, 3, 7),
        ("rtl-box", 7, 1): (17, 0, 0, 13),
        ("rtl-box", 8, 2): (-3, 0, 3, 13),
        ("cached-grid", 10, 5): (16, 0, 3, 13),
        ("cached-grid", 11, 5): (16, 0, 8, 13),
        ("cached-flow", 10, 5): (16, 0, 3, 13),
        ("cached-flow", 11, 5): (16, 0, 8, 13),
        ("cached-rtl", 10, 3): (11, 0, 4, 13),
        ("cached-rtl", 10, 4): (-1, 0, 5, 10),
        ("cached-rtl", 11, 3): (12, 0, 5, 13),
        ("rejoin", 7, 1): (14, 21, 4, 4),
        ("rejoin", 7, 3): (0, 8, 4, 0),
        ("rejoin", 9, 3): (0, 8, 4, 4),
        ("limit-x", 3, 2): (12, 14, 7, 3),
        ("limit-x", 7, 4): (8, 0, 4, 3),
        ("limit-y", 7, 4): (0, 10, 12, 8),
        ("limit-y", 9, 4): (0, 4, 22, 0),
        ("limit-both", 3, 4): (13, 0, 2, 6),
        ("limit-both", 7, 4): (13, 0, 0, 8),
        ("wrapper", 1, 1): (10, 0, 14, 22),
        ("wrapper", 4, 4): (14, 0, 4, 22),
        ("wrapper", 5, 1): (10, 0, 14, 22),
        ("wrapper", 7, 1): (10, 0, 14, 22),
        ("wrapper", 9, 1): (24, 0, 0, 22),
        ("wrapper", 11, 1): (10, 0, 14, 22),
        ("stack", 2, 4): (14, 0, 3, 8),
        ("stack", 3, 4): (12, 0, 5, 8),
        ("stack", 3, 5): (0, 12, 17, 6),
        ("stack", 5, 5): (0, 12, 17, 6),
        ("stack", 11, 5): (0, 12, 16, 6),
        ("stack", 13, 5): (0, 12, 7, 6),
        ("bounded", 1, 2): (10, 0, 2, 21),
        ("bounded", 3, 2): (7, 0, 5, 21),
        ("center", 3, 0): (0, 0, 18, 18),
        ("center", 5, 0): (0, 0, 18, 11),
        ("center", 5, 3): (12, 0, 6, 11),
        ("hidden", 1, 2): (11, 0, 4, 9),
        ("hidden", 6, 0): (0, 0, 11, 16),
        ("hidden", 6, 2): (11, 0, 11, 9),
        ("hidden", 7, 2): (0, 7, 11, 9),
        ("hidden", 18, 0): (0, 0, 15, 12),
        ("hidden", 22, 0): (0, 0, 13, 12),
        ("hidden", 24, 0): (0, 0, 15, 12),
        ("hidden", 25, 2): (6, 0, 9, 12),
        ("reveal", 3, 1): (3, 0, 15, 24),
        ("reveal", 5, 2): (9, 0, 6, 24),
        ("reveal", 7, 2): (9, 0, 6, 24),
        ("rows", 3, 4): (18, 0, 0, 21),
        ("rows", 5, 1): (17, 0, 9, 21),
        ("rows", 12, 1): (9, 0, 9, 16),
        ("rows", 13, 1): (11, 0, 9, 16),
        ("rows", 13, 2): (20, 0, 0, 16),
        ("rows", 15, 2): (18, 0, 4, 16),
        ("column", 9, 3): (1, 11, 6, 7),
        ("column", 12, 3): (1, 11, 6, 9),
        ("column", 13, 3): (1, 11, 6, 7),
        ("column", 17, 3): (0, 17, 0, 0),
        ("redraw", 3, 3): (-8388589, 0, 8388616, 25),
        ("redraw", 4, 3): (-8388588, 0, 8388615, 25),
        ("horizontal", 2, 1): (3, 0, 4, 25),
        ("horizontal", 7, 3): (0, 0, 3, 25),
        ("horizontal", 11, 2): (18, 0, 6, 25),
        ("horizontal", 13, 3): (24, 0, 3, 25),
        ("vertical", 2, 1): (11, 11, 4, 3),
        ("vertical", 5, 3): (24, 20, 3, 5),
        ("vertical", 7, 2): (21, 4, 6, 15),
        ("vertical", 11, 2): (21, 0, 6, 17),
        ("stretch", 2, 3): (20, 0, 7, 25),
        ("stretch", 3, 3): (15, 0, 12, 25),
        ("stretch", 5, 2): (6, 0, 6, 25),
        ("stretch", 7, 3): (0, 11, 27, 14),
        ("stretch", 9, 1): (0, 0, 27, 13),
        ("stretch", 13, 3): (19, 0, 9, 6),
        ("clip", 3, 3): (21, 0, 0, 18),
        ("clip", 5, 1): (24, 0, 0, 18),
        ("clip", 7, 1): (20, 0, 4, 18),
        ("clip", 9, 1): (24, 0, 0, 18),
        ("clip", 13, 2): (10, 0, 14, 15),
        ("rotate", 5, 0): (2, 3, 21, 20),
        ("rotate", 6, 0): (2, 3, 15, 20),
        ("rotate", 7, 3): (12, 15, 3, 5),
        ("rotate", 13, 3): (0, 14, 11, 6),
    }
    images = {}
    for i, frame in enumerate(frames):
        if frame.startswith("camera redraw "):
            _, _, edit, *action = frame.split()
            if action and int(action[0]) >= 6:
                width = 20 if edit == "wait" else 21
                if ref[i * stride + 35:(i + 1) * stride:4].count(255) != width * 11:
                    raise AssertionError(f"unexpected ColorRect width in {frame}")
            continue
        if not frame.startswith("camera box "):
            continue
        _, _, name, flags, *action = frame.split()
        step = int(action[0]) if action else 0
        data = views[frame]
        count = 2 + len(NESTED[name][-1]) if name in NESTED else {"hidden": 3, "stack": 6, "wrapper": 5}.get(name, 4)
        if name in RELEASE:
            count = 7
        elif name in LIMITS or name == "rejoin":
            count = 5
        if len(data) != 72 + 64 * count or struct.unpack_from("<I", data, 68) != (count,):
            raise AssertionError(f"missing box children in {frame}")
        for node, row in enumerate(struct.iter_unpack("<II14f", data[72:])):
            rect = expected.get((name, step, node))
            if row[0] != node or (rect and row[2:6] != rect):
                raise AssertionError(f"unexpected control {node} in {frame}: {row}")
        images[name, flags, step] = ref[i * stride + 32:(i + 1) * stride]
    for flags in ("0", "259"):
        for name, area in (("rtl-flow", 21), ("rtl-grid", 21), ("rtl-box", 72)):
            for step, red in ((7, 0), (8, area)):
                if images[name, flags, step][::4].count(255) != red:
                    raise AssertionError(f"unexpected red tile in {name} {flags} step {step}")
        for name in ("flow-row", "grid-row", "grid-column"):
            for step in range(4, 8):
                if images[name, flags, step][:4] != bytes((0, 255, 0, 255)):
                    raise AssertionError(f"shifted center tile in {name} {flags} step {step}")
        for step in range(4, 8):
            row = images["wrapper", flags, step][:128:4]
            if row != bytes(10) + bytes([255]) * 10 + bytes(12):
                raise AssertionError(f"unexpected wrapper alignment at {step} for {flags}")
        for step in range(2, 6):
            if images["stack", flags, step][2::4].count(255) != 17 * 6:
                raise AssertionError(f"unexpected lower rectangle at {step} for {flags}")
        # The one-pixel shrink is below the resize tolerance. Layout
        # moves the blue rectangle, retaining the previous drawing.
        for step, width in ((3, 29), (4, 30), (5, 30), (6, 29)):
            if images["redraw", flags, step][2::4].count(255) != width * 25:
                raise AssertionError(f"unexpected blue span at {step} for {flags}")
        for name, edits in EDITS.items():
            samples = set()
            visible = True
            for step in range(2 + 2 * len(edits)):
                if step >= 2 and step % 2 == 0:
                    op, target, value, _ = edits[step // 2 - 1]
                    if op == "visible" and (target == 0 or name == "wrapper"):
                        visible = bool(value)
                image = images[name, flags, step]
                if any(image) != visible:
                    raise AssertionError(f"unexpected visibility in {name} {flags} step {step}")
                if visible:
                    samples.add(image)
            if len(samples) < 4:
                raise AssertionError(f"missing box edits in {name} {flags}")
