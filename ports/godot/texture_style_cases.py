"""StyleBoxTexture drawing, margins and shared resource updates."""
import struct

FLAGS = 128 | 65536 | 262144
SIDES = ("left", "top", "right", "bottom")
CONTROLS = ("Panel", "PanelContainer", "HSeparator", "VSeparator")
SIZES = [("size", 0, x, y) for x, y in ((12, 10), (3, 4), (1, 1), (0, 0), (23, 17))]
LIVE = [
    ("skin-margin", 3, 0, 9), ("wait", 0, 0, 0), ("style-margin", 1, 1, 6),
    ("skin-expand", 3, 2, 7), ("skin-axes", 1, 1, 2), ("skin-center", 3, 0, 0),
    ("skin-color", 1, 1, 3), ("skin-size", 3, 24, 20), ("skin-origin", 1, 4, 2),
    ("skin-center", 1, 1, 0), ("skin-image", 3, -1, 0), ("skin-image", 1, 4, 0),
    ("remove", 1, 0, 0), ("skin-margin", 3, 3, 11), ("skin-image", 3, 5, 0),
    ("add", 1, 0, 0), ("wait", 0, 0, 0), ("style-bind", 4, 1, 0),
    ("skin-color", 4, 4, 2), ("style-bind", 3, 5, 0), ("skin-image", 1, -1, 0),
    ("skin-image", 4, 3, 0), ("wait", 0, 0, 0)]
BORDER = dict(texture_margin=(1, 2, 2, 1))
STYLES = {
    "none": dict(BORDER, texture=None),
    "bare": {},
    "solid": dict(BORDER, texture="tile"),
    "hollow": dict(BORDER, texture="tile", draw_center=False),
    "tint": dict(BORDER, texture="tile", modulate_color=(0.5, 1, 0.25, 0.75)),
    "expand": dict(BORDER, texture="tile", expand_margin=(2, 1, 1, 3)),
    "contract": dict(texture="tile", expand_margin=(-4, -4, -2, -2)),
    "reverse": dict(BORDER, region_rect=(7, 5, -6, -4)),
    "crop": dict(BORDER, region_rect=(1, 0, 6, 5), content_margin=(2, -1, 3, 1)),
    "external": dict(texture_margin=(1.25, 0.5, 2, 1.75), region_rect=(0.25, 0.5, 7, 5),
                     expand_margin=(1.5, 0.25, -0.5, 2), content_margin=(3.5, -1, -1, 0)),
    "atlas": dict(BORDER, texture="view", expand_margin=(2, 3, 1, 0)),
    "strip-x": dict(texture="view", region_rect=(2, 1, 0, 4), expand_margin=(3, 1, 3, 2)),
    "strip-y": dict(texture="view", region_rect=(1, 2, 4, 0), expand_margin=(3, 1, 3, 2)),
    "edge-x": dict(texture="view", region_rect=(1, 1, 0, 4), expand_margin=(3, 1, 3, 2)),
    "edge-y": dict(texture="view", region_rect=(1, 1, 4, 0), expand_margin=(3, 1, 3, 2)),
    "miss": dict(BORDER, texture="view", region_rect=(9, 9, 4, 5)),
    "sampler": dict(BORDER, texture="wrapper", axis_stretch_horizontal=1),
    "linear": dict(BORDER, linear=True, axis_stretch_vertical=2, modulate_color=(0.5, 1, 1, 1)),
    **{f"axes{x}{y}": dict(BORDER, axis_stretch_horizontal=x, axis_stretch_vertical=y)
       for x in range(3) for y in range(3)},
}
IMAGES = """[ext_resource type="Texture2D" path="res://art/grid.png" id="grid"]
[ext_resource type="Texture2D" path="res://art/tile.png" id="tile"]
[sub_resource type="AtlasTexture" id="view"]
atlas=ExtResource("grid")
region=Rect2(2,1,5,4)
margin=Rect2(1,1,3,2)
[sub_resource type="CanvasTexture" id="wrapper"]
diffuse_texture=ExtResource("grid")
texture_filter=1"""


def properties(props):
    image = props.get("texture", "grid")
    if image is None:
        yield "texture=null"
    else:
        ref = "ExtResource" if image in ("grid", "tile") else "SubResource"
        yield f'texture={ref}("{image}")'
    for key, value in props.items():
        if key in ("texture", "linear"):
            continue
        if key in ("texture_margin", "expand_margin", "content_margin"):
            for side, n in zip(SIDES, value):
                yield f"{key}_{side}={n}"
        elif key == "region_rect":
            yield f"region_rect=Rect2{value}"
        elif key == "modulate_color":
            yield f"modulate_color=Color{value}"
        else:
            yield f"{key}={str(value).lower()}"


def write_skins(work):
    # Keep the same 15-pixel footprint while sweeping all six-bit
    # significands. At the middle pixel the two nearest texels differ.
    for x in range(64, 128):
        scene = f"""[gd_scene format=3]
[ext_resource type="Texture2D" path="res://art/grid.png" id="grid"]
[sub_resource type="StyleBoxTexture" id="s"]
texture=ExtResource("grid")
[node name="Root" type="Panel"]
offset_left=8
offset_top=2
offset_right={8 + x / 4}
offset_bottom=8
scale=Vector2({60 / x},1)
texture_filter=1
theme_override_styles/panel=SubResource("s")
"""
        (work / f"skin-span{x}.tscn").write_text(scene, encoding="utf-8")

    for name, props in STYLES.items():
        fields = "\n".join(properties(props))
        if name == "external":
            resource = f'[gd_resource type="StyleBoxTexture" format=3]\n{IMAGES}\n[resource]\n{fields}\n'
            (work / "skin.tres").write_text(resource, encoding="utf-8")
            decl = '[ext_resource type="StyleBoxTexture" path="res://skin.tres" id="a"]'
            ref = 'ExtResource("a")'
        else:
            decl = f'{IMAGES}\n[sub_resource type="StyleBoxTexture" id="a"]\n{fields}'
            ref = 'SubResource("a")'
        for cls in CONTROLS:
            key = "panel" if cls.startswith("Panel") else "separator"
            scene = f"""[gd_scene format=3]
{decl}
[node name="Root" type="{cls}"]
offset_left=5
offset_top=6
offset_right=24.75
offset_bottom=21.5
texture_filter={2 if props.get("linear") or name == "sampler" else 1}
theme_override_styles/{key}={ref}
"""
            if cls == "PanelContainer":
                scene += '[node name="Child" type="Control" parent="."]\ncustom_minimum_size=Vector2(3,2)\n'
            (work / f"skin-{name}-{cls}.tscn").write_text(scene, encoding="utf-8")
    scene = f"""[gd_scene format=3]
[ext_resource type="StyleBoxTexture" path="res://skin.tres" id="a"]
{IMAGES}
[sub_resource type="StyleBoxTexture" id="b"]
texture=ExtResource("tile")
[sub_resource type="StyleBoxTexture" id="c"]
texture=SubResource("view")
[node name="Root" type="Control"]
texture_filter=1
[node name="A" type="PanelContainer" parent="."]
offset_left=2
offset_top=3
offset_right=17
offset_bottom=16
theme_override_styles/panel=ExtResource("a")
[node name="Child" type="Control" parent="A"]
custom_minimum_size=Vector2(3,2)
[node name="B" type="HSeparator" parent="."]
offset_left=2
offset_top=19
offset_right=29
offset_bottom=30
theme_override_styles/separator=ExtResource("a")
[node name="C" type="Panel" parent="."]
offset_left=22
offset_top=2
offset_right=29
offset_bottom=9
theme_override_styles/panel=SubResource("b")
[node name="D" type="Panel" parent="."]
offset_left=22
offset_top=11
offset_right=29
offset_bottom=18
theme_override_styles/panel=SubResource("c")
"""
    (work / "skin-live.tscn").write_text(scene, encoding="utf-8")


def add_skins(camera):
    for name in STYLES:
        for cls in CONTROLS:
            camera(f"skin {name} {cls}", FLAGS, SIZES, f"skin-{name}-{cls}")
    camera("skin live", FLAGS, LIVE, "skin-live")
    for x in range(64, 128):
        camera(f"skin span{x} Panel", FLAGS, [], f"skin-span{x}")


STYLE = struct.Struct("<IiIiI12f")
TEXTURE = struct.Struct("<Ii8f3I8f")


def expected_styles(name, step):
    def box(**props):
        return dict(dict(texture="grid", texture_margin=(0,) * 4, expand_margin=(0,) * 4,
                         content_margin=(-1,) * 4, region_rect=(0,) * 4, modulate_color=(1,) * 4,
                         axis_stretch_horizontal=0, axis_stretch_vertical=0, draw_center=True), **props)

    if name.startswith("span"):
        return {0: box()}
    if name != "live":
        return {0: box(**STYLES[name])}
    shared = box(**STYLES["external"])
    holders = {1: shared, 3: shared, 4: box(texture="tile"), 5: box(texture="view")}
    for op, node, a, b in LIVE[:step]:
        if op in ("remove", "wait", "add"):
            continue
        style = holders[node]
        if op == "style-bind":
            holders[node] = holders[a]
        elif op == "skin-image":
            style["texture"] = None if a < 0 else holders[a]["texture"]
        elif op in ("style-margin", "skin-margin", "skin-expand"):
            key = {"style-margin": "content_margin", "skin-margin": "texture_margin",
                   "skin-expand": "expand_margin"}[op]
            values = list(style[key])
            values[a] = b / 4
            style[key] = values
        elif op == "skin-axes":
            style.update(axis_stretch_horizontal=a, axis_stretch_vertical=b)
        elif op == "skin-center":
            style["draw_center"] = bool(a)
        elif op == "skin-color":
            style["modulate_color"] = (a / 4, 0.5, 0.75, b / 4)
        elif op == "skin-origin":
            style["region_rect"] = (a / 4, b / 4, *style["region_rect"][2:])
        elif op == "skin-size":
            style["region_rect"] = (*style["region_rect"][:2], a / 4, b / 4)
        else:
            raise AssertionError(op)
    return holders


def check_skins(frames, views, ref, stride):
    # A half-pixel bottom border and UNORM blending distinguish
    # the two profiles. Require a consistent pair on the same device.
    i = frames.index("camera skin hollow Panel")
    hollow = sum(alpha != 0 for alpha in ref[i * stride + 35:(i + 1) * stride:4])
    if hollow not in (79, 96):
        raise AssertionError("wrong hollow patch coverage")
    tint = bytes((95 if hollow == 79 else 96, 0, 48, 191))
    initial = {}
    for i, frame in enumerate(frames):
        if not frame.startswith("camera skin "):
            continue
        _, _, name, *tail = frame.split()
        cls = "" if name == "live" else tail.pop(0)
        step = int(tail[0]) if tail else 0
        holders = expected_styles(name, step)
        data = views[frame]
        count = 6 if name == "live" else 2 if cls == "PanelContainer" else 1
        first = 72 + count * 64
        second = first + 4 + len(holders) * STYLE.size
        if (len(data) != second + 4 + len(holders) * TEXTURE.size
                or struct.unpack_from("<I", data, 68)[0] != count
                or any(struct.unpack_from("<I", data, off)[0] != len(holders) for off in (first, second))):
            raise AssertionError(f"incomplete texture style records in {frame}")
        for idx, (node, box) in enumerate(holders.items()):
            owner = next(j for j, v in holders.items() if box is v)
            image = box["texture"]
            source = next((j for j, v in holders.items() if image and v["texture"] == image), -1)
            content = box["content_margin"]
            edges = box["texture_margin"]
            pad = [b if a < 0 else a for a, b in zip(content, edges)]
            w, h = max(0, pad[0] + pad[2]), max(0, pad[1] + pad[3])
            style = STYLE.pack(node, owner, 4, 0, 0, *content, w, h, *([0] * 6))
            patch = TEXTURE.pack(node, source, *edges, *box["expand_margin"], box["axis_stretch_horizontal"],
                                 box["axis_stretch_vertical"], box["draw_center"], *box["region_rect"],
                                 *box["modulate_color"])
            p, q = first + 4 + idx * STYLE.size, second + 4 + idx * TEXTURE.size
            if data[p:p + STYLE.size] != style or data[q:q + TEXTURE.size] != patch:
                raise AssertionError(f"wrong texture style on node {node} in {frame}")
        if cls == "PanelContainer":
            sizes = [(19.75, 15.5)] + [(x, y) for _, _, x, y in SIZES]
            x, y = sizes[step]
            parent = (5, 6, max(x, w + 3), max(y, h + 2))
            x, y = sizes[step - 1]
            child = (pad[0], pad[1], max(x - w, 3), max(y - h, 2)) if step else (0, 0, 3, 2)
            if struct.unpack_from("<4f", data, 80) != parent or struct.unpack_from("<4f", data, 144) != child:
                raise AssertionError(f"incorrect child fit in {frame}")
        pixels = ref[i * stride + 32:(i + 1) * stride]
        covered = sum(alpha != 0 for alpha in pixels[3::4])
        if name.startswith("span"):
            width = int(name[4:]) / 4
            if covered != 71 or struct.unpack_from("<4f", data, 80) != (8, 2, width, 6):
                raise AssertionError(f"wrong patch span in {frame}")
        if name in ("none", "strip-x", "strip-y") and covered:
            raise AssertionError(f"missing or empty texture drew pixels in {frame}")
        if name in ("edge-x", "edge-y") and cls == "Panel" and covered != [468, 234, 63, 28, 18, 580][step]:
            raise AssertionError(f"edge contact must preserve the original source in {frame}")
        if name == "atlas" and cls == "Panel" and step == 4 and covered != 8:
            raise AssertionError(f"expansion lost on a zero-sized panel in {frame}")
        if cls == "Panel" and not step:
            initial[name] = pixels
        if name == "live":
            child = (0, 0, 3, 2) if step == 0 else (3.5, 0.5, 9.5, 12.5) if step <= 3 else (3.5, 1.5, 9.5, 11.5)
            if struct.unpack_from("<4f", data, 208) != child:
                raise AssertionError(f"incorrect shared padding in {frame}")
            if step in (11, 12, 21) and covered != {11: 73, 12: 451, 21: 24}[step]:
                raise AssertionError(f"incorrect shared texture coverage in {frame}")
        if cls == "Panel" and name in ("solid", "hollow", "expand", "tint", "contract", "reverse"):
            area = {"hollow": [hollow, 57, 12, 1, 0, 111], "expand": [437, 210, 48, 20, 12, 546],
                    "contract": [126, 24, 6, 25, 36, 187], "reverse": [216, 83, 6, 1, 0, 282]}
            if covered != area.get(name, [300, 120, 12, 1, 0, 391])[step]:
                raise AssertionError(f"incorrect border coverage in {frame}")
            offset = (6 * 32 + 5) * 4
            if name == "tint" and covered and pixels[offset:offset + 4] != tint:
                raise AssertionError(f"incorrect tint in {frame}")
    if len({initial[f"axes{x}{y}"] for x in range(3) for y in range(3)}) != 9:
        raise AssertionError("stretch, tile and tile-fit must differ on each axis")
    if initial["sampler"] != initial["axes10"] or initial["atlas"] == initial["miss"]:
        raise AssertionError("incorrect texture sampler or atlas crop")
