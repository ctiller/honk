"""CenterContainer and MarginContainer on a 32 by 32 viewport."""
import struct

if __package__:
    from .aspect_cases import add_aspects, check_aspects, write_aspects
    from .box_cases import add_boxes, check_boxes, write_boxes
    from .direction_cases import add_directions, check_directions, write_directions
    from .grid_cases import add_grids, check_grids, write_grids
    from .flow_cases import add_flows, check_flows, write_flows
else:
    from aspect_cases import add_aspects, check_aspects, write_aspects
    from box_cases import add_boxes, check_boxes, write_boxes
    from direction_cases import add_directions, check_directions, write_directions
    from grid_cases import add_grids, check_grids, write_grids
    from flow_cases import add_flows, check_flows, write_flows

MARGINS = """theme_override_constants/margin_left = 3
theme_override_constants/margin_top = 2
theme_override_constants/margin_right = 1
theme_override_constants/margin_bottom = 4"""

# Outer class, extra properties, inner class, extra properties, edits.
# Each edit is followed by a read on the next frame after deferred layout.
CASES = {
    "center": ("CenterContainer", "", "Control", "", [
        ("size", 0, 19, 17), ("visible", 1, 0, 0), ("direction", 0, 3, 0),
        ("visible", 1, 1, 0), ("size", 0, 8, 9)]),
    "origin": ("CenterContainer", "use_top_left = true", "Control", "", [
        ("top-left", 0, 0, 0), ("size", 0, 9, 8), ("top-left", 0, 1, 0),
        ("minimum", 2, 12, 6), ("top-left", 0, 0, 0)]),
    "margin": ("MarginContainer", MARGINS, "Control", "", [
        ("size-flags", 2, 8, 4), ("margin", 0, 0, -1), ("margin", 0, 3, 7),
        ("size-flags", 2, 3, 0), ("margin", 0, 1, 1)]),
    "rtl": ("MarginContainer", MARGINS + "\nlayout_direction = 3", "Control", "layout_direction = 2", [
        ("size-flags", 2, 0, 4), ("size-flags", 2, 8, 0), ("direction", 0, 2, 0),
        ("size", 0, 19, 17), ("size-flags", 2, 4, 8)]),
    "nested": ("CenterContainer", "", "MarginContainer", "theme_override_constants/margin_left = 2", [
        ("minimum", 3, 14, 9), ("margin", 2, 1, 3), ("direction", 0, 3, 0),
        ("size-flags", 3, 8, 4), ("visible", 3, 0, 0)]),
    "bounds": ("MarginContainer", MARGINS, "CenterContainer", "custom_maximum_size = Vector2(10, 8)", [
        ("minimum", 3, 15, 10), ("maximum", 2, 8, 6), ("propagate", 2, 0, 0),
        ("maximum", 3, 5, 4)]),
    "order": ("CenterContainer", "", "MarginContainer", "rotation = 0.25\nscale = Vector2(2, 2)", [
        ("position", 1, 2, 8), ("move", 1, 0, 0), ("move", 2, 0, 0), ("remove", 1, 0, 0),
        ("add", 1, 0, 0), ("move", 1, 0, 0)]),
    "detached": ("MarginContainer", "custom_maximum_size = Vector2(10, 19)\ntheme_override_constants/margin_top = 6\ntheme_override_constants/margin_bottom = 6",
                 "MarginContainer", "theme_override_constants/margin_top = -3", [
        ("remove", 2, 0, 0), ("minimum", 3, 15, 14), ("add", 2, 0, 0)]),
    "hidden": ("MarginContainer", "clip_contents = true", "CenterContainer", "visible = false", [
        ("visible", 2, 1, 0), ("reparent", 3, 0, 0), ("reparent", 3, 2, 0),
        ("size", 0, 15, 14), ("visible", 2, 0, 0)]),
    "cache": ("MarginContainer", MARGINS + "\ncustom_maximum_size = Vector2(9, 8)", "Control", "visible = false", [
        ("margin", 0, 0, 4), ("maximum", 0, 8, 7)]),
}


TEXTURE_EDITS = [("texture", 1, 2, 0), ("texture", 1, -1, 0), ("texture", 1, 3, 0)]
LIVE = {
    "swap-center": TEXTURE_EDITS,
    "swap-margin": TEXTURE_EDITS,
    "request": [("size-flags", 1, 0, 1), ("size-flags", 1, 8, 1), ("size", 0, 11, 8)],
    "show": [("margin", 0, 0, 3), ("visible", 0, 0, 0), ("visible", 0, 1, 0)],
}

NESTED = {
    "growth": [("minimum", 3, 17, 15), ("maximum", 1, 9, 5)],
    "transfer": [("reparent", 2, 1, 1), ("reparent", 2, 0, 1)],
    "reattach": [("minimum", 3, 18, 13), ("maximum", 0, 17, 13), ("margin", 0, 0, -2),
                 ("remove", 1, 0, 0), ("add", 1, 0, 0)],
}


def write_containers(work):
    write_aspects(work)
    write_boxes(work)
    write_directions(work)
    write_grids(work)
    write_flows(work)
    (work / "container-reattach.tscn").write_text("""[gd_scene format=3]
[node name="Root" type="MarginContainer"]
offset_right = 20
offset_bottom = 7
theme_override_constants/margin_bottom = 4
propagate_maximum_size = false
[node name="Inner" type="MarginContainer" parent="."]
size_flags_horizontal = 8
theme_override_constants/margin_left = -5
custom_maximum_size = Vector2(10, 12)
[node name="Leaf" type="CenterContainer" parent="Inner"]
propagate_maximum_size = false
[node name="Ink" type="ColorRect" parent="Inner/Leaf"]
custom_minimum_size = Vector2(12, 8)
""", encoding="utf-8")
    (work / "container-growth.tscn").write_text("""[gd_scene format=3]
[node name="Root" type="MarginContainer"]
clip_contents = true
[node name="Panel" type="MarginContainer" parent="."]
[node name="Slot" type="CenterContainer" parent="Panel"]
propagate_maximum_size = false
[node name="Ink" type="ColorRect" parent="Panel/Slot"]
""", encoding="utf-8")
    (work / "container-transfer.tscn").write_text("""[gd_scene format=3]
[node name="Root" type="Control"]
[node name="Panel" type="CenterContainer" parent="."]
custom_maximum_size = Vector2(5, -1)
[node name="Slot" type="CenterContainer" parent="."]
[node name="Ink" type="ColorRect" parent="Slot"]
custom_minimum_size = Vector2(12, 8)
""", encoding="utf-8")
    for name, kind in (("swap-center", "CenterContainer"), ("swap-margin", "MarginContainer")):
        (work / f"container-{name}.tscn").write_text(f"""[gd_scene format=3]
[ext_resource type="Texture2D" path="res://art/grid.png" id="grid"]
[ext_resource type="Texture2D" path="res://art/tile.png" id="tile"]

[node name="Panel" type="{kind}"]
offset_right = 22
offset_bottom = 20

[node name="Image" type="TextureRect" parent="."]
layout_mode = 2
size_flags_horizontal = 4
size_flags_vertical = 4
texture = ExtResource("grid")

[node name="Tile" type="TextureRect" parent="."]
visible = false
layout_mode = 2
texture = ExtResource("tile")

[node name="Grid" type="TextureRect" parent="."]
visible = false
layout_mode = 2
texture = ExtResource("grid")
""", encoding="utf-8")
    (work / "container-request.tscn").write_text("""[gd_scene format=3]
[node name="Panel" type="MarginContainer"]
offset_right = 26
offset_bottom = 22

[node name="Inner" type="MarginContainer" parent="."]
size_flags_horizontal = 4

[node name="Center" type="CenterContainer" parent="Inner"]
custom_maximum_size = Vector2(5, 15)
propagate_maximum_size = false

[node name="Ink" type="ColorRect" parent="Inner/Center"]
custom_minimum_size = Vector2(16, 9)
""", encoding="utf-8")
    (work / "container-show.tscn").write_text("""[gd_scene format=3]
[node name="Panel" type="MarginContainer"]
offset_left = 7
offset_top = 6
offset_right = 29
offset_bottom = 26
custom_maximum_size = Vector2(10, 15)

[node name="Ink" type="ColorRect" parent="."]
layout_mode = 2
custom_minimum_size = Vector2(13, 11)
""", encoding="utf-8")
    for name, (outer, props, inner, settings, _) in CASES.items():
        (work / f"container-{name}.tscn").write_text(f"""[gd_scene format=3]

[node name="Panel" type="{outer}"]
offset_left = 7
offset_top = 6
offset_right = 29
offset_bottom = 26
{props}

[node name="Red" type="ColorRect" parent="."]
layout_mode = 2
custom_minimum_size = Vector2(13, 11)
color = Color(1, 0, 0, 1)

[node name="Slot" type="{inner}" parent="."]
layout_mode = 2
custom_minimum_size = Vector2(7, 4)
size_flags_horizontal = 4
size_flags_vertical = 8
{settings}

[node name="Blue" type="ColorRect" parent="Slot"]
layout_mode = 2
custom_minimum_size = Vector2(6, 5)
color = Color(0, 0, 1, 1)
""", encoding="utf-8")


def add_containers(camera):
    add_aspects(camera)
    add_boxes(camera)
    add_directions(camera)
    add_grids(camera)
    add_flows(camera)
    wait = ("wait", 0, 0, 0)
    sequences = {name: case[-1] for name, case in CASES.items()}
    for name, edits in (sequences | LIVE | NESTED).items():
        sequence = [wait]
        for edit in edits:
            sequence.extend((edit, wait))
        for flags in (0, 259):
            camera(f"container {name} {flags}", flags | 128, sequence, f"container-{name}")


def check_containers(frames, views, ref, stride):
    check_aspects(frames, views, ref, stride)
    check_boxes(frames, views, ref, stride)
    check_directions(frames, views, ref, stride)
    check_grids(frames, views, ref, stride)
    check_flows(frames, views, ref, stride)
    # Check the Godot run independently of the port. Each key identifies
    # a layout, edit step (odd steps follow a deferred sort) and child ID.
    expected = {
        ("center", 1, 1): (4, 4, 13, 11),
        ("center", 11, 0): (6, 6, 13, 11),
        ("origin", 1, 1): (-7, -6, 13, 11),
        ("origin", 8, 2): (-4, -2, 7, 4),
        ("origin", 9, 2): (-6, -3, 12, 6),
        ("margin", 1, 1): (3, 2, 18, 14),
        ("margin", 3, 2): (14, 7, 7, 4),
        ("margin", 9, 2): (-1, 2, 22, 4),
        ("rtl", 3, 2): (14, 7, 7, 4),
        ("rtl", 5, 2): (3, 2, 7, 4),
        ("rtl", 9, 2): (11, 2, 7, 4),
        ("nested", 4, 2): (3, 5, 16, 12),
        ("nested", 5, 2): (3, 4, 16, 12),
        ("nested", 11, 2): (7, 8, 7, 4),
        ("bounds", 3, 3): (0, 0, 10, 8),
        ("bounds", 5, 3): (0, 0, 8, 6),
        ("bounds", 7, 3): (-4, -2, 15, 10),
        ("bounds", 9, 3): (1, 0, 5, 4),
        ("order", 3, 1): (2, 8, 13, 11),
        ("order", 5, 1): (2, 8, 13, 11),
        ("order", 7, 1): (4, 4, 13, 11),
        ("detached", 7, 2): (0, 9, 10, 4),
        ("hidden", 5, 3): (0, 0, 22, 20),
        ("hidden", 7, 3): (0, 0, 6, 5),
        # The initial rectangle predates theme margins. A new margin
        # moves Red, but only the maximum edit republishes the limit.
        ("cache", 0, 1): (0, 0, 9, 8),
        ("cache", 1, 1): (3, 2, 5, 2),
        ("cache", 1, 2): (0, 0, 7, 4),
        ("cache", 3, 1): (4, 2, 5, 2),
        ("cache", 5, 1): (4, 2, 3, 1),
        ("cache", 5, 2): (0, 0, 3, 1),
        ("request", 1, 1): (5, 0, 16, 22),
        ("request", 3, 1): (0, 0, 16, 22),
        ("request", 5, 1): (10, 0, 16, 22),
        ("request", 7, 1): (0, 0, 11, 9),
        ("show", 3, 1): (3, 0, 10, 15),
        ("show", 6, 1): (3, 0, 7, 15),
        ("growth", 3, 0): (0, 0, 17, 15),
        ("growth", 4, 1): (0, 0, 17, 15),
        ("growth", 5, 0): (0, 0, 17, 15),
        ("growth", 5, 1): (0, 0, 9, 5),
        ("growth", 5, 3): (-4, -5, 17, 15),
        ("transfer", 1, 3): (0, 0, 12, 8),
        ("transfer", 2, 1): (0, 0, 0, 0),
        ("transfer", 2, 3): (0, 0, 5, 8),
        ("transfer", 3, 1): (0, 0, 5, 8),
        ("transfer", 4, 3): (0, 0, 12, 8),
        ("reattach", 7, 1): (7, 0, 10, 12),
        ("reattach", 10, 0): (0, 0, 17, 7),
        ("reattach", 11, 0): (0, 0, 17, 13),
        ("reattach", 11, 1): (7, 0, 10, 12),
    }
    for name in ("swap-center", "swap-margin"):
        expected[name, 1, 1] = (7, 7, 8, 6)
        expected[name, 3, 1] = (8, 8, 5, 3)
        expected[name, 5, 1] = (11, 10, 0, 0)
        expected[name, 7, 1] = (7, 7, 8, 6)
    images = {}
    for i, frame in enumerate(frames):
        if not frame.startswith("camera container "):
            continue
        _, _, name, flags, *action = frame.split()
        step = int(action[0]) if action else 0
        data = views[frame]
        count = 2 if name == "show" else 4
        if len(data) != 72 + count * 64 or struct.unpack_from("<I", data, 68) != (count,):
            raise AssertionError(f"missing control records in {frame}")
        for node, row in enumerate(struct.iter_unpack("<II14f", data[72:])):
            rect = expected.get((name, step, node))
            if row[0] != node or (rect and row[2:6] != rect):
                raise AssertionError(f"unexpected control {node} in {frame}: {row}")
        images[name, flags, step] = ref[i * stride + 32:(i + 1) * stride]
    for flags in ("0", "259"):
        for name, coverage in (("growth", [0, 0, 255, 255, 130, 130]),
                               ("transfer", [96, 96, 40, 40, 96, 96]),
                               ("reattach", [96, 96, 216, 216, 192, 192, 192, 192, 0, 0, 192, 192])):
            for step, count in enumerate(coverage):
                if images[name, flags, step][3::4].count(255) != count:
                    raise AssertionError(f"unexpected opaque area in {name} {flags} step {step}")
        for name in LIVE:
            samples = [images[name, flags, step] for step in (1, 3, 5, 7)]
            if len(set(samples)) < 3 or not all(any(samples[i]) for i in (0, 1, 3)):
                raise AssertionError(f"missing live layout changes in {name} {flags}")
            if name.startswith("swap") and (samples[0] != samples[3] or any(samples[2])):
                raise AssertionError(f"texture did not clear and restore in {name} {flags}")
            if name == "show" and any(samples[2]):
                raise AssertionError(f"hidden container drew pixels for {flags}")
        for name, (_, _, _, _, edits) in CASES.items():
            samples = {images[name, flags, step] for step in range(2 + 2 * len(edits))}
            if len(samples) < 3 or any(not any(image) for image in samples):
                raise AssertionError(f"missing layout changes in {name} {flags}")
        if (images["order", flags, 1] != images["order", flags, 13]
                or images["order", flags, 1] == images["order", flags, 7]):
            raise AssertionError(f"child order did not affect overlap for {flags}")
