"""GridContainer probes for tracks, expansion, bounds and reflow."""
import struct

VIEWS = {
    "rows": ("", [("columns", 0, 2, 0), ("columns", 0, 3, 0),
                  ("direction", 0, 3, 0), ("grid-gap", 0, 0, -1),
                  ("grid-gap", 0, 1, 0), ("columns", 0, 7, 0)]),
    "limits": ("columns=2\ntheme_override_constants/h_separation=1",
               [("maximum", 1, 9, 8), ("maximum", 2, 12, 7),
                ("maximum", 3, 8, 10), ("maximum", 0, 19, 17),
                ("propagate", 0, 0, 0), ("size", 0, 27, 21)]),
    "order": ("columns=3\nlayout_direction=3\ntheme_override_constants/v_separation=-1",
              [("visible", 1, 0, 0), ("size-flags", 4, 1, 1), ("visible", 1, 1, 0),
               ("minimum", 2, 11, 6), ("size-flags", 5, 3, 3), ("columns", 0, 2, 0)]),
    "capped": ("columns=2\ntheme_override_constants/v_separation=1",
               [("maximum", 1, 7, 6), ("maximum", 2, 9, 5), ("maximum", 3, 7, 8),
                ("maximum", 5, 7, 6), ("size-flags", 4, 3, 3), ("direction", 0, 3, 0)]),
    "spare": ("columns=6\ntheme_override_constants/h_separation=1",
              [("size", 0, 27, 25), ("visible", 2, 0, 0), ("visible", 3, 0, 0),
               ("columns", 0, 4, 0), ("size-flags", 4, 3, 3), ("grid-gap", 0, 0, 0)]),
}


# Capture a changed column minimum before and after the grid redistributes
# inherited limits. The margin parent reads the desired size directly.
NESTED = {
    "column": ("VBoxContainer", 12, 19, (25, -1), "", (-1, -1), 3,
               [(5, 3, 4, 3), (3, 9, 3, 3), (2, 6, 3, 8)]),
    "outer": ("GridContainer", 10, 17, (-1, 19), "columns=2", (8, -1), 4,
              [(9, 8, 4, 3), (7, 10, 1, 1), (3, 3, 3, 8)]),
    "margin": ("MarginContainer", 24, 17, (25, 19), "theme_override_constants/margin_left=4",
               (-1, 15), 3, [(9, 9, 3, 1), (5, 7, 3, 8), (8, 5, 4, 8)]),
}
RESIZE = [("maximum", 0, 18, 21), ("direction", 0, 3, 0), ("minimum", 2, 11, 7),
          ("maximum", 1, 15, 16), ("visible", 3, 0, 0), ("visible", 3, 1, 0)]


INNER_EDITS = [("columns", 2, 2, 0), ("wait", 0, 0, 0), ("grid-gap", 2, 0, 2),
               ("maximum", 0, 15, 15), ("columns", 2, 1, 0), ("maximum", 0, 19, -1),
               ("columns", 2, 2, 0)]
FLIP = [("columns", 2, 2, 0), ("direction", 0, 2, 0), ("wait", 0, 0, 0)]
SIBLING_LIMIT = [("maximum", 0, 16, -1), ("wait", 0, 0, 0)]
PAIR_EDITS = [("maximum", 0, 18, 19), ("maximum", 0, 22, 12), ("maximum", 0, -1, -1),
              ("maximum", 0, 15, 14), ("columns", 4, 2, 0), ("direction", 0, 3, 0),
              ("maximum", 0, 23, 23)]
MIX_EDITS = [("visible", 1, 0, 0), ("visible", 1, 1, 0), ("maximum", 0, 18, 22),
             ("columns", 0, 2, 0), ("direction", 0, 3, 0), ("visible", 4, 0, 0),
             ("visible", 4, 1, 0), ("maximum", 0, -1, -1)]
CAP_WIDTH = [("maximum", 0, 21, 16), ("maximum", 0, 24, 16), ("maximum", 0, -1, 16)]
TRACK_EDITS = {
    "collapse": CAP_WIDTH,
    "preserve": CAP_WIDTH,
    "box-return": [("remove", 1, 0, 0), ("add", 1, 0, 0), ("wait", 0, 0, 0), ("maximum", 0, 22, 20)],
    "trio": [("maximum", 0, 16, 20), ("direction", 0, 3, 0), ("wait", 0, 0, 0)],
    "retain": [("visible", 1, 0, 0), ("visible", 2, 0, 0), ("size-flags", 3, 1, 3)],
    "child-box": [("maximum", 0, -1, 14), ("wait", 0, 0, 0)],
    "child-grid": [("columns", 0, 2, 0), ("grid-gap", 0, 0, 1), ("wait", 0, 0, 0)],
    "mixed": MIX_EDITS,
    "hidden": MIX_EDITS,
    "siblings": PAIR_EDITS,
    "tiles": PAIR_EDITS,
    "pair": SIBLING_LIMIT,
    "pair-grid": SIBLING_LIMIT,
    "pair-fill": SIBLING_LIMIT,
    "flip-center": FLIP,
    "flip-fill": FLIP,
    "flip": [("direction", 0, 3, 0), ("wait", 0, 0, 0)],
    "center": INNER_EDITS,
    "fill": INNER_EDITS,
    "outer-limit": [("maximum", 0, 18, -1), ("wait", 0, 0, 0)],
    "regap": [("remove", 1, 0, 0), ("grid-gap", 1, 0, 2), ("add", 1, 0, 0), ("wait", 0, 0, 0)],
    "reflow": [("remove", 1, 0, 0), ("columns", 1, 2, 0), ("add", 1, 0, 0), ("wait", 0, 0, 0)],
    "return": [("remove", 1, 0, 0), ("add", 1, 0, 0)],
    "height": [("maximum", 0, -1, 14), ("maximum", 0, -1, 19), ("wait", 0, 0, 0)],
    "narrow": [("columns", 1, 2, 0), ("wait", 0, 0, 0)],
    "gap": [("columns", 1, 2, 0), ("grid-gap", 1, 0, 2), ("wait", 0, 0, 0)],
}


def write_grids(work):
    (work / "grid-box-return.tscn").write_text("""[gd_scene format=3]
[node name="Parent" type="GridContainer"]
offset_right=28
offset_bottom=25
custom_maximum_size=Vector2(16,16)
[node name="Inner" type="HBoxContainer" parent="."]
layout_mode=2
size_flags_horizontal=1
size_flags_vertical=4
[node name="A" type="ColorRect" parent="Inner"]
layout_mode=2
custom_minimum_size=Vector2(7,2)
color=Color(0,1,0,1)
[node name="B" type="ColorRect" parent="Inner"]
layout_mode=2
custom_minimum_size=Vector2(7,9)
color=Color(1,1,0,1)
[node name="Other" type="ColorRect" parent="."]
layout_mode=2
custom_minimum_size=Vector2(9,9)
""", encoding="utf-8")
    (work / "grid-trio.tscn").write_text("""[gd_scene format=3]

[node name="Parent" type="HBoxContainer"]
offset_right=14
offset_bottom=15

[node name="G0" type="GridContainer" parent="."]
[node name="C1" type="ColorRect" parent="G0"]
custom_minimum_size=Vector2(8,10)

[node name="G1" type="GridContainer" parent="."]
columns=2
[node name="C0" type="ColorRect" parent="G1"]
custom_minimum_size=Vector2(7,9)
[node name="C1" type="ColorRect" parent="G1"]
custom_minimum_size=Vector2(7,3)

[node name="G2" type="GridContainer" parent="."]
[node name="C1" type="ColorRect" parent="G2"]
custom_minimum_size=Vector2(11,8)
""", encoding="utf-8")
    children = [(3, 3, 3, 3, "1,0,0"), (2, 4, 3, 1, "0,1,0"),
                (4, 5, 3, 3, "0,0,1"), (2, 2, 8, 4, "1,1,0"), (2, 3, 1, 1, "0,1,1")]
    for name, (settings, _) in VIEWS.items():
        scene = f"""[gd_scene format=3]

[node name="Grid" type="GridContainer"]
offset_left=2
offset_top=1
offset_right=29.75
offset_bottom=27.25
{settings}
"""
        for i, (w, h, x, y, color) in enumerate(children):
            scene += f"""
[node name="Tile{i}" type="ColorRect" parent="."]
layout_mode=2
custom_minimum_size=Vector2({w},{h})
size_flags_horizontal={x}
size_flags_vertical={y}
color=Color({color},1)
"""
        (work / f"grid-{name}.tscn").write_text(scene, encoding="utf-8")

    for name, (kind, width, height, cap, props, limit, flag, sizes) in NESTED.items():
        scene = f"""[gd_scene format=3]

[node name="Parent" type="{kind}"]
offset_right={width}
offset_bottom={height}
custom_maximum_size=Vector2{cap}
layout_direction=3
{props}

[node name="Inner" type="GridContainer" parent="."]
layout_mode=2
size_flags_horizontal={flag}
size_flags_vertical=3
custom_maximum_size=Vector2{limit}
"""
        for i, (w, h, x, y) in enumerate(sizes):
            scene += f"""
[node name="Child{i}" type="ColorRect" parent="{'Inner' if i < 2 else '.'}"]
layout_mode=2
custom_minimum_size=Vector2({w},{h})
size_flags_horizontal={x}
size_flags_vertical={y}
color=Color({children[i][-1]},1)
"""
        (work / f"grid-{name}.tscn").write_text(scene, encoding="utf-8")

    # Moving the third child to the second row changes the minimum
    # during the sort. With only two children, a gap edit changes it.
    for name in ("narrow", "gap"):
        scene = """[gd_scene format=3]

[node name="Parent" type="HBoxContainer"]
offset_right=14
offset_bottom=17
custom_maximum_size=Vector2(14,-1)
layout_direction=3

[node name="W" type="GridContainer" parent="."]
layout_mode=2
columns=3

[node name="X" type="ColorRect" parent="W"]
layout_mode=2
custom_minimum_size=Vector2(9,4)
size_flags_horizontal=1

[node name="Y" type="ColorRect" parent="W"]
layout_mode=2
custom_minimum_size=Vector2(9,2)
color=Color(1,0,1,1)"""
        if name == "narrow":
            scene += """

[node name="T" type="ColorRect" parent="W"]
layout_mode=2
custom_minimum_size=Vector2(1,2)"""
        scene += """

[node name="A" type="ColorRect" parent="."]
layout_mode=2
custom_minimum_size=Vector2(1,2)
"""
        (work / f"grid-{name}.tscn").write_text(scene, encoding="utf-8")

    # On reentry the grid follows the expanding sibling. Also start
    # in that order and vary the outer limit without moving children.
    parent = """[gd_scene format=3]

[node name="Parent" type="VBoxContainer"]
offset_right=17
offset_bottom=24
custom_maximum_size=Vector2(-1,19)

"""
    grid = """[node name="W" type="GridContainer" parent="."]
layout_mode=2
size_flags_vertical=8

[node name="A" type="ColorRect" parent="W"]
layout_mode=2
custom_minimum_size=Vector2(8,6)

[node name="B" type="ColorRect" parent="W"]
layout_mode=2
custom_minimum_size=Vector2(7,7)
size_flags_vertical=3
color=Color(0,1,0,1)

"""
    sibling = """[node name="Other" type="ColorRect" parent="."]
layout_mode=2
custom_minimum_size=Vector2(1,7)
size_flags_vertical=3

"""
    (work / "grid-return.tscn").write_text(parent + grid + sibling, encoding="utf-8")
    (work / "grid-height.tscn").write_text(parent + sibling + grid, encoding="utf-8")

    # The grid reenters after its sibling. Its second tile reports
    # the new track limit before the parent fits the grid again.
    for name, columns in (("regap", 2), ("reflow", 1)):
        scene = f"""[gd_scene format=3]

[node name="Parent" type="HBoxContainer"]
offset_right=20
offset_bottom=20
custom_maximum_size=Vector2(20,-1)

[node name="W" type="GridContainer" parent="."]
layout_mode=2
columns={columns}
size_flags_horizontal=4

[node name="A" type="ColorRect" parent="W"]
layout_mode=2
custom_minimum_size=Vector2(8,3)

[node name="B" type="ColorRect" parent="W"]
layout_mode=2
custom_minimum_size=Vector2(9,6)
color=Color(1,0,0,1)

[node name="Other" type="ColorRect" parent="."]
layout_mode=2
custom_minimum_size=Vector2(3,9)
"""
        (work / f"grid-{name}.tscn").write_text(scene, encoding="utf-8")

    # The parent offers its entire width before measuring dirty
    # tracks, then reduces the second column to its remaining share.
    for name, flags, cap, columns in (("center", 4, 18, 1), ("fill", 1, 18, 1), ("outer-limit", 4, -1, 2)):
        scene = f"""[gd_scene format=3]

[node name="Parent" type="GridContainer"]
offset_right=18
offset_bottom=29
columns=2
layout_direction=3
custom_maximum_size=Vector2({cap},-1)

[node name="Other" type="ColorRect" parent="."]
layout_mode=2
custom_minimum_size=Vector2(8,6)

[node name="G" type="GridContainer" parent="."]
layout_mode=2
size_flags_horizontal={flags}
columns={columns}

[node name="A" type="ColorRect" parent="G"]
layout_mode=2
custom_minimum_size=Vector2(5,6)

[node name="B" type="ColorRect" parent="G"]
layout_mode=2
custom_minimum_size=Vector2(8,5)
"""
        (work / f"grid-{name}.tscn").write_text(scene, encoding="utf-8")

    (work / "grid-flip.tscn").write_text("""[gd_scene format=3]

[node name="Parent" type="GridContainer"]
offset_right=13
offset_bottom=12
columns=2
custom_maximum_size=Vector2(13,-1)

[node name="Other" type="ColorRect" parent="."]
layout_mode=2
custom_minimum_size=Vector2(6,5)

[node name="G" type="GridContainer" parent="."]
layout_mode=2
size_flags_horizontal=4
columns=2

[node name="A" type="ColorRect" parent="G"]
layout_mode=2
custom_minimum_size=Vector2(6,4)
color=Color(1,0,0,1)

[node name="B" type="ColorRect" parent="G"]
layout_mode=2
custom_minimum_size=Vector2(6,2)
""", encoding="utf-8")

    # Even an empty grid can notify the parent before the next grid.
    for name, flags in (("pair", 4), ("pair-grid", 4), ("pair-fill", 1)):
        kind = "HBoxContainer" if name == "pair" else "GridContainer"
        columns = "" if name == "pair" else "columns=2"
        scene = f"""[gd_scene format=3]

[node name="Parent" type="{kind}"]
offset_right=20
offset_bottom=23
{columns}

[node name="One" type="GridContainer" parent="."]
layout_mode=2
custom_minimum_size=Vector2(8,5)

[node name="Two" type="GridContainer" parent="."]
layout_mode=2
columns=2
size_flags_horizontal={flags}

[node name="A" type="ColorRect" parent="Two"]
layout_mode=2
custom_minimum_size=Vector2(9,3)

[node name="B" type="ColorRect" parent="Two"]
layout_mode=2
custom_minimum_size=Vector2(2,8)
size_flags_horizontal=1
color=Color(1,1,0,1)
"""
        (work / f"grid-{name}.tscn").write_text(scene, encoding="utf-8")

    for name, kind, width, height, direction, cap, flags, sizes in (
        ("collapse", "GridContainer", 20, 24, 2, (-1, 16), [(1, 1), (4, 1)], [(11, 10), (2, 9), (5, 10), (10, 5)]),
        ("preserve", "GridContainer", 20, 24, 2, (-1, 16), [(8, 1), (4, 1)], [(3, 3), (9, 7), (6, 9), (9, 3)]),
        ("siblings", "HBoxContainer", 21, 24, 3, (15, -1), [(3, 4), (3, 8)], [(6, 5), (6, 9), (4, 2), (3, 4)]),
        ("tiles", "GridContainer", 18, 16, 2, (15, 16), [(8, 3), (3, 1)], [(3, 5), (4, 8), (9, 7), (2, 3)]),
    ):
        scene = f"""[gd_scene format=3]

[node name="Parent" type="{kind}"]
offset_right={width}
offset_bottom={height}
layout_direction={direction}
custom_maximum_size=Vector2{cap}
"""
        if kind == "GridContainer":
            scene += "columns=2\n"
        for i, (x, y) in enumerate(flags):
            scene += f"""
[node name="G{i}" type="GridContainer" parent="."]
layout_mode=2
columns={2 if cap[0] < 0 else i + 1}
size_flags_horizontal={x}
size_flags_vertical={y}
"""
            if cap[0] < 0 and i == 0:
                scene += "custom_maximum_size=Vector2(16,16)\n"
            for k in range(2):
                w, h = sizes[2 * i + k]
                scene += f"""
[node name="C{k}" type="ColorRect" parent="G{i}"]
layout_mode=2
custom_minimum_size=Vector2({w},{h})
color=Color({children[2 * i + k][-1]},1)
"""
        (work / f"grid-{name}.tscn").write_text(scene, encoding="utf-8")

    # The outer height cap reaches the nested box before its own
    # children share it. Reflow can also grow the root's offsets.
    for name, width, height, cap, siblings, kind, props, sizes in (
        ("retain", 15, 19, (23, 24), [(8, 14, 1, 1), (10, 9, 1, 3)], "HBoxContainer",
         "size_flags_vertical=4", [(22, 8)]),
        ("child-box", 13, 16, (-1, 16), [(8, 7, 1, 1)], "VBoxContainer",
         "size_flags_vertical=4", [(9, 3), (2, 6), (4, 2)]),
        ("child-grid", 20, 14, (-1, 17), [(3, 4, 3, 1), (8, 2, 1, 3)], "GridContainer",
         "columns=3\nsize_flags_horizontal=8\nsize_flags_vertical=8", [(7, 5), (8, 2), (5, 8)]),
    ):
        scene = f"""[gd_scene format=3]

[node name="Parent" type="GridContainer"]
offset_right={width}
offset_bottom={height}
custom_maximum_size=Vector2{cap}
"""
        for i, (w, h, x, y) in enumerate(siblings):
            scene += f"""
[node name="First{i}" type="ColorRect" parent="."]
layout_mode=2
custom_minimum_size=Vector2({w},{h})
size_flags_horizontal={x}
size_flags_vertical={y}
"""
        scene += f"""
[node name="Inner" type="{kind}" parent="."]
layout_mode=2
{props}
"""
        for i, (w, h) in enumerate(sizes):
            scene += f"""
[node name="Child{i}" type="ColorRect" parent="Inner"]
layout_mode=2
custom_minimum_size=Vector2({w},{h})
"""
        (work / f"grid-{name}.tscn").write_text(scene, encoding="utf-8")

    for name, w, h, cap, groups in (
        ("mixed", 19, 29, (-1, 23), [("Center", 8, 8, (2, 3), (9, 5)), ("Grid", 8, 8, (9, 4), (7, 4)),
                                    ("Margin", 8, 3, (5, 8), (5, 4))]),
        ("hidden", 26, 18, (26, 16), [("VBox", 3, 8, (3, 3), (4, 9)), ("HBox", 1, 4, (8, 5), (5, 7)),
                                     ("HBox", 3, 8, (2, 8), (6, 4))]),
    ):
        scene = f"""[gd_scene format=3]

[node name="Parent" type="GridContainer"]
offset_right={w}
offset_bottom={h}
layout_direction=3
custom_maximum_size=Vector2{cap}
columns=2
"""
        for i, (kind, x, y, a, b) in enumerate(groups):
            scene += f"""
[node name="G{i}" type="{kind}Container" parent="."]
layout_mode=2
size_flags_horizontal={x}
size_flags_vertical={y}
"""
            for k, size in enumerate((a, b)):
                scene += f"""
[node name="C{k}" type="ColorRect" parent="G{i}"]
layout_mode=2
custom_minimum_size=Vector2{size}
color=Color({children[(i * 2 + k) % 5][-1]},1)
"""
        (work / f"grid-{name}.tscn").write_text(scene, encoding="utf-8")


def grid_edits():
    for name, (_, edits) in VIEWS.items():
        yield name, edits, (0, 259)
    for name in NESTED:
        yield name, RESIZE, (0,)
    for name, edits in TRACK_EDITS.items():
        yield name, edits, (0,)


def add_grids(camera):
    wait = ("wait", 0, 0, 0)
    for name, edits, options in grid_edits():
        sequence = [wait]
        for edit in edits:
            sequence.extend((edit, wait))
        for flags in options:
            scene = name.removeprefix("flip-")
            camera(f"grid {name} {flags}", flags | 128, sequence, f"grid-{scene}")


def check_grids(frames, views, ref, stride):
    expected = {
        ("collapse", 3, 6): (5, 0, 0, 10),
        ("preserve", 3, 6): (5, 0, 1, 9),
        ("box-return", 5, 3): (11, 0, 7, 3),
        ("box-return", 7, 3): (11, 0, 7, 3),
        ("trio", 4, 5): (-8, 0, 4, 9),
        ("trio", 5, 5): (-4, 0, 0, 9),
        ("trio", 7, 5): (-4, 0, 0, 9),
        ("retain", 5, 0): (0, 0, 22, 19),
        ("retain", 7, 4): (0, 0, 22, 19),
        ("mixed", 7, 4): (-4, 0, 5, 12),
        ("hidden", 3, 8): (11, 0, 0, 8),
        ("child-box", 3, 4): (0, 7, 9, 3),
        ("child-box", 5, 5): (0, 14, 9, 2),
        ("siblings", 9, 3): (0, 9, 0, 9),
        ("tiles", 3, 4): (8, 0, 10, 17),
        ("pair", 3, 4): (8, 0, 0, 8),
        ("pair", 5, 4): (8, 0, 0, 8),
        ("pair-grid", 3, 2): (17, 0, 4, 8),
        ("pair-grid", 5, 4): (8, 0, 0, 8),
        ("flip", 3, 2): (-2, 0, 3, 5),
        ("flip", 5, 4): (-4, 0, 0, 4),
        ("flip-center", 5, 2): (13, 0, 6, 6),
        ("outer-limit", 3, 2): (-6, 0, 6, 6),
        ("outer-limit", 5, 4): (-3, 0, 0, 6),
        ("center", 3, 2): (-6, 0, 6, 6),
        ("center", 5, 4): (-9, 0, 6, 6),
        ("fill", 3, 4): (-3, 0, 0, 6),
        ("center", 9, 2): (-6, 0, 3, 6),
        ("center", 15, 4): (-7, 0, 7, 6),
        ("regap", 7, 3): (10, 0, 3, 6),
        ("regap", 9, 3): (10, 0, 3, 6),
        ("reflow", 7, 3): (12, 0, 1, 6),
        ("reflow", 9, 3): (12, 0, 1, 6),
        ("return", 5, 3): (0, 10, 8, 7),
        ("height", 3, 4): (0, 7, 8, 0),
        ("height", 5, 4): (0, 10, 8, 0),
        ("narrow", 3, 3): (-4, 0, 0, 4),
        ("narrow", 5, 3): (-4, 0, 0, 4),
        ("gap", 5, 3): (-2, 0, 0, 4),
        ("gap", 7, 3): (-2, 0, 0, 4),
        ("column", 7, 1): (0, 0, 12, 20),
        ("column", 9, 0): (20, 0, 12, 21),
        ("outer", 7, 0): (17, 0, 15, 21),
        ("margin", 3, 0): (8, 0, 13, 20),
        ("rows", 1, 2): (0, 7, 27, 4),
        ("rows", 2, 0): (2, 1, 27.75, 33),
        ("rows", 3, 0): (2, 1, 27.75, 26.25),
        ("rows", 3, 2): (16, 0, 11, 8),
        ("rows", 7, 1): (20, 0, 7, 19),
        ("rows", 11, 2): (8, 0, 10, 23),
        ("limits", 5, 2): (14, 0, 12, 7),
        ("limits", 9, 3): (0, 8, 8, 5),
        ("order", 3, 2): (18, 0, 9, 24),
        ("order", 9, 1): (23, 0, 4, 24),
        ("order", 11, 2): (8, 0, 11, 14),
        ("capped", 5, 3): (0, 5, 12, 15),
        ("capped", 9, 5): (0, 21, 7, 3),
        ("capped", 13, 4): (0, 5, 16, 15),
        ("spare", 1, 1): (0, 0, 5, 26),
        ("spare", 9, 1): (0, 0, 11, 25),
        ("spare", 13, 1): (0, 0, 9, 25),
    }
    images = {}
    for i, frame in enumerate(frames):
        if not frame.startswith("camera grid "):
            continue
        _, _, name, flags, *action = frame.split()
        step = int(action[0]) if action else 0
        data = views[frame]
        count = 6 if name in VIEWS or name in ("narrow", "child-box") else 5
        if name in ("siblings", "tiles", "child-grid", "collapse", "preserve"):
            count = 7
        if name == "trio":
            count = 8
        if name in ("mixed", "hidden"):
            count = 10
        if len(data) != 72 + 64 * count or struct.unpack_from("<I", data, 68) != (count,):
            raise AssertionError(f"missing grid children in {frame}")
        for node, row in enumerate(struct.iter_unpack("<II14f", data[72:])):
            if name == "retain" and node == 0 and step == 3 and (row[13], row[15]) != (15, 19):
                raise AssertionError(f"changed original offsets in {frame}")
            if name == "child-grid" and node == 0 and step == 3 and (row[13], row[15]) != (40, 16):
                raise AssertionError(f"wrong reflow offsets in {frame}")
            if name == "tiles" and node == 4 and step == 3 and row[13] != 23:
                raise AssertionError(f"wrong sibling grid offset in {frame}")
            if name == "pair-fill" and node == 2 and step in (3, 5) and row[13] != 27:
                raise AssertionError(f"wrong second grid offset in {frame}")
            if name == "flip-fill" and node == 2 and step in (5, 7) and row[13] != 21:
                raise AssertionError(f"wrong left-to-right grid offset in {frame}")
            if name == "fill" and node == 2 and step in (3, 5) and row[13] != 29:
                raise AssertionError(f"wrong filled grid right offset in {frame}")
            rect = expected.get((name, step, node))
            if row[0] != node or (rect and row[2:6] != rect):
                raise AssertionError(f"unexpected control {node} in {frame}: {row}")
        images[name, flags, step] = ref[i * stride + 32:(i + 1) * stride]
    for name, edits, options in grid_edits():
        for flags in options:
            samples = {images[name, str(flags), step] for step in range(2 + 2 * len(edits))}
            if name in ("gap", "narrow") and any(image[14 * 4] for image in samples):
                raise AssertionError(f"zero-width cell drew at (14,0) in {name}")
            if name in ("regap", "reflow") and any(images[name, str(flags), k][20 * 4] for k in range(6, 10)):
                raise AssertionError(f"reattached tile drew past its maximum in {name}")
            if name == "box-return" and any(images[name, str(flags), k][(13 * 32 + x) * 4] != 255
                                             for k in range(4, 8) for x in (16, 17)):
                raise AssertionError("missing yellow tile after box reentry")
            if name == "trio" and any(images[name, str(flags), k][30 * 4] for k in range(5, 8)):
                raise AssertionError("collapsed middle grid drew at (30,0)")
            if name == "collapse" and any(images[name, str(flags), k][27 * 4:28 * 4] != bytes(4) for k in (2, 3)):
                raise AssertionError("collapsed last tile drew at (27,0)")
            if name == "retain" and any(images[name, str(flags), 7][19 * 32 * 4:]):
                raise AssertionError("grid drew below the original height")
            required = 2 if name in TRACK_EDITS else 4
            if len(samples) < required or any(not any(image) for image in samples):
                raise AssertionError(f"missing grid edits in {name} {flags}")
