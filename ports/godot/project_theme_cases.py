"""Project defaults and live shared Theme changes under the mobile renderer."""
import struct

if __package__:
    from .theme_cases import CLASSES, FLAGS
    from .trace_records import RECORD, camera_records
    from .canvas_runner import capture
else:
    from theme_cases import CLASSES, FLAGS
    from trace_records import RECORD, camera_records
    from canvas_runner import capture


def write_project_themes(work):
    (work / "project.godot").write_text("""config_version=5
[application]
config/name="Theme project"
[gui]
color=#abcdef
extra=Array [String] (["test"])
theme/ ; continued
custom=nil
other=1"\\u00ef\\u00bb\\u00bftheme\\u002fcustom"=@"\\u00ef\\u00bb\\u00bfres://ui\\\\project.tres"
enabled=true
()theme/custom=null
[metadata]
labels=
{ "name": "sample", "keys": ["theme/custom", "other"] }
[physics]
common/physics_ticks_per_second=8
""", encoding="utf8")
    ui = work / "ui"
    ui.mkdir(exist_ok=True)
    (ui / "panel.tres").write_text("""[gd_resource type="StyleBoxFlat" format=3]
[resource]
bg_color=Color(1,0,0,1)
content_margin_left=2
content_margin_top=1
""", encoding="utf8")
    (ui / "project.tres").write_text("""[gd_resource type="Theme" format=3]
[ext_resource type="StyleBox" path="res://ui/panel.tres" id="red"]
[sub_resource type="StyleBoxLine" id="line"]
color=Color(0,1,0,1)
thickness=3
[resource]
Control/styles/panel=ExtResource("red")
Separator/styles/separator=SubResource("line")
BoxContainer/constants/separation=6
Separator/constants/separation=8
GridContainer/constants/h_separation=2
GridContainer/constants/v_separation=5
FlowContainer/constants/h_separation=7
FlowContainer/constants/v_separation=3
MarginContainer/constants/margin_left=4
MarginContainer/constants/margin_top=1
MarginContainer/constants/margin_right=3
MarginContainer/constants/margin_bottom=2
Accent/base_type=&"Subtle"
Subtle/base_type=&"Control"
Subtle/constants/separation=12
Subtle/constants/h_separation=9
Subtle/constants/margin_top=7
Accent/styles/panel=SubResource("line")
Accent/styles/separator=ExtResource("red")
Accent/constants/separation=11
Accent/constants/v_separation=1
Accent/constants/margin_left=6
""", encoding="utf8")
    # No scene reference to any of the project resources.
    (work / "automatic.tscn").write_text("""[gd_scene format=3]
[node name="Root" type="PanelContainer"]
offset_right=20
offset_bottom=15
[node name="Box" type="HBoxContainer" parent="."]
[node name="A" type="ColorRect" parent="Box"]
custom_minimum_size=Vector2(3,4)
[node name="B" type="ColorRect" parent="Box"]
custom_minimum_size=Vector2(3,4)
""", encoding="utf8")
    for kind in CLASSES:
        for branch in ("Control", "Node2D"):
            data = f"""[gd_scene format=3]
[ext_resource type="Theme" path="res://ui/project.tres" id="project"]
[ext_resource type="StyleBox" path="res://ui/panel.tres" id="red"]
[sub_resource type="StyleBoxFlat" id="blue"]
bg_color=Color(0,0,1,1)
content_margin_top=4
[sub_resource type="Theme" id="local"]
Control/styles/panel=SubResource("blue")
Control/constants/separation=4
Control/constants/h_separation=10
Control/constants/margin_bottom=8
Subtle/constants/separation=3
[node name="Root" type="Control"]
[node name="Branch" type="{branch}" parent="."]
[node name="Target" type="{kind}" parent="Branch"]
offset_left=1
offset_top=1
offset_right=25
offset_bottom=23
[node name="A" type="ColorRect" parent="Branch/Target"]
custom_minimum_size=Vector2(3,4)
[node name="B" type="ColorRect" parent="Branch/Target"]
custom_minimum_size=Vector2(4,4)
[node name="Shared" type="Control" parent="."]
theme=ExtResource("project")
[node name="Local" type="Control" parent="."]
theme=SubResource("local")
[node name="Red" type="Panel" parent="."]
theme_override_styles/panel=ExtResource("red")
[node name="Blue" type="Panel" parent="."]
theme_override_styles/panel=SubResource("blue")
"""
            (work / f"project-{branch}-{kind}.tscn").write_text(data, encoding="utf8")


def add_project_themes(camera):
    wait = ("wait", 2, 0, 0)
    camera("theme project automatic", FLAGS, [wait], "automatic")
    for kind in CLASSES:
        for branch in ("Control", "Node2D"):
            edits = [wait, ("variation", 2, 2, 0), ("variation", 2, 1, 0),
                     ("theme", 0, 6, 0), wait, ("theme", 2, 5, 0), wait,
                     ("theme", 2, -1, 0), ("variation", 2, 0, 0), ("theme", 0, -1, 0), wait]
            if kind.startswith("Panel"):
                # Restore every edit to the process-wide theme before the next scene.
                edits += [("theme-panel", 5, 8, 0), wait, ("theme-panel", 5, 7, 0), wait,
                          ("style-margin", 7, 0, 24), wait, ("style-margin", 7, 0, 8), wait]
            else:
                which, default = ((0, 6) if kind.endswith("BoxContainer") else
                                  (1, 4) if kind == "MarginContainer" else
                                  (3, 8) if kind.endswith("Separator") else (2, 5) if kind == "GridContainer" else (4, 7))
                change = ("theme-constant", 5, which, 13)
                restore = ("theme-constant", 5, which, default)
                edits += [change, wait, restore, wait, ("remove", 2, 0, 0), change,
                          wait, ("add", 2, 1, 0), wait, restore, wait]
            camera(f"theme project {branch} {kind}", FLAGS, edits, f"project-{branch}-{kind}")


def project_items(kind, branch, step):
    # The root's local theme remains assigned across a Node2D boundary
    # but cannot supply the target there. A direct binding wins first.
    root = 4 <= step <= 9
    direct = step in (6, 7)
    local = root and branch == "Control" and not direct
    varied = 2 <= step <= 8
    accent = 3 <= step <= 8
    changed = step in (12, 13, 19, 20)
    styled = kind.startswith("Panel") or kind.endswith("Separator")
    red = blue = False
    values = [0, 0, 0, 0]
    if kind.startswith("Panel"):
        blue = local or step in (12, 13)
        red = not blue and not accent
    elif kind.endswith(("Separator", "BoxContainer")):
        red = accent and kind.endswith("Separator")
        values[0] = 8 if kind.endswith("Separator") else 6
        if varied:
            values[0] = 11 if accent else 12
        if local:
            values[0] = 3 if varied else 4
        if changed:
            values[0] = 13
    elif kind == "MarginContainer":
        values = [6 if accent else 4, 7 if varied else 1, 3, 8 if local else 2]
        if changed:
            values[0] = 13
    else:
        grid = kind == "GridContainer"
        values[:2] = [2, 5] if grid else [7, 3]
        if varied:
            values[0] = 9
        if accent:
            values[1] = 1
        if local:
            values[0] = 10
        if changed:
            values[int(grid)] = 13
    owners = [0 if root else -1, -1, 2 if direct else -1, -1, -1,
              2 if direct else 5, 0 if root else 6, -1, -1]
    styles = [-1, -1, 2 if styled else -1, -1, -1, -1, -1, 2 if red else 7, 2 if blue else 8]
    return [(i, owners[i], styles[i], int(i >= 7), *(values if i == 2 else [0] * 4))
            for i in range(9) if i != 1 or branch == "Control"]


def check_project_themes(frames, views, pixels, stride):
    seen = []

    def check(label, flags, edits, path):
        for step in range(len(edits) + 1):
            frame = "camera " + label
            if step:
                op, target, _, _ = edits[step - 1]
                frame += f" {step} {op} node {target}"
            data = views[frame]
            pos = len(seen) * stride + 32
            seen.append(frame)
            if path == "automatic":
                expected = [(0, -1, 0, 0, 0, 0, 0, 0), (1, -1, -1, 0, 6, 0, 0, 0),
                            (2, -1, -1, 0, 0, 0, 0, 0), (3, -1, -1, 0, 0, 0, 0, 0)]
                if step and struct.unpack_from("<ff", data, 72 + 3 * 64 + 8) != (9, 0):
                    raise AssertionError(f"missing project box separation in {frame}")
                if pixels[pos:pos + 4] != bytes.fromhex("ff0000ff"):
                    raise AssertionError(f"missing project panel in {frame}")
            else:
                _, _, branch, kind = label.split()
                expected = project_items(kind, branch, step)
                if kind == "Panel" and step in (0, 12, 14):
                    color = "0000ffff" if step == 12 else "ff0000ff"
                    sample = pos + (20 * 32 + 20) * 4
                    if pixels[sample:sample + 4] != bytes.fromhex(color):
                        raise AssertionError(f"wrong project tint in {frame}")
                if kind == "PanelContainer" and step in (16, 17, 18, 19):
                    # The shared StyleBox updates immediately. The sort is deferred.
                    start = 72 + (3 if branch == "Control" else 2) * 64
                    if struct.unpack_from("<ff", data, start + 8) != (6 if step in (17, 18) else 2, 1):
                        raise AssertionError(f"incorrect project margin in {frame}")
            start = 72 + len(expected) * 64
            if any(struct.unpack_from("<I", data, i)[0] != len(expected) for i in (68, start)):
                raise AssertionError(f"missing project controls in {frame}")
            if list(struct.iter_unpack("<IiiI4i", data[start + 4:])) != expected:
                raise AssertionError(f"incorrect project theme values in {frame}")

    add_project_themes(check)
    if seen != frames or set(seen) != set(views) or len(pixels) != len(seen) * stride:
        raise AssertionError("project theme frames differ from edit sequences")


def project_reference(godot, work, frames, index, commands):
    name, supported, ref, trace, cameras = capture(godot, work, index)
    views = camera_records(frames, cameras, commands)
    check_project_themes(frames, views, ref, RECORD)
    if trace:
        raise AssertionError("unexpected project theme playback data")
    return name, (ref, {}, views), supported
