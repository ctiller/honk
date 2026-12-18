"""Default HSeparator and VSeparator styles, layout and theme edits."""
import struct

VARIANTS = {
    "plain": "",
    "spaced": "theme_override_constants/separation=9",
    "bounded": "theme_override_constants/separation=-2\ncustom_maximum_size=Vector2(6,2)",
    "clipped": "clip_contents=true",
    "rtl": "layout_direction=3\nmodulate=Color(0.25,1,0.5,0.8)",
    "rotated": "rotation=0.2\nscale=Vector2(0.7,1.2)",
}
DETACHED = {
    "small-first": -2,
    "small-last": -2,
    "large-first": 11,
    "large-last": 11,
}
REMOVED = {"removed": 2, "hidden": 9, "minimum": 4}


def write_removed(work):
    for variant, gap in REMOVED.items():
        for axis in ("H", "V"):
            scene = f"""[gd_scene format=3]
[node name="Root" type="Control"]
[node name="Line" type="{axis}Separator" parent="."]
theme_override_constants/separation={gap}
visible={"false" if variant == "hidden" else "true"}
"""
            (work / f"separator-{axis}-{variant}.tscn").write_text(scene, encoding="utf-8")


def add_removed(camera):
    for variant in REMOVED:
        edit = "minimum" if variant == "minimum" else "separation"
        edits = [("remove", 1, 0, 0), (edit, 1, 11, 11), ("size", 1, 1, 1),
                 ("add", 1, 0, 0), (edit, 1, 0, 0), ("visible", 1, 1, 0), ("wait", 0, 0, 0)]
        for axis in ("H", "V"):
            camera(f"separator {axis} {variant}", 128, edits, f"separator-{axis}-{variant}")


def check_removed(name, data, image, axis, variant, step):
    if len(data) != 200 or struct.unpack_from("<II", data, 68) != (2, 0):
        raise AssertionError(f"missing controls in {name}")
    item = struct.unpack_from("<II14f", data, 136)
    width, height = item[4:6]
    right, bottom = item[13], item[15]
    if axis == "V":
        width, height = height, width
        right, bottom = bottom, right
    gap = REMOVED[variant]
    offsets = (0, 0) if step < 3 else (3, gap)
    enlarged = variant == "minimum" and step in (4, 5)
    expected = (11, 11) if enlarged else (3, 11 if step == 4 else gap)
    if item[0] != 1 or (width, height) != expected or (right, bottom) != offsets:
        raise AssertionError(f"unexpected cached separator bounds in {name}")
    if 1 <= step <= 3 or (variant == "hidden" and step < 6):
        if any(image):
            raise AssertionError(f"invisible separator drew in {name}")
        return
    # A custom minimum change queues a resize. The trace precedes
    # the deferred resize but the frame includes it.
    mid = 5 if step == 4 else gap // 2
    length = 12 if enlarged and step == 4 else 4
    span = {mid * 32 + k if axis == "H" else k * 32 + mid for k in range(length)}
    if {j for j, alpha in enumerate(image[3::4]) if alpha == 255} != span:
        raise AssertionError(f"unexpected reattached line in {name}")


def write_separators(work):
    write_removed(work)
    for variant, gap in DETACHED.items():
        props = [f"theme_override_constants/separation={gap}", "size=Vector2(1,1)"]
        if variant.endswith("last"):
            props.reverse()
        for axis in ("H", "V"):
            header = f'[gd_scene format=3]\n[node name="Line" type="{axis}Separator"]\n'
            (work / f"separator-{axis}-{variant}.tscn").write_text(header + "\n".join(props) + "\n", encoding="utf-8")
    for variant, properties in VARIANTS.items():
        for axis in ("H", "V"):
            x, y, w, h = (4, 3, 17.75, 5.5) if axis == "H" else (3, 4, 5.5, 17.75)
            scene = f"""[gd_scene format=3]
[node name="Divider" type="{axis}Separator"]
offset_left={x}
offset_top={y}
offset_right={x + w}
offset_bottom={y + h}
{properties}
"""
            (work / f"separator-{axis}-{variant}.tscn").write_text(scene, encoding="utf-8")
    for axis, parent in (("H", "VBox"), ("V", "HBox")):
        preset = 12 if axis == "H" else 11
        line = f"""[gd_scene format=3]
[node name="Line" type="{axis}Separator"]
theme_override_constants/separation=9
layout_mode=1
anchors_preset={preset}
"""
        (work / f"separator-{axis}-stretch.tscn").write_text(line, encoding="utf-8")
        scene = f"""[gd_scene format=3]
[node name="Box" type="{parent}Container"]
offset_left=2
offset_top=2
offset_right=26
offset_bottom=26
[node name="Start" type="ColorRect" parent="."]
layout_mode=2
custom_minimum_size=Vector2(4,4)
color=Color(1,0,0,1)
[node name="Line" type="{axis}Separator" parent="."]
layout_mode=2
[node name="End" type="ColorRect" parent="."]
layout_mode=2
custom_minimum_size=Vector2(5,5)
color=Color(0,1,0,1)
"""
        (work / f"separator-{axis}-box.tscn").write_text(scene, encoding="utf-8")


def add_separators(camera):
    add_removed(camera)
    wait = ("wait", 0, 0, 0)
    for variant in DETACHED:
        for axis in ("H", "V"):
            camera(f"separator {axis} {variant}", 128, [wait, ("separation", 0, 0, 0), wait],
                   f"separator-{axis}-{variant}")
    edits = [wait, ("size", 0, 1, 1), wait, ("separation", 0, 8, 0), wait,
             ("separation", 0, -3, 0), wait, ("size", 0, 13, 14), wait,
             ("visible", 0, 0, 0), wait, ("separation", 0, 16, 0), wait,
             ("visible", 0, 1, 0), wait]
    for variant in VARIANTS:
        for axis in ("H", "V"):
            camera(f"separator {axis} {variant}", 128, edits, f"separator-{axis}-{variant}")
    nested = [wait, ("separation", 2, 9, 0), wait, ("visible", 2, 0, 0), wait,
              ("separation", 2, -3, 0), wait, ("visible", 2, 1, 0), wait,
              ("separation", 2, 6, 0), wait, ("direction", 0, 3, 0), wait]
    for axis in ("H", "V"):
        camera(f"separator {axis} stretch", 128, [wait, ("separation", 0, 0, 0), wait],
               f"separator-{axis}-stretch")
        camera(f"separator {axis} box", 128, nested, f"separator-{axis}-box")


def check_box(name, data, axis, step):
    if len(data) != 72 + 4 * 64 or struct.unpack_from("<I", data, 68) != (4,):
        raise AssertionError(f"missing box controls in {name}")
    rows = list(struct.iter_unpack("<II14f", data[72:]))
    if [row[0] for row in rows] != [0, 1, 2, 3]:
        raise AssertionError(f"wrong child order in {name}")
    if step % 2:
        # Hiding the separator removes one gap. A visible separator
        # with zero minimum still has a gap on each side.
        gap = (4, 9, 9, 9, 0, 6, 6)[step // 2]
        end = (16, 21, 8, 8, 12, 18, 18)[step // 2]
        dim = 1 if axis == "H" else 0
        if axis == "V" and step == 13:
            end = 1
        if rows[2][4 + dim] != gap or rows[3][2 + dim] != end:
            raise AssertionError(f"wrong separator allocation in {name}")


def check_separators(frames, views, ref, stride):
    for i, name in enumerate(frames):
        if not name.startswith("camera separator "):
            continue
        _, _, axis, variant, *action = name.split()
        step = int(action[0]) if action else 0
        data = views[name]
        if variant in REMOVED:
            check_removed(name, data, ref[i * stride + 32:(i + 1) * stride], axis, variant, step)
            continue
        if variant == "box":
            check_box(name, data, axis, step)
            continue
        if len(data) != 136 or struct.unpack_from("<II", data, 68) != (1, 0):
            raise AssertionError(f"missing separator in {name}")
        x, y, w, h = struct.unpack_from("<4f", data, 80)
        image = ref[i * stride + 32:(i + 1) * stride]
        if 10 <= step <= 13:
            if any(image):
                raise AssertionError(f"hidden separator drew in {name}")
            continue
        colors = set(struct.iter_unpack("4B", image))
        colors.discard((0, 0, 0, 0))
        if variant == "rtl":
            if colors != {(26, 102, 51, 204)}:
                raise AssertionError(f"unexpected tint in {name}")
            continue
        # The two adapters round the default half-gray in opposite directions.
        if colors not in ({(127, 127, 127, 255)}, {(128, 128, 128, 255)}):
            raise AssertionError(f"unexpected line color in {name}")
        if variant == "rotated":
            if step <= 1 and image[3::4].count(255) != 16:
                raise AssertionError(f"unexpected transformed coverage in {name}")
            continue
        if axis == "V":
            x, y, w, h = y, x, h, w
        if variant == "stretch":
            gap = 9 if step < 2 else 4
            if (x, y, w, h) != (0, 32 - gap, 32, gap):
                raise AssertionError(f"unexpected edge preset in {name}")
        if variant in DETACHED:
            # The size setter stores the default minimum in the offsets.
            # A larger theme minimum masks it until the live decrease.
            right, bottom = struct.unpack_from("<f4xf", data, 124)
            if axis == "V":
                right, bottom = bottom, right
            gap = max(4, DETACHED[variant]) if step < 2 else 4
            if (w, h, right, bottom) != (3, gap, 3, 4):
                raise AssertionError(f"unexpected detached measurement in {name}")
        if variant == "plain" and step < 8:
            sizes = [(17.75, 5.5), (3, 4), (3, 8), (3, 4)]
            if (w, h) != sizes[step // 2]:
                raise AssertionError(f"wrong size in {name}")
        # The line extends one pixel beyond each end of the integer
        # length. Clipping intersects the original control bounds.
        row = int(y) + int(h) // 2
        start = max(0, int(x) - 1)
        end = min(32, int(x) + int(w) + 1)
        if variant == "clipped":
            start = int(x)
            end = int(x + w + 0.5)
        expected = {row * 32 + col if axis == "H" else col * 32 + row for col in range(start, end)}
        actual = {j for j, alpha in enumerate(image[3::4]) if alpha == 255}
        if actual != expected:
            raise AssertionError(f"unexpected separator span in {name}")
