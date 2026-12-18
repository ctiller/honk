"""Material detail, including color alpha, a UV1 mask and tangent-space normal blending."""
if __package__:
    from .primitive_cases import packed
else:
    from primitive_cases import packed


def plans():
    enable = "detail_enabled = true"
    tint = "albedo_color = Color(0.5,0.75,0.25,1)"
    gray = "albedo_color = Color(0.5,0.5,0.5,1)"
    white = "albedo_color = Color(1,1,1,1)"
    tile = 'detail_albedo = ExtResource("grid")'
    tones = 'detail_albedo = ExtResource("tones")'
    colors = 'detail_albedo = ExtResource("c")'
    mask = 'detail_mask = ExtResource("c")'
    normal = 'detail_normal = ExtResource("n")'
    base = 'normal_enabled = true\nnormal_texture = ExtResource("n")'
    glow = 'emission_enabled = true\nemission_texture = ExtResource("grid")\nemission_energy_multiplier = 0.25'
    maps = 'ao_enabled = true\nao_light_affect = 1\norm_texture = ExtResource("c")'
    uv2 = "detail_uv_layer = 1"
    shift = "uv1_scale = Vector3(-2,1.5,1)\nuv1_offset = Vector3(1.25,-0.25,0)"
    secondary = "uv2_scale = Vector3(1.5,-1.75,1)\nuv2_offset = Vector3(0.25,0.125,0)"

    def scene(*fields, lit=False, spec=2, filt=0, packed=False, unwrap=False, lamp=True):
        kind = "ORMMaterial3D" if packed else "StandardMaterial3D"
        properties = "\n".join(fields)
        extra = "add_uv2 = true\nuv2_padding = 8" if unwrap else ""
        sun = """
[node name="Sun" type="DirectionalLight3D" parent="."]
rotation_degrees = Vector3(0,45,0)
light_energy = 0.5
""" if lamp else ""
        return f"""[gd_scene format=3]
[ext_resource type="Texture2D" path="res://channels.png" id="c"]
[ext_resource type="Texture2D" path="res://grid.png" id="grid"]
[ext_resource type="Texture2D" path="res://tones.png" id="tones"]
[ext_resource type="Texture2D" path="res://slopes.png" id="n"]
[ext_resource type="Texture2D" path="res://other.png" id="other"]
[sub_resource type="{kind}" id="mat"]
shading_mode = {int(lit)}
diffuse_mode = 1
specular_mode = {spec}
texture_filter = {filt}
{properties}

[sub_resource type="QuadMesh" id="mesh"]
material = SubResource("mat")
size = Vector2(3,2)
{extra}
[node name="Root" type="Node3D"]
[node name="Model" type="MeshInstance3D" parent="."]
mesh = SubResource("mesh")
[node name="View" type="Camera3D" parent="."]
position = Vector3(0,0,3)
projection = 1
size = 2
{sun}"""

    yield "plain", scene(tint)
    yield "disabled", scene(tint, tile, mask, normal)
    yield "default", scene(tint, enable)
    yield "reset", scene(tint, enable, tile, mask, "detail_albedo = null\ndetail_mask = null")
    yield "off", scene(tint, enable, tile, "detail_enabled = false")
    yield "white", scene(white)
    yield "source", scene('albedo_texture = ExtResource("tones")')
    yield "replace", scene(enable, tones)
    for mode in range(4):
        blend = f"detail_blend_mode = {mode}"
        for tag, art in (("tile", tile), ("tones", tones), ("colors", colors)):
            yield f"{tag}-{mode}", scene(tint, enable, art, blend)
            yield f"{tag}-mask-{mode}", scene(tint, enable, art, blend, mask)
        yield f"light-{mode}", scene(gray, enable, colors, blend, lit=True)
        yield f"bright-{mode}", scene(gray, enable, colors, blend, glow, lit=True)
    for filt in range(4):
        for name, fields in [("repeat", shift), ("clamp", shift + "\ntexture_repeat = false"), ("standard", "")]:
            yield f"{name}-{filt}", scene(tint, enable, colors, fields, filt=filt)
    yield "second", scene(tint, enable, colors, uv2, unwrap=True)
    yield "second-shift", scene(tint, enable, colors, uv2, shift, unwrap=True)
    yield "second-scale", scene(tint, enable, colors, uv2, secondary, unwrap=True)
    yield "second-absent", scene(tint, enable, colors, uv2)
    yield "mask-second", scene(tint, enable, colors, uv2, mask, unwrap=True)
    yield "mask-shift", scene(tint, enable, colors, uv2, mask, shift, unwrap=True)
    yield "base", scene(base, lit=True)
    yield "flat", scene(lit=True)
    yield "flat-detail", scene(enable, lit=True)
    yield "normal", scene(enable, normal, lit=True)
    yield "ignore-ba", scene(enable, 'detail_normal = ExtResource("other")', lit=True)
    yield "normal-unshaded", scene(enable, normal)
    yield "normal-mask", scene(enable, normal, mask, lit=True)
    yield "normal-depth", scene(enable, normal, "normal_enabled = true\nnormal_scale = 0.5", lit=True)
    yield "normal-alone", scene(enable, normal, "normal_scale = 0", lit=True)
    yield "normal-reset", scene(enable, normal, "detail_normal = null", lit=True)
    yield "normal-alpha", scene(enable, normal, tile, lit=True)
    yield "normal-second", scene(enable, normal, uv2, secondary, mask, unwrap=True, lit=True)
    yield "both", scene(enable, 'detail_normal = ExtResource("c")', base, mask, lit=True)
    yield "combined", scene(enable, normal, tile, mask, glow, lit=True)
    yield "packed", scene(enable, normal, tile, mask, maps, lit=True, packed=True)
    yield "packed-glow", scene(enable, normal, tile, mask, maps, glow, lit=True, packed=True)
    yield "packed-dark", scene(enable, normal, tile, mask, maps, lit=True, packed=True, lamp=False)
    metal = "detail_blend_mode = 2\nmetallic = 1\nemission_enabled = true\nemission = Color(0.5,0.5,0.5,1)"
    yield "subtract-metal", scene(gray, enable, tile, metal, lit=True, spec=0)
    yield "subtract-dull", scene(gray, enable, tile, metal, lit=True)
    # Four bright lights overflow the signed diffuse accumulator.
    # Subtracting white gives negative or zero albedo per channel.
    for count in (3, 4):
        for negative in (False, True):
            lights = "".join(f"""
[node name="Sun{i}" type="DirectionalLight3D" parent="."]
light_energy = 20000
light_negative = {str(negative).lower()}
""" for i in range(count))
            for label, color in (("black", "0,0,0"), ("cyan", "0,1,1"), ("white", "1,1,1")):
                fields = [enable, "detail_blend_mode = 2", f"albedo_color = Color({color},1)"]
                yield f"over-{count}-{int(negative)}-{label}", scene(*fields, lit=True, lamp=False) + lights
                yield f"over-{count}-{int(negative)}-{label}-ao", scene(*fields, maps, lit=True, packed=True, lamp=False) + lights
    yield "filtered", scene(enable, normal, filt=1, lit=True)
    yield "gloss", scene(enable, normal, "roughness = 0.25", lit=True, spec=0)
    yield "seam", scene(enable, normal, "roughness = 0.25", "uv1_offset = Vector3(0.0625,0,0)", lit=True, spec=0)
    yield "seam-second", scene(enable, normal, "roughness = 0.25", uv2, secondary, unwrap=True, lit=True, spec=0)


def add_detail(work, corpus):
    for label, source in plans():
        name = "detail-" + label
        (work / "primitive" / f"{name}.tscn").write_text(source)
        corpus[name] = packed(name + ".tscn")


def validate_detail(frames):
    def frame(label):
        return frames["detail-" + label]

    def same(*labels):
        if len({frame(k) for k in labels}) != 1:
            raise AssertionError(f"unexpected detail difference in {labels}")

    def distinct(*labels):
        if len({frame(k) for k in labels}) != len(labels):
            raise AssertionError(f"missing detail variation in {labels}")

    same("plain", "disabled", "off")
    same("default", "reset", "white", "normal-unshaded")
    same("source", "replace", "tones-0")
    same("base", "normal", "ignore-ba", "normal-alone")
    same("flat", "flat-detail", "normal-reset")
    same("second", "second-shift")
    same("colors-0", "standard-0")
    for tag in ("tile", "tones", "colors"):
        distinct("plain", *(f"{tag}{mask}-{mode}" for mode in range(4) for mask in ("", "-mask")))
    for tag in ("standard", "repeat", "clamp"):
        for mode in (0, 1):
            same(f"{tag}-{mode}", f"{tag}-{mode + 2}")
    distinct(*(f"{tag}-{mode}" for tag in ("standard", "repeat", "clamp") for mode in (0, 1)))
    distinct("colors-0", "second", "second-scale", "second-absent", "mask-second", "mask-shift")
    distinct("flat", "normal", "normal-mask", "normal-second", "normal-depth", "normal-alpha", "both", "filtered")
    distinct("combined", "packed", "packed-glow", "packed-dark")
    distinct("gloss", "seam", "seam-second")
    distinct("subtract-metal", "subtract-dull")
    for tail in ("", "-ao"):
        for count in (3, 4):
            same("packed-dark", f"over-{count}-1-white{tail}",
                 *(f"over-{count}-0-{color}{tail}" for color in ("black", "cyan", "white")))
        distinct("packed-dark", "over-3-1-black" + tail, "over-3-1-cyan" + tail)
        for color in ("black", "cyan"):
            if frame(f"over-4-1-{color}{tail}") not in (frame("packed-dark"), frame(f"over-3-1-{color}{tail}")):
                raise AssertionError(f"unexpected negative light overflow for {color}{tail}")
    if frame("packed-dark") != bytes((0, 0, 0, 255)) * (48 * 32):
        raise AssertionError("detail contributed light without a source")
    if max(frame("seam")[::4]) <= max(frame("gloss")[::4]):
        raise AssertionError("missing roughness response at a detail seam")
    # The mask's leftmost column is black. The red channel alone
    # suppresses all four blends even when the other channels are bright.
    for mode in range(4):
        if frame(f"colors-mask-{mode}")[:48] != frame("plain")[:48]:
            raise AssertionError(f"detail mask leaked in blend mode {mode}")
    for name, data in frames.items():
        if name.startswith("detail-") and data[3::4] != b"\xff" * (48 * 32):
            raise AssertionError(f"detail changed coverage in {name}")


def compare_detail(label, ref, got, iris):
    limits = {"subtract-metal": 60 if iris else 88}
    if iris:
        limits.update({"bright-3": 128, "filtered": 28, "seam": 6, "seam-second": 30})
    else:
        limits["bright-0"] = 128
    limit = limits.get(label, 0)
    count = 0
    for offset in range(0, len(ref), 4):
        a, b = ref[offset:offset + 4], got[offset:offset + 4]
        if a == b:
            continue
        count += 1
        valid = a[3] == b[3] == 255 and max(abs(x - y) for x, y in zip(a, b)) == 1
        if label.startswith("bright-"):
            valid &= a[0] == b[0] and a[2] == b[2] and 70 < min(a[1], b[1]) and max(a[1], b[1]) < 255
        elif label == "subtract-metal":
            valid &= 70 < min(a[:3] + b[:3]) and max(a[:3] + b[:3]) < 255
        else:
            valid &= (a[0] == a[1] == a[2] and b[0] == b[1] == b[2]
                      and 70 < min(a[0], b[0]) and max(a[0], b[0]) < 255)
        if count > limit or not valid:
            y, x = divmod(offset // 4, 48)
            raise AssertionError(f"detail-{label} ({x},{y}) Godot={tuple(a)} Honk={tuple(b)}, pixel {count}/{limit}")
    return count
