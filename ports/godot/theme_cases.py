"""Inherited styles and constants, variations and live Theme mutations."""
import struct


FLAGS = 524288 | 128
CLASSES = ("Panel", "PanelContainer", "HSeparator", "VSeparator", "MarginContainer",
           "BoxContainer", "HBoxContainer", "VBoxContainer", "GridContainer",
           "FlowContainer", "HFlowContainer", "VFlowContainer")
OUTER = """[sub_resource type="StyleBoxFlat" id="flat"]
bg_color=Color(1,0,0,1)
content_margin_left=2
content_margin_top=1
[sub_resource type="StyleBoxLine" id="outer_line"]
color=Color(0,0,1,1)
thickness=3
[sub_resource type="StyleBoxTexture" id="skin"]
texture=ExtResource("grid")
texture_margin_left=1
texture_margin_right=1
texture_margin_top=1
texture_margin_bottom=1
[resource]
Control/styles/panel=SubResource("flat")
Separator/styles/separator=SubResource("outer_line")
Separator/constants/separation=7
BoxContainer/constants/separation=6
GridContainer/constants/h_separation=3
GridContainer/constants/v_separation=5
FlowContainer/constants/h_separation=8
FlowContainer/constants/v_separation=2
MarginContainer/constants/margin_left=2
MarginContainer/constants/margin_right=1
MarginContainer/constants/margin_top=4
MarginContainer/constants/margin_bottom=3
Accent/base_type=&"Subtle"
Subtle/base_type=&"Control"
Subtle/styles/panel=SubResource("outer_line")
Subtle/constants/separation=2
Subtle/constants/h_separation=1
Subtle/constants/margin_top=0
Accent/styles/panel=SubResource("skin")
Accent/styles/separator=SubResource("flat")
Accent/constants/separation=9
Accent/constants/v_separation=1
Accent/constants/margin_bottom=6
"""
INNER = """[sub_resource type="StyleBoxLine" id="line"]
color=Color(1,1,0,1)
vertical=true
thickness=4
[sub_resource type="StyleBoxEmpty" id="blank"]
content_margin_left=5
[sub_resource type="Theme" id="inner"]
Container/styles/panel=SubResource("blank")
Control/styles/separator=SubResource("line")
Control/constants/separation=5
Control/constants/h_separation=4
Control/constants/margin_left=7
Subtle/constants/separation=8
"""
GRID = '[ext_resource type="Texture2D" path="res://art/grid.png" id="grid"]\n'


def write_themes(work):
    (work / "theme.tres").write_text('[gd_resource type="Theme" format=3]\n' + GRID + OUTER, encoding="utf8")
    for kind in CLASSES:
        for source in ("external", "local", "break"):
            if source == "external":
                data = '[ext_resource type="Theme" path="res://theme.tres" id="outer"]\n'
                outer = 'ExtResource("outer")'
            else:
                data = GRID + OUTER.replace('[resource]', '[sub_resource type="Theme" id="outer"]')
                outer = 'SubResource("outer")'
            middle = "Node2D" if source == "break" else "Control"
            data += INNER + f"""[node name="Root" type="Control"]
theme={outer}
[node name="Branch" type="{middle}" parent="."]
[node name="Target" type="{kind}" parent="Branch"]
offset_left=2
offset_top=3
offset_right=23
offset_bottom=21
texture_filter=1
"""
            if kind == "GridContainer":
                data += "columns=1\n"
            if source != "external":
                data += 'theme_type_variation=&"Accent"\n'
            for i, color in enumerate(("0,1,0,1", "1,0,1,1")):
                data += f"""[node name="Child{i}" type="ColorRect" parent="Branch/Target"]
custom_minimum_size=Vector2({10 + i},4)
color=Color({color})
"""
            data += f"""[node name="Donor" type="Panel" parent="."]
theme_override_styles/panel=SubResource("line")
[node name="Inner" type="Control" parent="."]
theme=SubResource("inner")
[node name="Other" type="Panel" parent="Inner"]
offset_left=24
offset_right=31
offset_bottom=12
theme={outer}
"""
            (work / f"theme-{source}-{kind}.tscn").write_text("[gd_scene format=3]\n" + data, encoding="utf8")


def add_themes(camera):
    for kind in CLASSES:
        for source in ("external", "local", "break"):
            edits = [("variation", 2, a, 0) for a in (2, 1, 0)]
            if source != "break":
                edits += [("theme", 1, 6, 0), ("variation", 2, 1, 0), ("theme", 2, 0, 0),
                          ("theme", 2, -1, 0), ("theme", 1, -1, 0), ("variation", 2, 0, 0)]
            edits += [("reparent", 2, 6, 0), ("reparent", 2, 0, 0)]
            if kind in ("Panel", "PanelContainer"):
                edits += [("theme-panel", 0, 5, 0), ("style-thickness", 5, 6, 0),
                          ("style-margin", 5, 0, 68), ("style-bind", 2, 5, 0), ("style-margin", 5, 0, 80),
                          ("style-box", 2, 1, 2), ("variation", 2, 1, 0), ("style-box", 2, 0, 0)]
            elif kind.endswith("Separator"):
                edits += [("theme-constant", 0, 3, 11), ("separation", 2, 3, 0),
                          ("theme-constant", 0, 3, 5), ("variation", 2, 1, 0)]
            elif kind.endswith("BoxContainer"):
                edits += [("theme-constant", 0, 0, 1), ("separation", 2, 3, 0), ("theme-constant", 0, 0, 8)]
            elif kind == "MarginContainer":
                edits += [("theme-constant", 0, 1, 5), ("margin", 2, 0, 0), ("theme-constant", 0, 1, 9)]
            else:
                edits += [("theme-constant", 0, 2, 8), ("grid-gap", 2, 1, 3), ("variation", 2, 1, 0)]
            edits = [step for action in edits for step in
                     ([action, ("wait", 2, 0, 0)] if action[0] in ("theme-constant", "theme-panel", "style-thickness", "style-margin") else [action])]
            edits += [("theme", 0, -1, 0), ("theme", 0, 7, 0)]
            camera(f"theme {source} {kind}", FLAGS, edits, f"theme-{source}-{kind}")


def expected_items(source, kind, edits):
    """Independent per-item expectations at the immediate query, before container sorting."""
    local = {0: "outer", 6: "inner", 7: "outer"}
    parent, variant = 1, int(source != "external")
    replaced = private = bound = False
    gap = margin = vertical = None
    base = 7 if kind.endswith("Separator") else 6
    left, rows = 2, 5
    for op, node, a, b in [("", 0, 0, 0), *edits]:
        if op == "theme":
            local[node] = local.get(a)
        elif op == "variation":
            variant = a
        elif op == "reparent":
            parent = a
        elif op == "style-bind":
            bound = True
        elif op == "style-box":
            bound = False
            private = bool(a)
        elif op == "separation":
            gap = a
        elif op == "margin":
            margin = b
        elif op == "grid-gap":
            vertical = b

        outer = local[0] and (parent != 1 or source != "break")
        inner = not local.get(2) and local.get(parent) == "inner"
        accent = outer and variant == 1
        subtle = outer and variant == 2
        donor = "yellow"
        other = donor if replaced else "red"
        style, values = None, []
        if kind.startswith("Panel"):
            if bound:
                style = donor
            elif private:
                style = "private"
            elif inner and kind == "PanelContainer":
                style = "blank"
            elif outer:
                style = "grid" if accent else "blue" if subtle else other
        if kind.endswith("Separator"):
            style = donor if inner else "red" if accent else "blue" if outer else None
        if kind.endswith(("BoxContainer", "Separator")):
            inherited = 9 if accent else 2 if subtle else base if outer else 4
            if inner:
                inherited = 8 if accent or subtle else 5
            values = [gap if gap is not None else inherited]
        elif kind == "MarginContainer":
            x = 7 if inner else left if outer else 0
            values = [x if margin is None else margin, 4 if outer and not variant else 0,
                      1 if outer else 0, 6 if accent else 3 if outer else 0]
        elif kind.endswith(("GridContainer", "FlowContainer")):
            x, y = (3, rows) if kind == "GridContainer" else (8, 2)
            x = 4 if inner or not outer else 1 if variant else x
            y = 4 if not outer else 1 if accent else y
            values = [x, y if vertical is None else vertical]

        themes, styles, records = {}, {}, []
        for i in range(8):
            if i == 1 and source == "break":
                continue
            box = {2: style, 5: donor, 7: other}.get(i)
            theme = local.get(i)
            owner = themes.setdefault(theme, i) if theme else -1
            shared = styles.setdefault(box, i) if box else -1
            constants = values if i == 2 else []
            records.append((i, owner, shared, int(i == 5 or (i == 2 and (private or bound))),
                            *constants, *([0] * (4 - len(constants)))))
        yield records
        # Resource changes arrive after this query, before the next frame.
        if op == "theme-panel":
            replaced = True
        elif op == "theme-constant":
            if a in (0, 3):
                base = b
            elif a == 1:
                left = b
            else:
                rows = b


def check_themes(frames, views, pixels, stride):
    indices = {frame: i for i, frame in enumerate(frames) if frame.startswith("camera theme ")
               and not frame.startswith(("camera theme nested ", "camera theme order ", "camera theme detached "))}
    seen = set()

    def check(label, flags, edits, path):
        _, source, kind = label.split()
        for step, expected in enumerate(expected_items(source, kind, edits)):
            frame = "camera " + label
            if step:
                op, target, _, _ = edits[step - 1]
                frame += f" {step} {op} node {target}"
            seen.add(frame)
            data = views[frame]
            count, = struct.unpack_from("<I", data, 68)
            start = 72 + 64 * count
            records, = struct.unpack_from("<I", data, start)
            if count != len(expected) or records != count:
                raise AssertionError(f"missing themed controls in {frame}")
            if list(struct.iter_unpack("<IiiI4i", data[start + 4:])) != expected:
                raise AssertionError(f"incorrect theme lookup or identity in {frame}")
            if kind == "PanelContainer" and step:
                previous = edits[step - 2] if step > 1 else None
                # An inherited line with 17 px left padding leaves the
                # 21 px width cached until the next frame. Once bound
                # directly, 20 px on the same line takes effect at once.
                width = None
                if op == "style-margin":
                    width = 21 if edits[step - 1][3] == 68 else 34
                elif op == "wait" and previous and previous[0] == "style-margin":
                    width = 31 if previous[3] == 68 else 34
                target = 1 if source == "break" else 2
                if width is not None and struct.unpack_from("<f", data, 72 + 64 * target + 16)[0] != width:
                    raise AssertionError(f"incorrect theme resize timing in {frame}")
            offset = indices[frame] * stride + 32
            # The second panel keeps the outer resource even when Root drops it.
            # The mutation is visible in the image before the next layout query.
            if kind.startswith("Panel"):
                changed = any(edit[0] == "theme-panel" for edit in edits[:step])
                color = bytes((255, 255 if changed else 0, 0, 255))
                if pixels[offset + 24 * 4:offset + 25 * 4] != color:
                    raise AssertionError(f"shared theme panel did not redraw in {frame}")

    add_themes(check)
    if seen != set(indices):
        raise AssertionError("theme frames differ from the edit sequences")


def write_detached_themes(work):
    for kind in CLASSES:
        data = f"""[gd_scene format=3]
[sub_resource type="StyleBoxFlat" id="s"]
bg_color=Color(1,0,0,1)
content_margin_left=2
[sub_resource type="Theme" id="ui"]
Control/constants/separation=9
Control/constants/h_separation=7
Control/constants/v_separation=6
Control/constants/margin_left=5
Control/styles/panel=SubResource("s")
Control/styles/separator=SubResource("s")
Accent/base_type=&"Control"
Accent/constants/separation=12
Accent/constants/h_separation=10
Accent/constants/margin_left=8
[node name="Root" type="Control"]
[node name="Owner" type="Control" parent="."]
[node name="Target" type="{kind}" parent="Owner"]
offset_right=15
offset_bottom=14
[node name="Donor" type="Control" parent="."]
theme=SubResource("ui")
"""
        (work / f"detached-{kind}.tscn").write_text(data, encoding="utf8")


def add_detached_themes(camera):
    for kind in CLASSES:
        for owner in (1, 2):
            wait = ("wait", 2, 0, 0)
            remove = ("remove", owner, 0, 0)
            enter = ("add", owner, owner - 1, 0)
            edits = [wait, remove, ("theme", owner, 3, 0), wait, enter, wait,
                     remove, ("variation", 2, 1, 0), wait, enter, wait,
                     remove, ("theme", owner, -1, 0), wait, enter, wait]
            if kind.startswith("Panel") or kind.endswith("Separator"):
                override = ("style-box", 2, 1, 6)
                clear = ("style-box", 2, 0, 0)
                # Clear a detached override with a cached result, then
                # leave the tree with an override and no cached lookup.
                edits[14:14] = [override, clear, wait]
                edits[4:4] = [override, clear, wait]
                edits += [override, remove, ("theme", owner, 3, 0), clear, wait,
                          override, ("theme", owner, -1, 0), clear, wait, enter, wait]
            camera(f"theme detached {kind} {owner}", FLAGS, edits, f"detached-{kind}")


def check_detached_themes(views):
    seen = set()

    def check(label, flags, edits, path):
        kind = label.split()[2]
        owner = edits[1][1]
        assigned = accent = resolved = varied = False
        override = False
        cached = False
        for step in range(len(edits) + 1):
            frame = "camera " + label
            if step:
                op, target, arg, _ = edits[step - 1]
                frame += f" {step} {op} node {target}"
                if op == "theme":
                    assigned = arg >= 0
                if op == "variation":
                    accent = arg == 1
                if op == "remove" and override:
                    cached = None
                if op == "style-box":
                    override = arg != 0
                    if not override and cached is None:
                        cached = assigned
                if op == "add":
                    resolved, varied = assigned, assigned and accent
                    cached = resolved
            seen.add(frame)
            data = views[frame]
            start = 72 + 4 * 64
            if struct.unpack_from("<I", data, 68)[0] != 4 or struct.unpack_from("<I", data, start)[0] != 4:
                raise AssertionError(f"missing detached controls in {frame}")
            themes = [-1, -1, -1, 3]
            if assigned:
                themes[owner] = themes[3] = owner
            style = 2 if (cached or override) and (kind.startswith("Panel") or kind.endswith("Separator")) else -1
            constants = [0, 0, 0, 0]
            if kind.endswith(("BoxContainer", "Separator")):
                constants[0] = 12 if varied else 9 if resolved else 4
            elif kind == "MarginContainer":
                constants[0] = 8 if varied else 5 if resolved else 0
            elif kind == "GridContainer" or kind.endswith("FlowContainer"):
                constants[:2] = [10 if varied else 7, 6] if resolved else [4, 4]
            expected = [(i, theme, -1, 0, 0, 0, 0, 0) for i, theme in enumerate(themes)]
            expected[2] = (2, themes[2], style, int(override), *constants)
            if list(struct.iter_unpack("<IiiI4i", data[start + 4:])) != expected:
                raise AssertionError(f"incorrect detached theme in {frame}")

    add_detached_themes(check)
    if seen != {name for name in views if name.startswith("camera theme detached ")}:
        raise AssertionError("detached theme frames differ from edit sequences")
