"""Rim and backlighting on materials shared by the mobile renderers."""
if __package__:
    from .primitive_cases import packed
else:
    from primitive_cases import packed


def plans():
    rim = "rim_enabled = true"
    back = "backlight_enabled = true"
    white = "backlight = Color(1,1,1,1)"
    gray = "backlight = Color(0.5,0.5,0.5,1)"
    tint = "albedo_color = Color(0.5,0.75,0.25,1)"
    color = "backlight = Color(0.25,0.5,0.75,0.125)"
    rmap = 'rim_texture = ExtResource("c")'
    bmap = 'backlight_texture = ExtResource("c")'
    both = (rim, back, rmap, bmap)
    normals = 'normal_enabled = true\nnormal_texture = ExtResource("n")'
    glow = 'emission_enabled = true\nemission_texture = ExtResource("grid")\nemission_energy_multiplier = 0.25'
    shift = "uv1_scale = Vector3(-2,1.5,1)\nuv1_offset = Vector3(1.25,-0.25,0)"
    orm = 'ao_enabled = true\nao_light_affect = 1\norm_texture = ExtResource("c")'

    def scene(*fields, angle=180, energy=0.25, diffuse=1, spec=2, filt=0, shape="QuadMesh",
              packed=False, kind="DirectionalLight3D", extra="", perspective=False):
        material = "ORMMaterial3D" if packed else "StandardMaterial3D"
        size = "size = Vector2(3,2)" if shape == "QuadMesh" else ""
        lens = "fov = 50" if perspective else "projection = 1\nsize = 2"
        props = "\n".join(fields)
        lamp = f"""
[node name="Lamp" type="{kind}" parent="."]
position = Vector3(0,0,-2)
rotation_degrees = Vector3(0,{angle},0)
light_energy = {energy}
""" if kind else ""
        return f"""[gd_scene format=3]
[ext_resource type="Texture2D" path="res://channels.png" id="c"]
[ext_resource type="Texture2D" path="res://grid.png" id="grid"]
[ext_resource type="Texture2D" path="res://slopes.png" id="n"]
[ext_resource type="Texture2D" path="res://other.png" id="o"]
[sub_resource type="{material}" id="mat"]
diffuse_mode = {diffuse}
specular_mode = {spec}
texture_filter = {filt}
{props}
[sub_resource type="{shape}" id="mesh"]
material = SubResource("mat")
{size}
[node name="Root" type="Node3D"]
[node name="Model" type="MeshInstance3D" parent="."]
mesh = SubResource("mesh")
[node name="View" type="Camera3D" parent="."]
position = Vector3(0,0,3)
{lens}
{lamp}{extra}"""

    yield "dark", scene()
    yield "front", scene(angle=0)
    yield "off", scene(white, bmap, rmap, "rim = 0.75")
    yield "disabled", scene(*both, "rim_enabled = false\nbacklight_enabled = false")
    yield "no-lamp", scene(*both, kind=None)
    yield "unlit", scene(*both, "shading_mode = 0")
    yield "back", scene(back, white)
    yield "back-empty", scene(back)
    yield "back-null", scene(back, bmap, "backlight_texture = null")
    yield "back-front", scene(back, white, angle=0)
    yield "back-gray", scene(back, gray)
    yield "back-color", scene(back, color)
    yield "back-opaque", scene(back, "backlight = Color(0.25,0.5,0.75,1)")
    yield "back-add", scene(back, bmap, color)
    yield "back-grid", scene(back, 'backlight_texture = ExtResource("grid")')
    yield "rim", scene(rim)
    yield "rim-null", scene(rim, rmap, "rim_texture = null")
    yield "rim-default", scene(rim, tint)
    yield "rim-grid", scene(rim, 'rim_texture = ExtResource("grid")')
    yield "rim-rg", scene(rim, tint, 'rim_texture = ExtResource("n")')
    yield "rim-ignore-ba", scene(rim, tint, 'rim_texture = ExtResource("o")')
    for value in (0, 0.25, 0.5, 0.75, 1):
        yield f"strength-{value}", scene(rim, f"rim = {value}")
        yield f"tint-{value}", scene(rim, tint, f"rim_tint = {value}")
        yield f"metal-{value}", scene(rim, back, white, f"metallic = {value}", energy=0.125)
    for rough in (0, 0.5, 0.75, 0.875, 0.9375, 0.98, 1):
        yield f"rough-{rough}", scene(rim, f"roughness = {rough}")
    for mode in range(4):
        yield f"diffuse-{mode}", scene(back, gray, angle=60, diffuse=mode)
        yield f"combined-{mode}", scene(rim, back, color, tint, "rim = 0.25", angle=30, diffuse=mode)
        for tag, fields in (("rim", (rim, rmap, tint)), ("back", (back, bmap))):
            yield f"{tag}-map-{mode}", scene(*fields, filt=mode)
            yield f"{tag}-repeat-{mode}", scene(*fields, shift, filt=mode)
            yield f"{tag}-clamp-{mode}", scene(*fields, shift, "texture_repeat = false", filt=mode)
    yield "shared", scene(*both)
    yield "shared-color", scene(*both, 'albedo_texture = ExtResource("c")')
    yield "normal", scene(*both, normals)
    # The half steps on either side of unit normal depth are asymmetric.
    # Amplify the residual on tangential normals without using GGX.
    layer = 'detail_enabled = true\ndetail_normal = ExtResource("n")'
    for side, angle in (("front", 0), ("rear", 180)):
        for tag, fields in (("base", [normals]), ("detail", [layer]), ("both", [normals, layer])):
            for depth in (0.99951171875, 1, 1.0009765625):
                yield f"depth-{side}-{tag}-{depth}", scene(*fields, f"normal_scale = {depth}", angle=angle, energy=512)
    yield "rear-ggx", scene(normals, "roughness = 0.6", spec=0)
    yield "rear-shared", scene(*both, normals, "roughness = 0.6", spec=0)
    yield "normal-gloss", scene(rim, normals, "roughness = 0.875")
    yield "packed", scene(*both, orm, packed=True)
    yield "detail", scene(*both, orm, normals, glow, 'detail_enabled = true\ndetail_albedo = ExtResource("grid")',
                          packed=True)
    yield "glow", scene(*both, glow)
    yield "spec", scene(*both, "roughness = 0.5", spec=0, angle=40)
    yield "sphere", scene(rim, "roughness = 0.875", shape="SphereMesh", kind="DirectionalLight3D")
    yield "perspective", scene(rim, "roughness = 0.9375", perspective=True)
    for kind in ("OmniLight3D", "SpotLight3D"):
        yield f"{kind}-rim", scene(rim, kind=kind, energy=1)
        yield f"{kind}-back", scene(back, white, kind=kind, energy=1)
        yield f"{kind}-both", scene(rim, back, white, kind=kind, energy=1)
    for name, kind, sign in (("more", "", "false"), ("less", "", "true"), ("red", "light_color = Color(1,0,0,1)", "false")):
        extra = f"""
[node name="Second" type="DirectionalLight3D" parent="."]
rotation_degrees = Vector3(0,180,0)
light_energy = 0.125
light_negative = {sign}
{kind}
"""
        yield name, scene(*both, extra=extra)
    for tag, fields in (("rim", (rim,)), ("back", (back, white)), ("both", (rim, back, white))):
        yield f"omni-dim-{tag}", scene(*fields, kind="OmniLight3D", energy=0.25)
    yield "normal-side", scene(*both, normals, angle=60)
    yield "side", scene(*both, angle=60)
    yield "rim-low", scene(rim, "roughness = 0.5", normals)
    yield "back-spec", scene(back, white, "roughness = 0.5", spec=0, angle=40)


def add_diffuse(work, corpus):
    for key, source in plans():
        name = "diffuse-" + key
        (work / "primitive" / f"{name}.tscn").write_text(source)
        corpus[name] = packed(name + ".tscn")


def validate_diffuse(frames):
    def frame(label):
        return frames["diffuse-" + label]

    def same(*labels):
        if len({frame(k) for k in labels}) != 1:
            raise AssertionError(f"unexpected diffuse variation in {labels}")

    def distinct(*labels):
        if len({frame(k) for k in labels}) != len(labels):
            raise AssertionError(f"missing diffuse variation in {labels}")

    same("dark", "off", "disabled", "no-lamp", "back-empty", "back-null", "strength-0", "metal-1")
    same("front", "back", "back-front")
    same("back-color", "back-opaque")
    same("rim", "rim-null", "strength-1", "rough-1")
    same("rim-default", "tint-0.5")
    same("rim-rg", "rim-ignore-ba")
    for tag in ("rim", "back"):
        for mapping in ("map", "repeat", "clamp"):
            for mode in (0, 1):
                same(f"{tag}-{mapping}-{mode}", f"{tag}-{mapping}-{mode + 2}")
        distinct(*(f"{tag}-{mapping}-{mode}" for mapping in ("map", "repeat", "clamp") for mode in (0, 1)))
    for key in ("strength", "tint", "metal"):
        distinct(*(f"{key}-{v}" for v in (0, 0.25, 0.5, 0.75, 1)))
    distinct("rough-0.75", "rough-0.875", "rough-0.9375", "rough-0.98", "rough-1")
    distinct("dark", "back", "back-gray", "back-color", "back-add", "back-map-0")
    distinct("shared", "shared-color", "glow", "packed", "detail", "spec", "more", "less", "red")
    distinct("normal-side", "side", "normal-gloss", "rim-low")
    depths = (0.99951171875, 1, 1.0009765625)
    for side in ("front", "rear"):
        same(*(f"depth-{side}-detail-{d}" for d in depths))
        for d in depths:
            same(f"depth-{side}-base-{d}", f"depth-{side}-both-{d}")
    distinct("depth-front-base-0.99951171875", "depth-front-base-1", "dark")
    distinct("depth-rear-base-1.0009765625", "depth-rear-base-1", "rear-ggx")
    distinct("rear-shared", "rear-ggx", "normal")
    for kind in ("omni-dim", "SpotLight3D"):
        distinct("dark", "unlit", *(f"{kind}-{key}" for key in ("rim", "back", "both")))
    if frame("dark") != bytes((0, 0, 0, 255)) * 1536 or frame("unlit") != b"\xff" * 6144:
        raise AssertionError("missing dark or unshaded control")
    # Only the red stripe contributes to the rim on a white surface.
    # Backlighting samples all three channels and ignores texture alpha.
    for y in range(32):
        for x in range(48):
            start = (y * 48 + x) * 4
            expected = frame("rim" if x < 16 else "dark")[:4]
            if frame("rim-grid")[start:start + 4] != expected:
                raise AssertionError("incorrect red rim channel")
            level = frame("back")[0]
            if frame("back-grid")[start:start + 4] != bytes((level * (x < 16), level * (16 <= x < 32), level * (y >= 16), 255)):
                raise AssertionError("incorrect RGB backlight sample")
    for key, data in frames.items():
        if not key.startswith("diffuse-"):
            continue
        if key in ("diffuse-sphere", "diffuse-perspective"):
            if set(data[3::4]) != {0, 255} or len(set(data[::4])) < 3:
                raise AssertionError(f"missing lit silhouette in {key}")
        elif data[3::4] != b"\xff" * 1536:
            raise AssertionError(f"incorrect coverage in {key}")


def compare_diffuse(label, ref, got, iris):
    # Count pixels per scene. Wider steps have a separate allowance
    # per pair of codes, counted in channels, including the first
    # nonzero RGB10 step on an opaque surface.
    if iris:
        limits = {"rough-0.9375": 16, "rough-0.98": 28, "normal-gloss": 22, "packed": 5,
                  "spec": 86, "sphere": 36, "perspective": 24, "rim-low": 5, "back-spec": 7}
        steps = {"sphere": {(166, 168): 3, (221, 223): 3}, "perspective": {(25, 28): 48},
                 "rim-low": {(0, 6): 3}}
        limits.update({"rear-ggx": 22, "rear-shared": 22})
        steps["rear-ggx"] = {(13, 18): 12, (18, 22): 9, (22, 25): 12, (25, 28): 6,
                             (34, 36): 3, (36, 38): 3, (38, 40): 3, (42, 44): 3}
    else:
        limits = {"rough-0.875": 8, "rough-0.9375": 4, "rough-0.98": 64,
                  "rim-map-1": 4, "rim-map-3": 4, "normal-gloss": 22, "packed": 4,
                  "spec": 15, "sphere": 29, "perspective": 8, "rim-low": 3, "back-spec": 1}
        steps = {"rough-0.875": {(22, 25): 24}, "normal-gloss": {(22, 25): 3},
                 "packed": {(62, 64): 1}, "sphere": {(0, 6): 12}}
        limits.update({"rear-ggx": 2, "rear-shared": 7})
        steps["rear-ggx"] = {(0, 6): 3}
    budget = steps.get(label, {})
    limit = limits.get(label, 0)
    gray = label not in {"packed", "spec", "rim-map-1", "rim-map-3", "rear-shared"}
    count = 0
    for offset in range(0, len(ref), 4):
        a, b = ref[offset:offset + 4], got[offset:offset + 4]
        if a == b:
            continue
        count += 1
        valid = count <= limit and a[3] == b[3] == 255
        if gray:
            valid &= a[0] == a[1] == a[2] and b[0] == b[1] == b[2]
        for x, y in zip(a[:3], b[:3]):
            if x == y:
                continue
            pair = min(x, y), max(x, y)
            if budget.get(pair, 0):
                budget[pair] -= 1
            elif abs(x - y) != 1 or 0 in pair or 255 in pair:
                valid = False
        if not valid:
            y, x = divmod(offset // 4, 48)
            raise AssertionError(f"diffuse-{label} ({x},{y}) Godot={tuple(a)} Honk={tuple(b)}, pixel {count}/{limit}")
    return count
