"""Normal maps in tangent space, including frames saved by ResourceSaver."""
if __package__:
    from .primitive_cases import packed
else:
    from primitive_cases import packed


def plans():
    on = "normal_enabled = true"
    image = 'normal_texture = ExtResource("n")'
    mapped = on + "\n" + image
    shift = "uv1_scale = Vector3(-2,1.5,1)\nuv1_offset = Vector3(1.25,-0.25,0)"
    glow = 'emission_enabled = true\nemission_texture = ExtResource("grid")\nemission_energy_multiplier = 0.25'
    ao = 'ao_enabled = true\nao_light_affect = 1'
    orm = 'orm_texture = ExtResource("c")'
    standard = """ao_texture = ExtResource("c")
roughness_texture = ExtResource("c")
roughness_texture_channel = 1
metallic = 1
metallic_texture = ExtResource("c")
metallic_texture_channel = 2"""

    def scene(*fields, texture="slopes", filt=0, angle=(0, 45), pose="", shape="QuadMesh",
              lens="projection = 1\nsize = 2", spec=2, packed=False, lights=1):
        kind = "ORMMaterial3D" if packed else "StandardMaterial3D"
        size = "size = Vector2(3,2)" if shape == "QuadMesh" else ""
        geometry = f'[sub_resource type="{shape}" id="mesh"]\n{size}'
        mesh = 'SubResource("mesh")'
        if shape.startswith("frame-"):
            geometry = ""
            mesh = 'ExtResource("mesh")'
        external = f'[ext_resource type="ArrayMesh" path="res://primitive/{shape}.tres" id="mesh"]' if not geometry else ""
        lamps = "".join(f"""
[node name="Sun{i}" type="DirectionalLight3D" parent="."]
rotation_degrees = Vector3({angle[0]},{angle[1]},0)
light_energy = {0.5 / lights}
""" for i in range(lights))
        properties = "\n".join(fields)
        return f"""[gd_scene format=3]
[ext_resource type="Texture2D" path="res://{texture}.png" id="n"]
[ext_resource type="Texture2D" path="res://channels.png" id="c"]
[ext_resource type="Texture2D" path="res://grid.png" id="grid"]
{external}
[sub_resource type="{kind}" id="mat"]
diffuse_mode = 1
specular_mode = {spec}
texture_filter = {filt}
{properties}
{geometry}
[node name="Root" type="Node3D"]
[node name="Model" type="MeshInstance3D" parent="."]
mesh = {mesh}
material_override = SubResource("mat")
{pose}
[node name="View" type="Camera3D" parent="."]
position = Vector3(0,0,3)
{lens}
{lamps}"""

    yield "plain", scene()
    yield "disabled", scene(image)
    yield "missing", scene(on)
    yield "reset", scene(mapped, "normal_texture = null")
    yield "unshaded", scene(mapped, "shading_mode = 0")
    yield "dark", scene(mapped, lights=0)
    yield "ignore-ba", scene(mapped, texture="other")
    yield "eight", scene(mapped, lights=8)
    for scale in [-16, -1, 0, 0.5, 1, 2, 16]:
        yield f"depth-{scale}", scene(mapped, f"normal_scale = {scale}")
    for x, y in [(0, 0), (0, -45), (-45, 0), (45, 0), (30, 45)]:
        yield f"light-{x}-{y}", scene(mapped, angle=(x, y))
    for mode in range(4):
        yield f"base-{mode}", scene(mapped, filt=mode)
        yield f"repeat-{mode}", scene(mapped, shift, filt=mode)
        yield f"clamp-{mode}", scene(mapped, shift, "texture_repeat = false", filt=mode)
    yield "emit", scene(mapped, glow)
    yield "packed", scene(mapped, orm, ao, packed=True)
    yield "standard", scene(mapped, standard, ao)
    yield "all", scene(mapped, standard, ao, glow, 'albedo_texture = ExtResource("grid")')
    for mode in [0, 1]:
        yield f"gloss-{mode}", scene(mapped, "roughness = 0.25", filt=mode, spec=0)
        yield f"edge-{mode}", scene(mapped, "roughness = 0.25", "uv1_offset = Vector3(0.0625,0,0)", filt=mode, spec=0)
    for compressed in [0, 1]:
        for sign in [-1, 1]:
            label = f"frame-{compressed}-{sign}"
            yield label, scene(mapped, shape=label)
    for cull in (1, 2):
        yield f"back-{cull}", scene(mapped, f"cull_mode = {cull}", pose="rotation_degrees = Vector3(0,180,0)")
    yield "mirror", scene(mapped, pose="scale = Vector3(-1,1,1)")
    yield "turned", scene(mapped, pose="rotation_degrees = Vector3(0,0,90)\nscale = Vector3(0.8,1.5,1)")
    yield "billboard", scene(mapped, "billboard_mode = 1", pose="rotation_degrees = Vector3(0,60,0)")
    yield "grown", scene(mapped, "grow = true\ngrow_amount = 0.2")
    yield "box", scene(mapped, shape="BoxMesh", pose="rotation_degrees = Vector3(29,13,-7)")
    yield "sphere", scene(mapped, shape="SphereMesh", lens="fov = 55")
    yield "perspective", scene(mapped, "roughness = 0.4", spec=0, lens="fov = 55",
                               pose="rotation_degrees = Vector3(20,12,0)")
    yield "no-map-scale", scene(on, "normal_scale = 16")
    for light in ("OmniLight3D", "SpotLight3D"):
        yield light, scene(mapped, lights=0) + f"""
[node name="Lamp" type="{light}" parent="."]
position = Vector3(0,0,1)
light_energy = 0.5
"""
    # A nonuniform scale makes the transformed tangent and binormal
    # nonorthogonal. A cross product after scaling loses this effect.
    yield "oblique", scene(mapped, shape="frame-tilt", pose="scale = Vector3(2,1,1)")
    # A roughness map activates the limiter even when the material
    # multiplier stays at one. Exercise flat and curved geometry.
    rough = 'roughness_texture = ExtResource("c")'
    offset = "uv1_offset = Vector3(-0.0625,0.03125,0)"
    yield "rough-map", scene(mapped, rough, offset, spec=0)
    yield "rough-glow", scene(mapped, rough, offset, glow, spec=0)
    yield "rough-sphere", scene('roughness_texture = ExtResource("grid")', shape="SphereMesh", lens="fov = 55", spec=0)
    # Hold the tangent-space normal almost perpendicular to the light.
    # The view cosine crosses zero halfway down the quad.
    fixed = "uv1_scale = Vector3(0,0,1)\nuv1_offset = Vector3(0.625,0.25,0)"
    red = "emission_enabled = true\nemission = Color(1,0,0,1)"
    for tag, source in (("grid", glow), ("red", red)):
        yield f"grazing-{tag}-disabled", scene(mapped, source, fixed, "roughness = 0.01")
        for value in (0.0001, 0.0002, 0.001, 0.01, 0.0715, 0.0716, 0.1):
            yield f"grazing-{tag}-{value}", scene(mapped, source, fixed, f"roughness = {value}", spec=0)
    for value in (0.001, 0.01):
        yield f"grazing-shift-{value}", scene(mapped, red, offset, f"roughness = {value}", spec=0)

    # Separate disabling the material lobe from multiplying it by a
    # light strength that is zero or that rounds to zero in binary16.
    for tag, source in (("red", red), ("grid", glow)):
        for mode in ("disabled", "0.0002", "0.01", "0.0716"):
            spec = 2 if mode == "disabled" else 0
            value = "0.01" if mode == "disabled" else mode
            base = scene(mapped, source, fixed, "roughness = " + value, spec=spec)
            for strength in ("0", "0.00000001"):
                yield f"sun-{tag}-{mode}-{strength}", base + f"light_specular = {strength}\n"
    for light in ("Omni", "Spot"):
        for mode in ("disabled", "0.0002", "0.01"):
            spec = 2 if mode == "disabled" else 0
            value = "0.01" if mode == "disabled" else mode
            base = scene(mapped, red, fixed, "roughness = " + value, spec=spec, lights=0)
            for strength in (0, 1):
                yield f"{light}-{mode}-{strength}", base + f"""
[node name="Lamp" type="{light}Light3D" parent="."]
position = Vector3(0,1,16)
{light.lower()}_range = 32
light_energy = 0.5
light_specular = {strength}
"""


def add_normals(work, corpus):
    for label, source in plans():
        name = "normal-" + label
        (work / "primitive" / f"{name}.tscn").write_text(source)
        corpus[name] = packed(name + ".tscn")


def validate_normals(frames):
    def frame(label):
        return frames["normal-" + label]

    def same(*labels):
        if len({frame(k) for k in labels}) != 1:
            raise AssertionError(f"expected equivalent normals in {labels}")

    def distinct(*labels):
        if len({frame(k) for k in labels}) != len(labels):
            raise AssertionError(f"missing normal variation in {labels}")

    if frame("dark") != bytes((0, 0, 0, 255)) * (48 * 32) or frame("unshaded") != b"\xff" * (48 * 32 * 4):
        raise AssertionError("normal map produced light without shading or lights")
    same("plain", "disabled", "missing", "reset", "depth-0")
    distinct("plain", "no-map-scale", "depth-16")
    same("base-0", "ignore-ba", "depth-1", "billboard", "grown")
    same("back-1", "back-2", "mirror")
    same("standard", "packed")
    for sign in (-1, 1):
        same(f"frame-0-{sign}", f"frame-1-{sign}")
    distinct("frame-0--1", "frame-0-1", "oblique", "base-0", "turned", "back-1")
    distinct(*(f"depth-{scale}" for scale in [-16, -1, 0, 0.5, 1, 2, 16]))
    distinct("light-0-0", "light-0--45", "light--45-0", "light-45-0", "light-30-45", "base-0")
    distinct("base-0", "standard", "emit", "all", "dark", "OmniLight3D", "SpotLight3D")
    distinct("gloss-0", "gloss-1", "edge-0", "edge-1", "perspective")
    distinct("rough-map", "rough-glow", "edge-0")
    distinct("rough-sphere", "sphere", "dark")
    distinct("grazing-red-disabled", "grazing-grid-disabled", "grazing-shift-0.001", "dark")
    same("grazing-shift-0.001", "grazing-shift-0.01")
    for tag in ("grid", "red"):
        prefix = f"grazing-{tag}-"
        for mode in ("disabled", "0.0002", "0.01", "0.0716"):
            same(prefix + mode, f"sun-{tag}-{mode}-0", f"sun-{tag}-{mode}-0.00000001")
        same(*(prefix + tail for tail in ("disabled", "0.0001", "0.0716", "0.1")))
        same(*(prefix + tail for tail in ("0.0002", "0.001", "0.01", "0.0715")))
        control = frame(prefix + "disabled")
        smooth = frame(prefix + "0.01")
        middle = len(control) // 2
        if (control != control[:4] * (48 * 32) or smooth[middle:] != control[middle:]
                or smooth[:middle] not in (control[:middle], frame("dark")[:middle])):
            raise AssertionError(f"unexpected grazing response on {tag}")
    for light in ("Omni", "Spot"):
        for mode in ("disabled", "0.0002", "0.01"):
            same(f"{light}-{mode}-0", f"{light}-{mode}-1")
        control = frame(f"{light}-disabled-0")
        if 0 in control[::4] or len(set(control[1::4])) < 2:
            raise AssertionError(f"missing local diffuse light on {light}")
    # Shifting the texture three pixels puts a map discontinuity inside
    # a derivative quad. Check the broadened highlight, beyond a UV shift.
    if max(frame("edge-0")[::4]) <= max(frame("gloss-0")[::4]):
        raise AssertionError("missing roughness response at a normal map seam")
    for tag in ("base", "repeat", "clamp"):
        for mode in (0, 1):
            same(f"{tag}-{mode}", f"{tag}-{mode + 2}")
    distinct(*(f"{tag}-{mode}" for tag in ("base", "repeat", "clamp") for mode in (0, 1)))
    for tag in ("box", "sphere", "rough-sphere", "perspective"):
        data = frame(tag)
        if set(data[3::4]) != {0, 255} or len(set(data[::4])) < 3:
            raise AssertionError(f"missing geometry or lighting in {tag}")


def compare_normal(label, ref, got, iris):
    # Limit both the number of differing pixels in each scene and
    # their magnitude. Only the emissive grid can differ in red alone.
    limits = {"perspective": 22 if iris else 5,
              "gloss-1": 54 if iris else 4, "edge-1": 51 if iris else 8}
    if iris:
        limits.update({"base-1": 2, "base-3": 2, "repeat-1": 12, "repeat-3": 12, "clamp-1": 20, "clamp-3": 20,
                       "edge-0": 6, "sphere": 1, "rough-glow": 14})
    else:
        limits["OmniLight3D"] = 4
        limits["rough-sphere"] = 2
    limit = limits.get(label, 0)
    count = 0
    dark_steps = 0
    for offset in range(0, len(ref), 4):
        a, b = ref[offset:offset + 4], got[offset:offset + 4]
        if a == b:
            continue
        count += 1
        lo, hi = sorted((a[0], b[0]))
        step = 70 < lo and hi < 255 and hi - lo == 1
        if label == "OmniLight3D" and (lo, hi) == (38, 40):
            dark_steps += 1
            step = dark_steps == 1
        if label == "rough-glow":
            valid = a[1:] == b[1:] and a[3] == 255 and lo > a[1] == a[2] > 70
        else:
            valid = a == bytes((a[0],) * 3 + (255,)) and b == bytes((b[0],) * 3 + (255,))
        if count > limit or not step or not valid:
            y, x = divmod(offset // 4, 48)
            raise AssertionError(f"normal-{label} ({x},{y}) Godot={tuple(a)} Honk={tuple(b)}, pixel {count}/{limit}")
    return count
