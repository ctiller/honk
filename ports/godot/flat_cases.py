"""StyleBoxFlat resource, geometry and layout comparisons."""
import struct


SIDES = ("left", "top", "right", "bottom")
CORNERS = ("top_left", "top_right", "bottom_right", "bottom_left")
CONTROLS = ("Panel", "PanelContainer", "HSeparator", "VSeparator")
FLAGS = 128 | 65536 | 131072
BASE = dict(bg_color=(0.6, 0.6, 0.6, 1), draw_center=True, skew=(0, 0),
            border_width=(0,) * 4, border_color=(0.8, 0.8, 0.8, 1), border_blend=False,
            corner_radius=(0,) * 4, corner_detail=8, expand_margin=(0,) * 4,
            shadow_color=(0, 0, 0, 0.6), shadow_size=0, shadow_offset=(0, 0),
            anti_aliasing=True, anti_aliasing_size=1, content_margin=(-1,) * 4)
EDGE = dict(border_width=(2, 3, 4, 1), bg_color=(0.125, 0.5, 0.25, 0.75),
            border_color=(1, 0.25, 0, 0.5))
ROUND = dict(EDGE, corner_radius=(8, 1, 4, 5))
SHADOW = dict(shadow_offset=(1.5, -0.75), shadow_size=4, shadow_color=(0, 0.25, 1, 0.75))
SKEW_COLORS = dict(bg_color=(0.73, 0.49, 0.26, 0.39), border_color=(0.35, 0.57, 0.92, 0.83),
                   shadow_offset=(1.43, 0.68), shadow_color=(0.26, 0.27, 0.49, 0.72))
ROTATED = {
    "tilt": ("VSeparator", 0.125, []),
    "twist": ("Panel", -0.48, [("size", 0, 4, 16), ("flat-radius", 0, 0, 22)]),
}
VARIANTS = {
    "tilt": dict(SKEW_COLORS, border_width=(6, 1, 7, 3), shadow_size=1, draw_center=False,
                 border_blend=True, anti_aliasing_size=9, skew=(-0.375, -0.75),
                 corner_radius=(10, 4, 0, -2), expand_margin=(-1.75, 1, 2.25, -1.5)),
    "twist": dict(SKEW_COLORS, border_width=(0, 7, 6, 3), shadow_size=6, anti_aliasing_size=3,
                  skew=(0.125, 0.625), corner_radius=(13, 2, 24, 13), corner_detail=13,
                  expand_margin=(0.75, -2, 0.75, 0.25)),

    "plain": {},
    "edges": EDGE,
    "round": ROUND,
    "hard": dict(ROUND, anti_aliasing=False, corner_detail=3),
    "mixed": dict(ROUND, border_width=(0, 2, 0, 4), anti_aliasing_size=1.75),
    "hollow": dict(ROUND, draw_center=False),
    "blend": dict(ROUND, border_blend=True),
    "fade": dict(EDGE, border_blend=True, draw_center=False, expand_margin=(2, -0.5, 1, 3)),
    "shadow": SHADOW,
    "skew": dict(EDGE, skew=(0.25, -0.125)),
    "overflow": dict(border_width=(35, 23, 13, 5), corner_radius=(100, 30, 9, 15), corner_detail=0),
    "thin": dict(corner_radius=(0, 13, 5, 1), anti_aliasing_size=0, corner_detail=30),
    "wide": dict(ROUND, anti_aliasing_size=12, content_margin=(1.25, 3.75, -1, 1)),
    "contracted": dict(border_width=(8, 0, 8, 1), draw_center=False, anti_aliasing_size=2,
                       skew=(0.25, -0.625), corner_radius=(25, -2, 28, 24), corner_detail=3,
                       expand_margin=(-0.5, -1.5, -0.25, -0.5), border_color=(0.25, 0, 1, 0.75)),
    "external": dict(ROUND, **SHADOW, skew=(-0.125, 0.25), expand_margin=(1, 0.5, -0.25, 2),
                     corner_detail=11, anti_aliasing_size=1.25, content_margin=(1.5, -1, 0, 2)),
}
CONTRACT = [("size", 0, 18, 10), ("flat-radius", 0, 2, 2), ("flat-detail", 0, -2, 0), ("flat-width", 0, 2, 6)]
SIZES = [("size", 0, x, y) for x, y in ((12, 12), (3, 9), (1, 1), (0, 0), (19, 21))]
LIVE = [
    ("flat-width", 3, 0, 5), ("wait", 0, 0, 0), ("style-margin", 1, 1, 5),
    ("flat-radius", 1, 1, 18), ("flat-expand", 3, 3, -3), ("flat-shadow", 1, 3, 0),
    ("flat-offset", 3, -4, 5), ("flat-skew", 1, 2, -1), ("flat-aa", 3, 1, 7),
    ("flat-detail", 1, 1, 0), ("flat-detail", 3, 24, 0), ("flat-blend", 1, 1, 0),
    ("flat-center", 3, 0, 0), ("flat-color", 1, 4, 2), ("flat-edge", 1, 3, 4),
    ("flat-shade", 3, 2, 3), ("flat-center", 1, 1, 0), ("flat-aa", 3, 0, 0),
    ("flat-blend", 1, 0, 0), ("remove", 1, 0, 0), ("flat-width", 3, 2, 6),
    ("add", 1, 0, 0), ("wait", 0, 0, 0), ("style-bind", 3, 4, 0),
    ("flat-radius", 4, 0, 9), ("flat-width", 1, 3, 5), ("style-bind", 4, 1, 0),
    ("flat-color", 4, 0, 3), ("wait", 0, 0, 0)]


def properties(props):
    for key, value in props.items():
        if key in ("border_width", "expand_margin", "corner_radius", "content_margin"):
            for side, n in zip(CORNERS if key == "corner_radius" else SIDES, value):
                yield f"{key}_{side}={n}"
        elif isinstance(value, tuple):
            kind = "Color" if len(value) == 4 else "Vector2"
            yield f"{key}={kind}{value}"
        else:
            yield f"{key}={str(value).lower()}"


def write_flat(work):
    for name, props in VARIANTS.items():
        fields = "\n".join(properties(props))
        if name == "external":
            resource = f'[gd_resource type="StyleBoxFlat" format=3]\n[resource]\n{fields}\n'
            (work / "flat.tres").write_text(resource, encoding="utf-8")
            decl = '[ext_resource type="StyleBoxFlat" path="res://flat.tres" id="a"]'
            ref = 'ExtResource("a")'
        else:
            decl = f'[sub_resource type="StyleBoxFlat" id="a"]\n{fields}'
            ref = 'SubResource("a")'
        if name in ROTATED:
            cls, rotation, _ = ROTATED[name]
            key = "separator" if cls == "VSeparator" else "panel"
            for depth in (0, 1):
                parent = ' parent="."' if depth else ""
                root = '[node name="Root" type="Node2D"]' if depth else ""
                scene = f"""[gd_scene format=3]
{decl}
{root}
[node name="Box" type="{cls}"{parent}]
rotation={rotation}
scale=Vector2(1.125,0.875)
offset_left=5.5
offset_top=5
offset_right=24.25
offset_bottom=26.5
theme_override_styles/{key}={ref}
"""
                (work / f"flat-{name}-{depth}.tscn").write_text(scene, encoding="utf-8")
            continue
        for cls in (("HSeparator",) if name == "contracted" else CONTROLS):
            key = "panel" if cls.startswith("Panel") else "separator"
            scene = f"""[gd_scene format=3]
{decl}
[node name="Root" type="{cls}"]
offset_left=5
offset_top=6
offset_right=24.75
offset_bottom=21.5
theme_override_styles/{key}={ref}
"""
            if name == "contracted":
                scene = scene.replace("offset_left=5", "offset_left=5.5").replace("offset_top=6", "offset_top=5")
            if cls == "PanelContainer":
                scene += '[node name="Child" type="Control" parent="."]\ncustom_minimum_size=Vector2(3,2)\n'
            (work / f"flat-{name}-{cls}.tscn").write_text(scene, encoding="utf-8")
        if name not in ("edges", "external"):
            continue
        scene = f"""[gd_scene format=3]
{decl}
[sub_resource type="StyleBoxFlat" id="b"]
{fields}
[node name="Root" type="Control"]
[node name="A" type="PanelContainer" parent="."]
offset_left=2
offset_top=3
offset_right=18
offset_bottom=17
theme_override_styles/panel={ref}
[node name="Child" type="ColorRect" parent="A"]
color=Color(0,1,0,0.25)
custom_minimum_size=Vector2(2,3)
[node name="B" type="HSeparator" parent="."]
offset_left=3
offset_top=19
offset_right=27
offset_bottom=30
theme_override_styles/separator={ref}
[node name="C" type="Panel" parent="."]
offset_left=21
offset_top=3
offset_right=30
offset_bottom=15
theme_override_styles/panel=SubResource("b")
"""
        (work / f"flat-{name}-live.tscn").write_text(scene, encoding="utf-8")


def add_flat(camera):
    for name in VARIANTS:
        if name in ROTATED:
            for depth in (0, 1):
                edits = [(op, depth, a, b) for op, _, a, b in ROTATED[name][2]]
                camera(f"flat {name} {depth}", FLAGS, edits, f"flat-{name}-{depth}")
            continue
        for cls in (("HSeparator",) if name == "contracted" else CONTROLS):
            camera(f"flat {name} {cls}", FLAGS, CONTRACT if name == "contracted" else SIZES, f"flat-{name}-{cls}")
    for name in ("edges", "external"):
        camera(f"flat {name} live", FLAGS, LIVE, f"flat-{name}-live")


STYLE = struct.Struct("<IiIiI12f")
FLAT = struct.Struct("<I4fI2f4i4fI5i8fi2fIf")


def expected_boxes(name, cls, step):
    # Follow references without relying on the order of the loader's slots.
    initial = BASE | VARIANTS[name]
    holders = {0: initial}
    edits = []
    if cls == "live":
        holders = {1: initial, 3: initial, 4: initial.copy()}
        edits = LIVE
    elif name in ROTATED:
        holders = {int(cls): initial}
        edits = [(op, int(cls), a, b) for op, _, a, b in ROTATED[name][2]]
    elif name == "contracted":
        edits = CONTRACT
    for op, node, a, b in edits[:step]:
        if op == "style-bind":
            holders[node] = holders[a]
            continue
        if not (op.startswith("flat-") or op == "style-margin"):
            continue
        box = holders[node]
        side_keys = {"flat-width": "border_width", "flat-radius": "corner_radius",
                     "flat-expand": "expand_margin", "style-margin": "content_margin"}
        if op in side_keys:
            key = side_keys[op]
            values = list(box[key])
            values[a] = b / 4 if key.endswith("margin") else b
            box[key] = values
        else:
            box.update({
                "flat-shadow": dict(shadow_size=a),
                "flat-offset": dict(shadow_offset=(a / 4, b / 4)),
                "flat-skew": dict(skew=(a / 8, b / 8)),
                "flat-aa": dict(anti_aliasing=bool(a), anti_aliasing_size=b / 4),
                "flat-detail": dict(corner_detail=a),
                "flat-blend": dict(border_blend=bool(a)),
                "flat-center": dict(draw_center=bool(a)),
                "flat-color": dict(bg_color=(a / 4, 0.25, 0.5, b / 4)),
                "flat-edge": dict(border_color=(0.75, a / 4, 0, b / 4)),
                "flat-shade": dict(shadow_color=(0.25, 0, a / 4, b / 4)),
            }[op])
    return holders


def expected_flat(node, box):
    return FLAT.pack(node, *box["bg_color"], box["draw_center"], *box["skew"],
                     *box["border_width"], *box["border_color"], box["border_blend"],
                     *box["corner_radius"], min(20, max(1, box["corner_detail"])), *box["expand_margin"],
                     *box["shadow_color"], box["shadow_size"], *box["shadow_offset"],
                     box["anti_aliasing"], min(10, max(0.01, box["anti_aliasing_size"])))


def check_flat(frames, views, ref, stride):
    for i, frame in enumerate(frames):
        if not frame.startswith("camera flat "):
            continue
        _, _, name, cls, *action = frame.split()
        step = int(action[0]) if action else 0
        holders = expected_boxes(name, cls, step)
        data = views[frame]
        controls = 5 if cls == "live" else 2 if cls == "PanelContainer" else 1
        first = 72 + controls * 64
        second = first + 4 + len(holders) * STYLE.size
        if (len(data) != second + 4 + len(holders) * FLAT.size
                or struct.unpack_from("<I", data, 68)[0] != controls
                or any(struct.unpack_from("<I", data, pos)[0] != len(holders) for pos in (first, second))):
            raise AssertionError(f"incomplete flat records in {frame}")
        for index, (node, box) in enumerate(holders.items()):
            owner = next(k for k, v in holders.items() if box is v)
            margins = box["content_margin"]
            pad = [b if a < 0 else a for a, b in zip(margins, box["border_width"])]
            w, h = max(0, pad[0] + pad[2]), max(0, pad[1] + pad[3])
            style = STYLE.pack(node, owner, 3, 0, 0, *margins, w, h, *([0] * 6))
            p = first + 4 + index * STYLE.size
            q = second + 4 + index * FLAT.size
            if data[p:p + STYLE.size] != style or data[q:q + FLAT.size] != expected_flat(node, box):
                raise AssertionError(f"wrong flat resource on {node} in {frame}")
        if cls == "PanelContainer":
            # The child's trace precedes the sort for this size setter.
            sizes = [(19.75, 15.5)] + [(x, y) for _, _, x, y in SIZES]
            x, y = sizes[step]
            parent = (5, 6, max(x, w + 3), max(y, h + 2))
            x, y = sizes[step - 1]
            child = (pad[0], pad[1], max(x - w, 3), max(y - h, 2)) if step else (0, 0, 3, 2)
            if struct.unpack_from("<4f", data, 80) != parent or struct.unpack_from("<4f", data, 144) != child:
                raise AssertionError(f"incorrect fit in {frame}")
        pixels = ref[i * stride + 32:(i + 1) * stride]
        covered = sum(alpha != 0 for alpha in pixels[3::4])
        blank = ((cls == "Panel" and step == 4 and name not in ("fade", "external"))
                 or (cls == "HSeparator" and not h) or (cls == "VSeparator" and not w))
        if (not covered) != blank:
            raise AssertionError(f"incorrect coverage in {frame}")
        if cls == "Panel" and name in ("plain", "edges") and covered != (300, 144, 27, 1, 0, 399)[step]:
            raise AssertionError(f"incorrect rectangle in {frame}")
        if name == "contracted" and step >= 2:
            start = (16 * 32 + 23) * 4
            if pixels[start:start + 4] != bytes((18, 0, 73, 73)):
                raise AssertionError(f"contracted border in {frame}")
