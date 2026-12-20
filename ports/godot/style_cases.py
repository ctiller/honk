"""Panel and separator overrides, including live replacement and removal."""
import struct


STYLES = {
    "empty": ("StyleBoxEmpty", "content_margin_left=1.75\ncontent_margin_top=3.5\n"
              "content_margin_right=4\ncontent_margin_bottom=1.25"),
    "default": ("StyleBoxLine", ""),
    "external": ("StyleBoxLine", "vertical=true\ncolor=Color(0,1,0,1)\nthickness=3"),
    "wide": ("StyleBoxLine", "thickness=5\ngrow_end=1.25\ngrow_begin=-1.5\n"
             "color=Color(1,0.25,0,0.75)\ncontent_margin_top=1.75\ncontent_margin_left=3"),
    "zero": ("StyleBoxLine", "vertical=true\nthickness=0"),
    "short": ("StyleBoxLine", "vertical=true\nthickness=3\ncontent_margin_left=3.75\n"
              "content_margin_right=2\ncontent_margin_top=1.5\ngrow_end=-7.25"),
}
REENTRY = ("MarginContainer", "VBoxContainer", "PanelContainer", "GridContainer")
CONTROLS = ("Panel", "HSeparator", "VSeparator", "PanelContainer")
PARENTS = ("Control", "CenterContainer", "HBoxContainer", "GridContainer")
INK = 'custom_minimum_size=Vector2(3,2)\ncolor=Color(0,0.5,1,0.5)\n'


def write_styles(work):
    for variant, (kind, props) in STYLES.items():
        if variant == "external":
            resource = f'[gd_resource type="{kind}" format=3]\n[resource]\n{props}\n'
            (work / "stroke.tres").write_text(resource, encoding="utf-8")
            declaration = '[ext_resource type="StyleBox" path="res://stroke.tres" id="x"]'
            ref = 'ExtResource("x")'
        else:
            declaration = f'[sub_resource type="{kind}" id="x"]\n{props}'
            ref = 'SubResource("x")'
        for cls in CONTROLS:
            key = "panel" if cls.startswith("Panel") else "separator"
            scene = f"""[gd_scene format=3]
{declaration}
[node name="Bar" type="{cls}"]
offset_left=6
offset_top=7
offset_right=22.25
offset_bottom=19.5
theme_override_styles/{key}={ref}
"""
            if cls == "PanelContainer":
                scene += '[node name="Ink" type="ColorRect" parent="."]\n' + INK
            (work / f"style-{cls}-{variant}.tscn").write_text(scene, encoding="utf-8")
    for parent in PARENTS:
        scene = f"""[gd_scene format=3]
[sub_resource type="StyleBoxEmpty" id="x"]
[node name="Root" type="{parent}"]
offset_left=4
offset_top=3
offset_right=23.75
offset_bottom=20.25
[node name="Bar" type="PanelContainer" parent="."]
theme_override_styles/panel=SubResource("x")
offset_right=15
offset_bottom=11
[node name="Ink" type="ColorRect" parent="Bar"]
custom_minimum_size=Vector2(10,6)
color=Color(0,0.5,1,0.5)
"""
        (work / f"style-{parent}-nested.tscn").write_text(scene, encoding="utf-8")
    for cls in REENTRY:
        scene = f"""[gd_scene format=3]
[node name="Root" type="{cls}"]
offset_right=24
offset_bottom=22
custom_maximum_size=Vector2(8,-1)
[node name="Inner" type="PanelContainer" parent="."]
offset_right=15
offset_bottom=10
[node name="Child" type="ColorRect" parent="Inner"]
custom_minimum_size=Vector2(9,4)
"""
        (work / f"style-{cls}-reentry.tscn").write_text(scene, encoding="utf-8")


def add_styles(camera):
    edits = [("style-box", 0, 1, 7), ("style-box", 0, 2, 3), ("style-box", 0, 3, 4),
             ("clip-contents", 0, 1, 0), ("style-box", 0, 0, 0), ("clip-contents", 0, 0, 0),
             ("style-box", 0, 3, 1), ("size", 0, 9, 9), ("size", 0, 0, 0), ("style-box", 0, 1, 13),
             ("size", 0, 16, 12), ("style-box", 0, 2, 6), ("style-box", 0, 0, 0)]
    for cls in CONTROLS:
        for variant in STYLES:
            camera(f"style {cls} {variant}", 128, edits, f"style-{cls}-{variant}")
    for parent in PARENTS:
        camera(f"style {parent} nested", 128, [
            ("visible", 1, 1, 0), ("style-box", 1, 1, 7), ("style-box", 1, 2, 3), ("style-box", 1, 3, 4),
            ("maximum", 1, 11, 7), ("style-box", 1, 1, 3), ("minimum", 2, 13, 4), ("remove", 1, 0, 0),
            ("style-box", 1, 1, 5), ("size", 1, 1, 1), ("add", 1, 0, 0), ("style-box", 1, 3, 4),
            ("visible", 1, 0, 0), ("style-box", 1, 1, 7), ("size", 1, 1, 1), ("visible", 1, 1, 0),
            ("style-box", 1, 0, 0), ("maximum", 1, -1, -1), ("style-box", 1, 2, 2),
            ("size", 0, 1, 1), ("wait", 0, 0, 0)], f"style-{parent}-nested")
    for cls in REENTRY:
        for timing in ("before", "detached"):
            hide = [("remove", 1, 0, 0), ("visible", 1, 0, 0)]
            style = [("style-box", 1, 1, 4)]
            edits = style + hide if timing == "before" else hide + style
            camera(f"style {cls} {timing}", 128, edits + [
                ("add", 1, 0, 0), ("wait", 0, 0, 0), ("visible", 1, 1, 0),
                ("wait", 0, 0, 0)], f"style-{cls}-reentry")


# Visible pixel counts in the 32x32 reference viewport. Index zero varies
# by resource. Subsequent overrides replace the resource completely.
COVERAGE = {
    "Panel": (0, 0, 51, 52, 48, 205, 214, 13, 10, 1, 0, 0, 102, 188),
    "HSeparator": (0, 0, 51, 4, 4, 16, 18, 1, 1, 1, 0, 0, 102, 18),
    "VSeparator": (0, 0, 3, 52, 48, 13, 14, 13, 10, 4, 0, 0, 6, 14),
    "PanelContainer": (80, 130, 179, 172, 168, 206, 215, 193, 82, 9, 6, 99, 150, 192),
}
INITIAL = {"empty": (0, 0, 0, 80), "default": (18, 18, 2, 194), "external": (42, 6, 42, 186),
           "wide": (75, 75, 10, 140), "zero": (0, 0, 0, 192), "short": (15, 15, 15, 125)}
# The layout trace precedes the frame's deferred sort. The first edit
# therefore exposes the rectangle fitted using the scene resource.
FITTED = {"empty": (1.75, 3.5, 10.5, 7.75), "default": (0, 0.5, 16.25, 11.5),
          "external": (1.5, 0, 13.25, 12.5), "wide": (3, 1.75, 13.25, 8.25),
          "zero": (0, 0, 16.25, 12.5), "short": (3.75, 1.5, 10.5, 11)}


def check_styles(frames, views, ref, stride):
    for i, name in enumerate(frames):
        if not name.startswith("camera style "):
            continue
        _, _, cls, variant, *action = name.split()
        step = int(action[0]) if action else 0
        data = views[name]
        count = 3 if variant not in STYLES else 2 if cls == "PanelContainer" else 1
        if len(data) != 72 + 64 * count or struct.unpack_from("<I", data, 68)[0] != count:
            raise AssertionError(f"style control count in {name}")
        for index in range(count):
            if struct.unpack_from("<II", data, 72 + 64 * index) != (index, 0):
                raise AssertionError(f"style control order in {name}")
        child = struct.unpack_from("<4f", data, 80 + 64 * (count - 1))
        rgba = ref[i * stride + 32:(i + 1) * stride]
        coverage = sum(alpha != 0 for alpha in rgba[3::4])
        if variant in ("before", "detached"):
            # The hidden child's synchronous resize uses its unrestricted
            # minimum. Showing the panel applies the inherited limit.
            width = 8 if step < 4 else 9 if step < 6 else 5.5
            fitted = step >= (2 if variant == "before" else 7)
            origin = (1, 0.5) if fitted else (0, 0)
            if child[:3] != (*origin, width):
                raise AssertionError(f"reentry position or width in {name}")
            hidden = (2 if variant == "before" else 1) <= step < 6
            if hidden:
                expected = 172 if cls == "PanelContainer" else 0
                if coverage != expected:
                    raise AssertionError(f"hidden panel coverage in {name}")
            elif not coverage:
                raise AssertionError(f"missing panel content in {name}")
            continue
        if variant == "nested":
            # Reentry first clamps against the previous padding. The
            # following read reflects the newly resolved panel style.
            if step in (11, 12):
                x, width = (0.75, 8.75) if step == 11 else (1.25, 8.25)
                if (child[0], child[1], child[2]) != (x, 0.5, width):
                    raise AssertionError(f"stale content margins in {name}")
            if (coverage == 0) != (step in (8, 9, 10, 13, 14, 15)):
                raise AssertionError(f"style visibility in {name}")
            continue
        expected = COVERAGE[cls][step] if step else INITIAL[variant][CONTROLS.index(cls)]
        if coverage != expected:
            raise AssertionError(f"style coverage in {name}, expected {expected}, got {coverage}")
        if cls == "PanelContainer" and step == 1 and child != FITTED[variant]:
            raise AssertionError(f"style child fit in {name}")
        if variant == "external" and not step and (0, 255, 0, 255) not in struct.iter_unpack("4B", rgba):
            raise AssertionError(f"missing external line color in {name}")
