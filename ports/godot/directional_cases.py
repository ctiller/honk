"""Packed DirectionalLight3D scenes for the mobile Lambert path."""
import struct

if __package__:
    from .primitive_cases import packed
else:
    from primitive_cases import packed


def add_directional(work, corpus):
    def add(label, fields="", light="", kind="QuadMesh", pose="", lens="", extra="", rig="", image="grid"):
        name = "lambert-" + label
        size = "size = Vector2(3, 2)" if kind == "QuadMesh" else ""
        sun = "" if light is None else '[node name="Sun" type="DirectionalLight3D" parent="."]\n' + light
        parent = "Rig" if rig else "."
        scene = f"""[gd_scene format=3]
[ext_resource type="Texture2D" path="res://{image}.png" id="art"]

[sub_resource type="StandardMaterial3D" id="mat"]
diffuse_mode = 1
specular_mode = 2
{fields}

[sub_resource type="{kind}" id="shape"]
material = SubResource("mat")
{size}

[node name="Root" type="Node3D"]
{rig}
[node name="Model" type="MeshInstance3D" parent="{parent}"]
mesh = SubResource("shape")
{pose}
[node name="View" type="Camera3D" parent="."]
position = Vector3(0, 0, 3)
projection = 1
size = 2
{lens}
{sun}
{extra}
"""
        (work / "primitive" / f"{name}.tscn").write_text(scene)
        corpus[name] = packed(name + ".tscn")

    add("off", light=None)
    add("default")
    add("energy", light="light_energy = 0.5")
    for degree in (5, 9.5, 18, 21, 24.5, 39.5, 40, 44, 47.5, 49, 50, 54, 57.5, 68, 71):
        add(f"angle-{degree}", light=f"rotation_degrees = Vector3({degree}, 0, 0)")
    for step in (47, 53, 72, 135, 173):
        add(f"energy-{step}", light=f"light_energy = {step / 180}")
    add("tilt", light="rotation_degrees = Vector3(60, 0, 0)")
    add("tint", fields="albedo_color = Color(1, 0.5, 0, 1)", light="light_color = Color(0.5, 1, 0.25, 1)")
    add("back", light="rotation_degrees = Vector3(180, 0, 0)")
    add("negative", light="light_negative = true")
    add("emission", fields="emission_enabled = true\nemission = Color(0.5, 0.25, 0, 1)", light=None)
    add("gray", fields="albedo_color = Color(0.5, 0.25, 0.75, 1)")
    second = '[node name="B" type="DirectionalLight3D" parent="."]\n'
    add("two", light="light_color = Color(1, 0, 0, 1)",
        extra=second + "light_color = Color(0, 0, 1, 1)\nlight_energy = 0.25")
    add("subtract", extra=second + "light_color = Color(1, 0, 1, 1)\nlight_negative = true\nlight_energy = 0.5")
    add("saturate", light="light_energy = 2")
    add("eight", light="light_energy = 0.1", extra="".join(
        f'[node name="B{i}" type="DirectionalLight3D" parent="."]\nlight_energy = 0.1\n' for i in range(7)))

    def three_lights(energy):
        return "".join(f'[node name="B{i}" type="DirectionalLight3D" parent="."]\nlight_energy = {energy}\n'
                       for i in range(3))

    for energy in (16394, 16395, 16500):
        add(f"four-{energy}", light=f"light_energy = {energy}", extra=three_lights(energy))
    add("overflow-subtract", light="light_energy = 16500", extra=three_lights(16500) + second +
        "light_energy = 15000\nlight_negative = true")
    for index, blue in enumerate(("0.000000001", "0.00000038", "0.00000039")):
        add(f"overflow-tint-{index}", light="light_energy = 17000", extra=three_lights(17000),
            fields=f"albedo_color = Color(1, 0, {blue}, 1)\nemission_enabled = true\nemission = Color(0, 1, 1, 1)")
    for index, tint in enumerate(("0.00000748", "0.00000751", "0.00000752")):
        add(f"overflow-texel-{index}", light="light_energy = 17000", extra=three_lights(17000), image="tones",
            fields=f'albedo_color = Color({tint}, {tint}, {tint}, 1)\nalbedo_texture = ExtResource("art")\n'
                   'texture_filter = 0\nuv1_scale = Vector3(0, 0, 1)\nuv1_offset = Vector3(0.38, 0.25, 0)')
    for index, tint in enumerate(("0.000127", "0.000129")):
        add(f"overflow-knee-{index}", light="light_energy = 17000", extra=three_lights(17000), image="knee",
            fields=f'albedo_color = Color({tint}, {tint}, {tint}, 1)\nalbedo_texture = ExtResource("art")\ntexture_filter = 0')
    for energy, multiplier in ((16, 65504), (17, 65504), (20000, 46000)):
        add(f"bright-{energy}", light=f"light_energy = {energy}", fields="emission_enabled = true\n"
            f"emission = Color(1, 0, 0, 1)\nemission_energy_multiplier = {multiplier}")
    for energy in (5, 100, 1000):
        add(f"cancel-{energy}", light=f"light_negative = true\nlight_energy = {energy}",
            extra=second + f"light_energy = {energy}")
    add("grid", fields='albedo_texture = ExtResource("art")\ntexture_filter = 0', light="light_energy = 0.5")
    add("emissive", fields="albedo_color = Color(1, 0, 0, 1)\nemission_enabled = true\n"
        "emission = Color(0, 0, 1, 1)\nemission_energy_multiplier = 0.5")
    add("hidden", light="visible = false")
    add("unshaded", fields="shading_mode = 0\nemission_enabled = true\nemission = Color(0, 1, 0, 1)\n"
        "albedo_color = Color(1, 0, 0, 1)", light="light_negative = true")

    reverse = "rotation_degrees = Vector3(0, 180, 0)"
    add("double", fields="cull_mode = 2", pose=reverse)
    add("front", fields="cull_mode = 1", pose=reverse)
    add("reflected", fields="cull_mode = 2", pose=reverse + "\nscale = Vector3(-1, 1, 1)")
    add("reflected-front", fields="cull_mode = 1", pose=reverse + "\nscale = Vector3(-1, 1, 1)")
    add("reflected-back", pose="scale = Vector3(-1, 1, 1)")
    add("reflected-view", fields="cull_mode = 2", lens="scale = Vector3(-1, 1, 1)")
    add("pair", fields="cull_mode = 2", lens="scale = Vector3(-1, 1, 1)", pose="scale = Vector3(-1, 1, 1)")
    parent = '[node name="Rig" type="Node3D" parent="."]\nrotation_degrees = Vector3(60, 0, 0)\n'
    child = '[node name="Key" type="DirectionalLight3D" parent="Rig"]\n'
    add("inherited", light=None, extra=parent + child)
    add("invisible", light=None, extra=parent + "visible = false\n" + child)
    add("independent", light=None, extra=parent + child + "top_level = true")
    add("camera", lens="rotation_degrees = Vector3(0, 0, 180)", light="light_energy = 0.5")
    for z in (0.79, 0.799, 0.8, 0.801, 0.81):
        add(f"shear-{z}", pose=f"transform = Transform3D(1, 0, 0.6, 0, 1, 0, 0, 0, {z}, 0, 0, 0)")
    for y in (1, 1.01):
        rig = f'[node name="Rig" type="Node3D" parent="."]\nscale = Vector3(1.4, {y}, 0.2)'
        for angle in (0, -20):
            add(f"parent-{y}-{angle}", rig=rig, pose="rotation_degrees = Vector3(0, 45, 0)",
                light=f"rotation_degrees = Vector3(0, {angle}, 0)")

    turn = "rotation_degrees = Vector3(35, 23, -7)"
    add("scaled", kind="BoxMesh", pose=turn + "\nscale = Vector3(1.25, 0.5, 1.5)", light=turn)
    add("box", kind="BoxMesh", pose="rotation_degrees = Vector3(29, 13, -7)")
    add("sphere", kind="SphereMesh")
    add("perspective", kind="SphereMesh", lens="projection = 0\nfov = 42", light="rotation_degrees = Vector3(25, -30, 0)")
    add("capsule", kind="CapsuleMesh", light="rotation_degrees = Vector3(0, 30, 0)")
    add("cylinder", kind="CylinderMesh", pose="rotation_degrees = Vector3(31, 7, 0)")


def validate_directional(frames):
    def frame(label):
        return frames["lambert-" + label]

    for rgb, labels in (
        ((0, 0, 0), ["off", "hidden", "invisible", "back", "negative"]),
        ((0, 0, 0), ["reflected", "reflected-front", "reflected-view"]),
        ((255, 255, 255), ["default", "independent", "saturate", "double", "front", "reflected-back", "pair",
                           "four-16394", "bright-16", "shear-0.79", "shear-0.81"]),
        ((188, 188, 188), ["energy", "tilt", "inherited", "camera"]),
        ((127, 127, 0), ["tint"]),
        ((127, 64, 0), ["emission"]),
        ((255, 0, 188), ["emissive"]),
        ((255, 0, 137), ["two"]),
        ((188, 255, 188), ["subtract"]),
        ((255, 0, 0), ["unshaded"]),
        ((231, 231, 231), ["eight", "shear-0.799", "shear-0.8", "shear-0.801"]),
        ((0, 0, 0), ["parent-1--20"]),
    ):
        for label in labels:
            if frame(label) != bytes((*rgb, 255)) * (48 * 32):
                raise AssertionError(f"incorrect directional response in {label}")
    grid = frames["albedo-grid"]
    overflow = frame("four-16500")
    if overflow not in (frame("off"), frame("default")) or frame("overflow-subtract") != overflow or frame("four-16395") != overflow:
        raise AssertionError("unexpected directional overflow")
    mixed = bytes((overflow[0], 255, 255, 255)) * (48 * 32)
    if frame("bright-17") != mixed or frame("bright-20000") != mixed:
        raise AssertionError("unexpected emission overflow")
    for i, blue in enumerate((0, 0, overflow[0])):
        if frame(f"overflow-tint-{i}") != bytes((overflow[0], 0, blue, 255)) * (48 * 32):
            raise AssertionError("unexpected half-precision zero times overflow")
    if frame("overflow-texel-0") != bytes((0, 0, overflow[0], 255)) * (48 * 32) or any(
            frame(f"overflow-texel-{i}") != overflow for i in (1, 2)):
        raise AssertionError("unexpected sampled albedo near half-precision zero")
    for i, green in enumerate((0, overflow[0])):
        if frame(f"overflow-knee-{i}") != bytes((0, green, overflow[0], 255)) * (48 * 32):
            raise AssertionError("unexpected sampled albedo at the sRGB breakpoint")
    if frame("grid") != bytes(v if i % 4 == 3 or v == 0 else 188 for i, v in enumerate(grid)):
        raise AssertionError("lighting did not modulate albedo texels")
    for label in ("sphere", "perspective", "cylinder", "capsule"):
        if len(set(struct.iter_unpack("4B", frame(label)))) < 16:
            raise AssertionError(f"missing normal variation in {label}")
