"""Retained StyleBox identity, properties and in-place resource edits."""
import struct


CASES = {
    "local": ("HSeparator", "Line"),
    "external": ("VSeparator", "Line"),
    "instances": ("PanelContainer", "Line"),
    "panels": ("Panel", "Line"),
    "empty": ("PanelContainer", "Empty"),
    "blank": ("HSeparator", "Empty"),
}
HOLDERS = (1, 3, 4)


def write_shared_styles(work):
    nested = """[gd_scene format=3]
[sub_resource type="StyleBoxLine" id="line"]
content_margin_left=1
content_margin_top=0.25
content_margin_right=0.25
content_margin_bottom=1
thickness=2
[node name="Root" type="PanelContainer"]
offset_left=5
offset_top=5
offset_right=11
offset_bottom=26
theme_override_styles/panel=SubResource("line")
[node name="Inner" type="PanelContainer" parent="."]
theme_override_styles/panel=SubResource("line")
"""
    ink = """[node name="Ink" type="ColorRect" parent="Inner"]
custom_minimum_size=Vector2(5,2)
color=Color(0,1,0,1)
"""
    bar = """[node name="Bar" type="HSeparator" parent="."]
theme_override_styles/separator=SubResource("line")
"""
    inner = """[node name="Next" type="PanelContainer" parent="Inner"]
theme_override_styles/panel=SubResource("line")
"""
    (work / "shared-nested.tscn").write_text(nested + ink + bar, encoding="utf-8")
    deep = nested + inner + ink.replace('parent="Inner"', 'parent="Inner/Next"')
    (work / "shared-deep.tscn").write_text(deep, encoding="utf-8")
    for variant, (other, kind) in CASES.items():
        props = "color=Color(1,0,0,1)" if kind == "Line" else "content_margin_left=1.25"
        shared = f'[sub_resource type="StyleBox{kind}" id="a"]\n{props}'
        first = '[node name="A" type="PanelContainer" parent="."]'
        second = f'[node name="B" type="{other}" parent="."]'
        left = 'theme_override_styles/panel=SubResource("a")'
        right = left.replace("/panel", "/separator") if other.endswith("Separator") else left
        if variant == "external":
            text = f'[gd_resource type="StyleBoxLine" format=3]\n[resource]\n{props}\n'
            (work / "shared-line.tres").write_text(text, encoding="utf-8")
            shared = ('[ext_resource type="StyleBox" path="res://shared-line.tres" id="a"]\n'
                      '[ext_resource type="StyleBoxLine" path="res://./shared-line.tres" id="b"]')
            left = left.replace("SubResource", "ExtResource")
            right = 'theme_override_styles/separator=ExtResource("b")'
        elif variant == "instances":
            text = f'[gd_scene format=3]\n{shared}\n[node name="Box" type="PanelContainer"]\n{left}\n'
            (work / "shared-box.tscn").write_text(text, encoding="utf-8")
            shared = '[ext_resource type="PackedScene" path="res://shared-box.tscn" id="box"]'
            first = '[node name="A" parent="." instance=ExtResource("box")]'
            second = first.replace('"A"', '"B"')
            left = right = ""
        scene = f"""[gd_scene format=3]
{shared}
[sub_resource type="StyleBox{kind}" id="c"]
{props}
[node name="Root" type="Control"]
{first}
offset_left=3
offset_top=2
offset_right=16
offset_bottom=14
{left}
[node name="Ink" type="ColorRect" parent="A"]
custom_minimum_size=Vector2(4,5)
color=Color(0,1,0,0.5)
{second}
offset_left=3
offset_top=18
offset_right=17
offset_bottom=27
{right}
[node name="C" type="Panel" parent="."]
offset_left=20
offset_top=6
offset_right=29
offset_bottom=19
theme_override_styles/panel=SubResource("c")
"""
        (work / f"shared-{variant}.tscn").write_text(scene, encoding="utf-8")


def mutations(kind):
    edits = [("style-margin", 3, 0, 9), ("style-margin", 1, 1, 5), ("style-margin", 3, 2, 7),
             ("style-margin", 3, 3, 6)]
    if kind == "Line":
        edits += [("style-thickness", 3, 3, 0), ("style-color", 1, 2, 3), ("style-vertical", 3, 1, 0),
                  ("style-growth", 3, 0, 9), ("style-growth", 1, 1, -7), ("style-margin", 3, 0, -4)]
    return edits + [
        ("style-bind", 4, 1, 0), ("style-margin", 4, 1, 6), ("style-box", 3, 0, 0),
        ("visible", 1, 0, 0), ("style-margin", 4, 0, 15), ("visible", 1, 1, 0),
        ("remove", 1, 0, 0), ("style-margin", 4, 2, 14), ("size", 1, 1, 1),
        ("style-box", 1, 1, 5), ("style-margin", 4, 0, 8), ("style-margin", 1, 0, 7),
        ("add", 1, 0, 0), ("style-bind", 1, 4, 0), ("style-box", 3, 2, 4),
        ("style-bind", 4, 3, 0), ("style-color", 4, 4, 2), ("style-bind", 1, 3, 0),
        ("style-thickness", 1, 2, 0), ("style-vertical", 3, 1, 0), ("style-box", 1, 0, 0),
        ("style-thickness", 3, 0, 0), ("style-thickness", 4, 3, 0), ("wait", 0, 0, 0)]


LIMITS = {"inner-max": (1, 9, 16), "leaf-max": (2, 6, 7)}
DEEP = ("deep", "root-hide", "inner-hide", "reconnect", "masked", "bounded", *LIMITS)


def order_edits(who):
    if who in ("masked", "bounded"):
        size = (1, 4) if who == "masked" else (5, 18)
        return [("style-bind", 2, 0, 0), ("minimum", 0, *size),
                ("style-margin", 2, 2, 14), ("wait", 0, 0, 0)]
    if who in LIMITS:
        return [("style-margin", 1, 0, 13), ("style-margin", 0, 2, 18),
                ("maximum", *LIMITS[who]), ("wait", 0, 0, 0)]
    if who == "reconnect":
        return [("visible", 0, 0, 0), ("style-bind", 1, 0, 0), ("style-margin", 0, 0, 3),
                ("style-margin", 0, 0, 15), ("wait", 0, 0, 0)]
    if who in ("root-hide", "inner-hide"):
        target = 0 if who == "root-hide" else 1
        return [("visible", target, 0, 0), ("style-margin", 0, 0, 14), ("style-margin", 0, 0, 6),
                ("wait", 0, 0, 0), ("visible", target, 1, 0), ("wait", 0, 0, 0)]
    if who == "hidden":
        return [("visible", 0, 0, 0), ("style-margin", 0, 0, 12), ("style-margin", 1, 0, 4),
                ("visible", 0, 1, 0), ("wait", 0, 0, 0)]
    if who == "deep":
        return [("wait", 0, 0, 0), ("style-bind", 0, 2, 0), ("style-margin", 1, 0, 9),
                ("style-bind", 1, 0, 0), ("style-margin", 2, 0, 2), ("style-bind", 2, 0, 0),
                ("style-margin", 0, 0, 8), ("wait", 0, 0, 0)]
    edits = [] if who == "original" else [("style-bind", 0, 1, 0)]
    if who == "child":
        edits.append(("style-bind", 1, 0, 0))
    return edits + [
        ("wait", 0, 0, 0), ("style-margin", 3, 0, 0), ("wait", 0, 0, 0),
        ("style-margin", 1, 2, 6), ("wait", 1, 0, 0), ("style-margin", 0, 2, -4),
        ("style-vertical", 0, 1, 0), ("style-thickness", 1, 3, 0), ("style-margin", 3, 0, -4),
        ("style-thickness", 0, 4, 0), ("wait", 0, 0, 0)]


def add_shared_styles(camera):
    for who in DEEP:
        camera(f"style-order {who}", 128 | 65536, order_edits(who), "shared-deep")
    for who in ("original", "parent", "child", "hidden"):
        camera(f"style-order {who}", 128 | 65536, order_edits(who), "shared-nested")
    for variant, (_, kind) in CASES.items():
        # Keep the modified resource in use until teardown, then load
        # exactly the same path again. Each case needs a fresh project.
        camera(f"style-edit {variant}-initial", 128 | 65536, mutations(kind)[:4], f"shared-{variant}")
        camera(f"style-edit {variant}", 128 | 65536, mutations(kind), f"shared-{variant}")


STYLE = struct.Struct("<IiIiI12f")


def expected_styles(kind, edits, order):
    """Follow identities independently of the slots assigned by either loader."""
    default = (0, 0, 0, [-1] * 4, (0,) * 6)
    initial = ((2, 1, 0, [-1] * 4, (1, 0, 0, 1, 1, 1)) if kind == "Line"
               else (1, 0, 0, [1.25, -1, -1, -1], (0,) * 6))
    slots = {1: 0, 3: 0, 4: 1}
    values = [initial, initial]
    if order:
        slots = dict.fromkeys((0, 1, 2) if order in DEEP else (0, 1, 3), 0)
        values = [(2, 2, 0, [1, 0.25, 0.25, 1], (0, 0, 0, 1, 1, 1))]
    for op, node, a, b in edits:
        if op == "style-bind":
            slots[node] = slots[a]
        elif op == "style-box":
            if not a:
                slots[node] = None
                continue
            slots[node] = len(values)
            if a == 1:
                values.append((1, 0, 0, [b / 4, 0.5, 1.5, 2], (0,) * 6))
            else:
                values.append((2, b, int(a == 3), [-1] * 4, (0.25, 0.5, 1, 0.5, 1.5, -0.25)))
        elif op.startswith("style-"):
            slot = slots[node]
            tag, width, vertical, margins, channels = values[slot]
            if op == "style-margin":
                margins = margins.copy()
                margins[a] = b / 4
            elif op == "style-thickness":
                width = a
            elif op == "style-vertical":
                vertical = a
            elif op == "style-color":
                channels = (a / 4, 0.5, 1, b / 4, *channels[4:])
            elif op == "style-growth":
                channels = list(channels)
                channels[4 + a] = b / 4
            else:
                raise AssertionError(op)
            values[slot] = tag, width, vertical, margins, channels
    for node in slots:
        slot = slots[node]
        owner = -1 if slot is None else min(k for k, v in slots.items() if v == slot)
        tag, width, vertical, margins, channels = default if slot is None else values[slot]
        resolved = [m if m >= 0 else width / 2 if side % 2 != vertical else 0 for side, m in enumerate(margins)]
        minimum = resolved[0] + resolved[2], resolved[1] + resolved[3]
        yield node, owner, tag, width, vertical, *margins, *minimum, *channels


def check_shared_styles(frames, views, ref, stride):
    for i, name in enumerate(frames):
        nested = name.startswith("camera style-order ")
        if not nested and not name.startswith("camera style-edit "):
            continue
        _, _, label, *action = name.split()
        variant = label.removesuffix("-initial")
        step = int(action[0]) if action else 0
        kind = "Line" if nested else CASES[variant][1]
        edits = order_edits(label) if nested else mutations(kind)
        count = 4 if nested else 5
        data = views[name]
        start = 72 + count * 64
        if len(data) != start + 4 + len(HOLDERS) * STYLE.size or struct.unpack_from("<I", data, 68)[0] != count:
            raise AssertionError(f"missing controls or styles in {name}")
        if struct.unpack_from("<I", data, start)[0] != len(HOLDERS):
            raise AssertionError(f"wrong style count in {name}")
        for index, expected in enumerate(expected_styles(kind, edits[:step], label if nested else None)):
            actual = STYLE.unpack_from(data, start + 4 + index * STYLE.size)
            if actual != expected:
                raise AssertionError(f"style on control {expected[0]} in {name}: {actual} != {expected}")
        if label in ("masked", "bounded"):
            # A minimum edit that leaves the rectangle unchanged renews
            # the child's cached minimum before the next margin edit.
            width = (8.75, 8.75, 8.75, 12, 18.5)[step]
            if struct.unpack_from("<f", data, 88)[0] != width:
                raise AssertionError(f"masked minimum in {name}")
        elif label in LIMITS:
            # With only a maximum change the desired size is compared
            # with the previous rectangle. A minimum change comes first
            # when the new cap also changes a child's bounded minimum.
            final = (21.5, 21) if label == "leaf-max" else (23.25, 5.75)
            sizes = ((8.75, 21), (11, 21), (19.75, 21), (28.25, 21), final)
            if struct.unpack_from("<2f", data, 88) != sizes[step]:
                raise AssertionError(f"shared panel size limits in {name}")
        elif label == "reconnect":
            # The middle panel now measures last. Its minimum remains
            # cached even when the fitted rectangle did not shrink.
            widths = (8.75, 8.75, 8.75, 8.5, 11, 11)
            if struct.unpack_from("<f", data, 88)[0] != widths[step]:
                raise AssertionError(f"reconnected minimum in {name}")
        elif label in ("root-hide", "inner-hide"):
            # Hiding just the inner panel shrinks its visible parent.
            # The resulting resize reads the hidden subtree before the edit.
            widths = ((8.75, 7.5), (8.75, 7.5), (16.25, 12.5), (12.25, 10.5),
                      (12.25, 10.5), (10.25, 8.5), (10.25, 8.5))
            if label == "inner-hide":
                widths = ((8.75, 7.5), (8.75, 7.5), (6, 10), (6, 10.5),
                          (6, 10.5), (6, 8.5), (10.25, 8.5))
            actual = tuple(struct.unpack_from("<f", data, offset)[0] for offset in (88, 152))
            if actual != widths[step]:
                raise AssertionError(f"hidden descendant widths in {name}")
        elif label == "deep":
            # The last rebind invalidates a parent's minimum. It can read
            # the new padding before its own notification arrives.
            width = (8.75, 8.75, 8.75, 12.5, 12.5, 7.25, 7.25, 10.25, 11.75)[step]
            if struct.unpack_from("<f", data, 88)[0] != width:
                raise AssertionError(f"nested minimum in {name}")
        elif label == "hidden":
            # Hiding the subtree invalidates the inner minimum. The first
            # edit reads new padding twice. The next reads one cached size.
            width = (7.5, 7.5, 11.5, 9.5, 7.5, 7.5)[step]
            if struct.unpack_from("<f", data, 88)[0] != width:
                raise AssertionError(f"hidden minimum in {name}")
        elif nested and step == edits.index(("style-margin", 3, 0, 0)) + 1:
            # Rebinding the parent moves it after its child. Only then
            # does it measure the child's new minimum before the sort.
            width = 6 if label == "parent" else 6.5
            if struct.unpack_from("<4f", data, 80) != (5, 5, width, 21):
                raise AssertionError(f"style notification order in {name}")
        if not nested and step == 2:
            # The separator or second panel changed the shared left margin.
            # The next pre-sort read should expose the first child's new fit.
            y = 0.5 if kind == "Line" else 0
            if struct.unpack_from("<4f", data, 80 + 2 * 64) != (2.25, y, 10.75, 12 - 2 * y):
                raise AssertionError(f"shared content margin in {name}")
        hidden = (label == "hidden" and 1 <= step <= 3) or (label == "root-hide" and 1 <= step <= 4)
        hidden = hidden or (label == "reconnect" and step > 0)
        if any(ref[i * stride + 35:(i + 1) * stride:4]) == hidden:
            raise AssertionError(f"wrong style coverage in {name}")
