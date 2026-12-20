"""Observe parent and child rectangles on both sides of deferred theme sorts."""
import struct

PARENTS = ("PanelContainer", "MarginContainer", "HBoxContainer", "VBoxContainer",
           "GridContainer", "CenterContainer", "AspectRatioContainer")
CHILDREN = ("MarginContainer", "HBoxContainer", "VBoxContainer", "GridContainer",
            "HSeparator", "VSeparator", "PanelContainer")
FLAGS = 524288 | 128


def write_nested_themes(work):
    for parent in PARENTS:
        for child in CHILDREN:
            data = f"""[gd_scene format=3]
[sub_resource type="Theme" id="outer"]
BoxContainer/constants/separation=2
GridContainer/constants/v_separation=1
Separator/constants/separation=6
[sub_resource type="StyleBoxEmpty" id="fill"]
content_margin_left=3
content_margin_top=2
[sub_resource type="Theme" id="inner"]
Control/constants/separation=9
Control/constants/v_separation=7
MarginContainer/constants/margin_left=7
PanelContainer/styles/panel=SubResource("fill")
[node name="Root" type="Control"]
theme=SubResource("outer")
[node name="Parent" type="{parent}" parent="."]
theme=SubResource("inner")
[node name="Child" type="{child}" parent="Parent"]
theme_type_variation=&"Unknown"
"""
            if child not in ("HSeparator", "VSeparator"):
                data += """[node name="One" type="ColorRect" parent="Parent/Child"]
custom_minimum_size=Vector2(4,4)
color=Color(1,0,0,1)
"""
                if child not in ("MarginContainer", "PanelContainer"):
                    data += """[node name="Two" type="ColorRect" parent="Parent/Child"]
custom_minimum_size=Vector2(3,5)
color=Color(0,1,0,1)
"""
            data += """[node name="Donor" type="Control" parent="."]
theme=SubResource("inner")
"""
            (work / f"nest-{parent}-{child}.tscn").write_text(data, encoding="utf8")


def add_nested_themes(camera):
    for parent in PARENTS:
        for child in CHILDREN:
            donor = 3 if child.endswith("Separator") else 4 if child in ("MarginContainer", "PanelContainer") else 5
            wait = ("wait", 1, 0, 0)
            edits = [wait, ("theme", 1, -1, 0), wait, ("theme", 1, donor, 0), wait,
                     ("theme", 1, 0, 0), wait, ("theme", 1, donor, 0), wait]
            camera(f"theme nested {parent} {child}", FLAGS, edits, f"nest-{parent}-{child}")


def theme_record(kind, inner, index, theme):
    constants = [0, 0, 0, 0]
    style = -1
    if kind == "MarginContainer":
        constants[0] = 7 if inner else 0
    elif kind.endswith("BoxContainer"):
        constants[0] = 9 if inner else 2
    elif kind.endswith("Separator"):
        constants[0] = 9 if inner else 6
    elif kind == "GridContainer":
        constants[:2] = [4, 7 if inner else 1]
    elif kind == "PanelContainer" and inner:
        style = index
    return (index, theme, style, 0, *constants)


def check_nested_themes(views):
    seen = set()

    def check(label, flags, edits, path):
        _, _, parent, child = label.split()
        donor = edits[3][2]
        # The child contributes its previous minimum while the parent
        # measures its own new padding. Sorting uses both new minima.
        sizes = {"MarginContainer": ((4, 4), (11, 4)), "PanelContainer": ((4, 4), (7, 6)),
                 "HBoxContainer": ((9, 5), (16, 5)), "VBoxContainer": ((4, 11), (4, 18)),
                 "GridContainer": ((4, 10), (4, 16)), "HSeparator": ((3, 6), (3, 9)),
                 "VSeparator": ((6, 3), (9, 3))}
        previous = True
        for step in range(1 + len(edits)):
            frame = "camera " + label
            if step:
                op, target, _, _ = edits[step - 1]
                frame += f" {step} {op} node {target}"
            seen.add(frame)
            data = views[frame]
            count, = struct.unpack_from("<I", data, 68)
            start = 72 + count * 64
            if count != donor + 1 or struct.unpack_from("<I", data, start)[0] != count:
                raise AssertionError(f"missing nested control in {frame}")
            inner = step in (0, 1, 4, 5, 8, 9)
            assigned = 1 if inner else -1 if step < 4 else 0
            expected = [theme_record("Control", False, i, -1) for i in range(count)]
            expected[0] = theme_record("Control", False, 0, 0)
            expected[1] = theme_record(parent, inner, 1, assigned)
            expected[2] = theme_record(child, inner, 2, -1)
            if parent == child == "PanelContainer" and inner:
                expected[2] = (2, -1, 1, 0, 0, 0, 0, 0)
            expected[donor] = theme_record("Control", True, donor, 1 if inner else donor)
            if list(struct.iter_unpack("<IiiI4i", data[start + 4:])) != expected:
                raise AssertionError(f"incorrect nested theme values in {frame}")
            w, h = sizes[child][previous]
            if inner and parent == "PanelContainer":
                w, h = w + 3, h + 2
            if inner and parent == "MarginContainer":
                w += 7
            size = struct.unpack_from("<ff", data, 72 + 64 + 16)
            if size != (w, h):
                raise AssertionError(f"parent size {size} != {(w, h)} in {frame}")
            previous = inner

    add_nested_themes(check)
    if seen != {name for name in views if name.startswith("camera theme nested ")}:
        raise AssertionError("nested theme frames differ from edit sequences")


SUBSCRIBERS = ("VBoxContainer", "HBoxContainer", "MarginContainer", "PanelContainer",
               "GridContainer", "HFlowContainer", "VFlowContainer", "CenterContainer", "AspectRatioContainer")
REBIND_PARENT = [("theme", 1, -1, 0), ("theme", 1, 4, 0)]
ORDER = {
    "late": [("theme", 1, 4, 0)],
    "same": [("theme", 1, 4, 0)],
    "parent": REBIND_PARENT,
    "child": REBIND_PARENT + [("theme", 2, -1, 0), ("theme", 2, 4, 0)],
    "reentry": REBIND_PARENT + [("remove", 1, 0, 0), ("add", 1, 0, 0)],
}


def write_theme_order(work):
    for parent in SUBSCRIBERS:
        for mode in ("initial", "late"):
            binding = 'theme=SubResource("outer")' if mode == "initial" else ""
            data = f"""[gd_scene format=3]
[sub_resource type="StyleBoxEmpty" id="a"]
content_margin_top=3
content_margin_left=2
[sub_resource type="Theme" id="outer"]
[node name="Root" type="Control"]
[node name="Parent" type="{parent}" parent="."]
{binding}
[node name="Child" type="PanelContainer" parent="Parent"]
theme=SubResource("outer")
[node name="A" type="ColorRect" parent="Parent/Child"]
custom_minimum_size=Vector2(4,6)
color=Color(0,1,0,1)
[node name="Donor" type="Panel" parent="."]
theme=SubResource("outer")
theme_override_styles/panel=SubResource("a")
"""
            (work / f"order-{parent}-{mode}.tscn").write_text(data, encoding="utf8")


def add_theme_order(camera):
    for parent in SUBSCRIBERS:
        for case, setup in ORDER.items():
            mode = "late" if case == "late" else "initial"
            wait = ("wait", 1, 0, 0)
            edits = setup + [("visible", 1, 0, 0), ("theme-panel", 4, 4, 0), wait, wait, ("visible", 1, 1, 0), wait]
            camera(f"theme order {parent} {case}", FLAGS, edits, f"order-{parent}-{mode}")



def check_theme_order(views):
    seen = set()

    def check(label, flags, edits, path):
        _, _, parent, case = label.split()
        panel = parent == "PanelContainer"
        flow = parent in ("HFlowContainer", "VFlowContainer")
        gap = 4 if flow or parent == "GridContainer" else 0
        assigned = [False, case != "late", True, False, True]
        for step in range(len(edits) + 1):
            frame = "camera " + label
            if step:
                op, target, arg, _ = edits[step - 1]
                frame += f" {step} {op} node {target}"
                if op == "theme":
                    assigned[target] = arg != -1
            seen.add(frame)
            data = views[frame]
            start = 72 + 5 * 64
            if struct.unpack_from("<I", data, 68)[0] != 5 or struct.unpack_from("<I", data, start)[0] != 5:
                raise AssertionError(f"missing subscriber in {frame}")
            remaining = len(edits) - step
            delivered = remaining <= 3
            first = assigned.index(True)
            style = (1 if panel else 2) if delivered else 4
            expected = []
            for i, bound in enumerate(assigned):
                styled = i == 4 or delivered and (i == 2 or i == 1 and panel)
                sep = 4 if parent.endswith("BoxContainer") else gap
                expected.append((i, first if bound else -1, style if styled else -1, int(i == 4),
                                 sep if i == 1 else 0, gap if i == 1 else 0, 0, 0))
            if list(struct.iter_unpack("<IiiI4i", data[start + 4:])) != expected:
                raise AssertionError(f"incorrect subscriber records in {frame}")
            # A hidden parent sees the new child minimum only when the child
            # subscribed first. Flow's cross axis catches up on the next sort.
            updated = delivered and (case not in ("same", "child") or remaining <= 1)
            w, h = (6, 9) if updated else (4, 6)
            if panel and delivered:
                w, h = w + 2, h + 3
            if parent == "HFlowContainer" and remaining:
                h = 6 if step else 0
            if parent == "VFlowContainer" and remaining:
                w = 4 if step else 0
            size = struct.unpack_from("<ff", data, 72 + 64 + 16)
            if size != (w, h):
                raise AssertionError(f"subscriber size {size} != {(w, h)} in {frame}")

    add_theme_order(check)
    if seen != {name for name in views if name.startswith("camera theme order ")}:
        raise AssertionError("subscriber frames differ from edit sequences")
