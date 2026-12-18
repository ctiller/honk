"""FlowContainer wrapping, reversal, alignment and expansion probes."""
import struct

VIEWS = {
    "scale": ("FlowContainer", "scale=Vector2(0.75,0.75)\nlayout_direction=3\nreverse_fill=true", [
        ("reverse-fill", 0, 0, 0), ("vertical", 0, 1, 0), ("direction", 0, 2, 0),
        ("reverse-fill", 0, 1, 0), ("alignment", 0, 2, 0), ("size", 0, 20, 20)]),
    "rows": ("HFlowContainer", "", [
        ("alignment", 0, 1, 0), ("last-wrap", 0, 3, 0), ("size", 0, 22, 31),
        ("direction", 0, 3, 0), ("grid-gap", 0, 0, 0), ("reverse-fill", 0, 1, 0)]),
    "columns": ("VFlowContainer", "alignment=2\nreverse_fill=true\nlayout_direction=3", [
        ("last-wrap", 0, 2, 0), ("reverse-fill", 0, 0, 0), ("alignment", 0, 0, 0),
        ("visible", 1, 0, 0), ("grid-gap", 0, 1, -1), ("visible", 1, 1, 0)]),
    "turn": ("FlowContainer", "vertical=true\nlast_wrap_alignment=1\nalignment=1", [
        ("vertical", 0, 0, 0), ("minimum", 3, 14, 3), ("move", 4, 0, 0),
        ("vertical", 0, 1, 0), ("size", 0, 27, 26), ("grid-gap", 0, 0, 1)]),
    "expand": ("HFlowContainer", "theme_override_constants/h_separation=1", [
        ("size-flags", 1, 3, 4), ("size-flags", 2, 3, 1), ("maximum", 2, 6, 8),
        ("stretch-ratio", 1, 12, 0), ("size", 0, 21, 26), ("maximum", 0, 20, 17)]),
    "short": ("HFlowContainer", "alignment=2\nlast_wrap_alignment=1", [
        ("size", 0, 22, 25), ("last-wrap", 0, 2, 0), ("alignment", 0, 1, 0),
        ("last-wrap", 0, 3, 0), ("alignment", 0, 0, 0), ("last-wrap", 0, 0, 0)]),
}


COLUMNS = {
    "tile": ((19, 30), (-1, 11), [
        ("Flow", 1, 1, [(9, 3, 1, 1)]),
        ("VBox", 1, 4, [(4, 7, 1, 1), (10, 4, 1, 1)])]),
    "height": ((19, 30), (-1, 11), [
        ("Flow", 1, 4, [(3, 3, 1, 3), (9, 3, 1, 3)]),
        ("VBox", 4, 4, [(4, 7, 1, 1), (10, 4, 8, 1)]),
        ("HBox", 1, 3, [(10, 5, 1, 4), (7, 8, 3, 4)])]),
    "width": ((10, 20), (9, 13), [
        ("Flow", 8, 1, [(3, 9, 3, 4), (5, 4, 8, 4)]),
        ("VBox", 8, 3, [(2, 8, 8, 8), (10, 10, 1, 1)]),
        ("HBox", 3, 4, [(1, 2, 4, 4), (9, 6, 8, 1)])]),
}
LIMITS = [("maximum", 0, -1, 22), ("direction", 0, 3, 0), ("maximum", 0, 12, 19),
          ("visible", 1, 0, 0), ("visible", 1, 1, 0), ("maximum", 0, 17, 12)]


GRIDS = {
    "first": (1, (24, 14), (-1, 23), 3, 1, [
        ("Flow", 4, 3, (8, 3), (7, 5)), ("Grid", 4, 8, (7, 2), (2, 7)), ("VBox", 1, 4, (9, 3), (3, 4))]),
    "middle": (4, (22, 23), (26, -1), 2, 1, [
        ("VBox", 1, 3, (8, 5), (2, 5)), ("Flow", 1, 1, (2, 3), (8, 5)), ("Center", 1, 3, (9, 6), (8, 6))]),
    "last": (7, (13, 20), (15, 16), 2, 2, [
        ("Margin", 3, 1, (5, 9), (4, 5)), ("Center", 1, 3, (9, 2), (5, 9)), ("Flow", 1, 1, (7, 8), (6, 4))]),
}
REFLOW = [("maximum", 0, 18, 14), ("columns", 0, 2, 0), ("grid-gap", 0, 0, 1), ("columns", 0, 3, 0),
          ("maximum", 0, 13, 19), ("visible", 1, 0, 0), ("visible", 1, 1, 0), ("maximum", 0, -1, -1)]

NESTED = {
    "stack": ("VBox", (21, 8), (12, -1), 3, 4, "false", (3, 8), (-1, -1), 4,
              [(5, 7, 1, 3), (4, 9, 1, 3), (7, 3, 4, 1)]),
    "row": ("HBox", (20, 25), (25, -1), 3, 3, "true", (3, 8), (-1, 9), 3,
            [(6, 10, 4, 1), (6, 9, 3, 8), (5, 3, 3, 3)]),
    "margin": ("Margin", (13, 23), (12, 13), 2, 4, "false", (4, 8), (8, 9), 4,
               [(2, 2, 4, 3), (9, 4, 4, 3), (2, 4, 1, 1)]),
    "mirrored": ("Margin", (20, 11), (-1, -1), 3, 4, "false", (4, 1), (18, 9), 4,
                 [(9, 9, 3, 8), (4, 10, 3, 8), (6, 3, 3, 3)]),
    "pair": ("Flow", (26, 11), (12, 13), 2, 0, "false", (4, 3), (18, -1), 1,
             [(5, 3, 1, 8), (8, 6, 3, 1), (3, 10, 4, 1)]),
}
RETURN = [("remove", 1, 0, 0), ("vertical", 1, 1, 0), ("grid-gap", 1, 1, 0), ("add", 1, 0, 0),
          ("maximum", 0, 18, 15), ("direction", 0, 3, 0), ("remove", 1, 0, 0), ("vertical", 1, 0, 0),
          ("minimum", 2, 6, 10), ("add", 1, 0, 0), ("maximum", 0, 13, 14)]
RESIZE = [("maximum", 0, 18, 21), ("direction", 0, 3, 0), ("minimum", 2, 11, 7),
          ("maximum", 1, 15, 16), ("visible", 3, 0, 0), ("visible", 3, 1, 0),
          ("maximum", 0, -1, -1), ("maximum", 0, 9, 8)]


def write_flows(work):
    children = [(7, 4, 1, 4, "1,0,0"), (5, 8, 1, 1, "0,1,0"),
                (9, 6, 1, 8, "0,0,1"), (4, 3, 8, 1, "1,1,0"), (6, 4, 1, 1, "0,1,1")]
    for name, (kind, settings, _) in VIEWS.items():
        scene = f"""[gd_scene format=3]

[node name="Flow" type="{kind}"]
offset_left=2
offset_top=1
offset_right=27.5
offset_bottom=25.75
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
        (work / f"flow-{name}.tscn").write_text(scene, encoding="utf-8")

    for name, (kind, size, cap, direction, gap, vertical, flags, limit, across, sizes) in NESTED.items():
        constant = {"Margin": "margin_left", "Flow": "h_separation"}.get(kind, "separation")
        scene = f"""[gd_scene format=3]

[node name="Parent" type="{kind}Container"]
offset_right={size[0]}
offset_bottom={size[1]}
custom_maximum_size=Vector2{cap}
layout_direction={direction}
theme_override_constants/{constant}={gap}

[node name="Inner" type="FlowContainer" parent="."]
layout_mode=2
size_flags_horizontal={flags[0]}
size_flags_vertical={flags[1]}
custom_maximum_size=Vector2{limit}
vertical={vertical}
theme_override_constants/h_separation={across}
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
        (work / f"flow-{name}.tscn").write_text(scene, encoding="utf-8")

    colors = ("1,0,0", "0,1,0", "1,1,0", "0,0,1", "0,1,1", "1,0,1")
    for name, (size, cap, groups) in COLUMNS.items():
        scene = f"""[gd_scene format=3]
[node name="Parent" type="VBoxContainer"]
offset_right={size[0]}
offset_bottom={size[1]}
custom_maximum_size=Vector2{cap}
"""
        for i, (kind, x, y, tiles) in enumerate(groups):
            scene += f"""
[node name="Group{i}" type="{kind}Container" parent="."]
layout_mode=2
size_flags_horizontal={x}
size_flags_vertical={y}
"""
            for k, (w, h, a, b) in enumerate(tiles):
                scene += f"""
[node name="Item{k}" type="ColorRect" parent="Group{i}"]
layout_mode=2
custom_minimum_size=Vector2({w},{h})
size_flags_horizontal={a}
size_flags_vertical={b}
color=Color({colors[i * 2 + k]},1)
"""
        (work / f"flow-{name}.tscn").write_text(scene, encoding="utf-8")

    for name, (_, size, cap, direction, columns, groups) in GRIDS.items():
        scene = f"""[gd_scene format=3]
[node name="Parent" type="GridContainer"]
offset_right={size[0]}
offset_bottom={size[1]}
layout_direction={direction}
custom_maximum_size=Vector2{cap}
columns={columns}
"""
        for i, (kind, x, y, a, b) in enumerate(groups):
            scene += f"""
[node name="Group{i}" type="{kind}Container" parent="."]
layout_mode=2
size_flags_horizontal={x}
size_flags_vertical={y}
"""
            for k, minimum in enumerate((a, b)):
                scene += f"""
[node name="Item{k}" type="ColorRect" parent="Group{i}"]
layout_mode=2
custom_minimum_size=Vector2{minimum}
color=Color({colors[i * 2 + k]},1)
"""
        (work / f"flow-{name}.tscn").write_text(scene, encoding="utf-8")


def flow_edits():
    for name in COLUMNS:
        yield name, LIMITS, (0,)
    for name in GRIDS:
        yield name, REFLOW, (0,)
    for name, (_, _, edits) in VIEWS.items():
        yield name, edits, (0, 259)
    for name in NESTED:
        yield name, RESIZE if name in ('stack', 'row') else RETURN, (0,)


def add_flows(camera):
    wait = ("wait", 0, 0, 0)
    for name, edits, options in flow_edits():
        sequence = [wait]
        for edit in edits:
            sequence.extend((edit, wait))
        for flags in options:
            camera(f"flow {name} {flags}", flags | 128 | 32768, sequence, f"flow-{name}")


def check_flows(frames, views, ref, stride):
    expected = {
        ("tile", 1, 5): (0, 8, 19, 4),
        ("height", 1, 6): (0, 8, 10, 4),
        ("width", 1, 9): (10, 0, 4, 0),
        ("margin", 11, 0): (0, 0, 18, 4),
        ("mirrored", 21, 1): (5, 0, 6, 9),
        ("pair", 9, 1): (3, 0, 8, 10),
        ("first", 1, 6): (0, 6, 7, 1),
        ("middle", 11, 7): (18, 0, 0, 19),
        ("last", 9, 7): (16, 0, 2, 14),
        ("scale", 1, 1): (12.125, 13.5, 7, 4),
        ("scale", 5, 4): (-0.875, 10, 4, 3),
        ("scale", 9, 4): (4.125, 10, 4, 3),
        ("stack", 3, 0): (14, 0, 18, 16),
        ("stack", 9, 0): (14, 0, 18, 21),
        ("row", 1, 0): (11, 0, 23, 9),
        ("row", 15, 0): (11, 0, 23, 9),
        ("rows", 1, 1): (0, 2, 7, 4),
        ("rows", 2, 1): (4, 2, 7, 4),
        ("rows", 5, 5): (15, 22, 6, 4),
        ("rows", 13, 3): (1, 25, 9, 6),
        ("columns", 1, 3): (11, 3, 9, 6),
        ("columns", 5, 1): (18.5, 8, 7, 4),
        ("columns", 13, 5): (16.5, 17, 9, 4),
        ("turn", 2, 5): (4, 22, 6, 4),
        ("turn", 7, 1): (8, 2, 7, 4),
        ("turn", 9, 3): (11, 0, 14, 3),
        ("expand", 5, 2): (9, 0, 6, 8),
        ("expand", 7, 2): (9, 0, 6, 8),
        ("expand", 9, 1): (0, 2, 8, 4),
        ("expand", 11, 2): (15, 0, 6, 8),
        ("short", 1, 5): (8, 22, 6, 4),
        ("short", 5, 5): (10, 22, 6, 4),
        ("short", 9, 5): (13, 22, 6, 4),
        ("short", 11, 5): (11, 22, 6, 4),
    }
    # (first frame, line count) after each reflow, before the next edit.
    changes = {
        "tile": [(1, 1)],
        "height": [(1, 1), (7, 2), (13, 1)],
        "scale": [(1, 3), (4, 2), (13, 3)],
        "rows": [(1, 3), (11, 2)],
        "columns": [(1, 2), (11, 1)],
        "turn": [(1, 2), (2, 3), (7, 2)],
        "expand": [(1, 2), (13, 3)],
        "short": [(1, 3)],
        "stack": [(1, 2), (3, 1), (7, 2), (11, 1), (13, 2)],
        "row": [(1, 2), (11, 1), (13, 2)],
        "pair": [(1, 2), (9, 1), (21, 2)],
    }
    images = {}
    for i, frame in enumerate(frames):
        if not frame.startswith("camera flow "):
            continue
        _, _, name, flags, *action = frame.split()
        step = int(action[0]) if action else 0
        data = views[frame]
        count = 5 if name in NESTED else 10 if name in GRIDS or name in ("width", "height") else 6
        end = 72 + 64 * count
        total = 2 if name == "pair" else 1
        if len(data) != end + 4 + 8 * total or struct.unpack_from("<I", data, 68) != (count,):
            raise AssertionError(f"missing flow children in {frame}")
        flows, = struct.unpack_from("<I", data, end)
        if total == 2 and struct.unpack_from("<II", data, end + 4) != (0, int(step > 0)):
            raise AssertionError(f"unexpected parent line count in {frame}")
        index, actual = struct.unpack_from("<II", data, len(data) - 8)
        target = GRIDS[name][0] if name in GRIDS else int(name in NESTED or name in COLUMNS)
        wanted = 0
        for start, value in changes.get(name, [(1, 2)]):
            if step >= start:
                wanted = value
        if flows != total or index != target or actual != wanted:
            raise AssertionError(f"unexpected line count in {frame}")
        for node, row in enumerate(struct.iter_unpack("<II14f", data[72:end])):
            if name == "last" and step == 9 and node == 7 and row[13] != 23:
                raise AssertionError(f"unexpected right offset in {frame}")
            rect = expected.get((name, step, node))
            if row[0] != node or (rect and row[2:6] != rect):
                raise AssertionError(f"unexpected control {node} in {frame}: {row}")
        images[name, flags, step] = ref[i * stride + 32:(i + 1) * stride]
    for name, edits, options in flow_edits():
        for flags in options:
            if name == "tile":
                for step in (0, 1):
                    image = images[name, str(flags), step]
                    for y in range(18, 22):
                        start = y * 32 * 4
                        if image[start:start + 19 * 4] != bytes((0, 0, 255, 255)) * 19:
                            raise AssertionError("missing last tile in capped column")
            samples = {images[name, str(flags), step] for step in range(2 + 2 * len(edits))}
            if len(samples) < 4 or any(not any(image) for image in samples):
                raise AssertionError(f"missing flow edits in {name} {flags}")
