"""Packed mobile Lambert scenes with positional lights."""
if __package__:
    from .primitive_cases import packed
else:
    from primitive_cases import packed


def add_local_lights(work, corpus):
    def add(label, light="", spot=False, position="0, 0, 1", extra="", rig="", fields="", kind="QuadMesh",
            pose="", perspective=False):
        name = "local-" + label
        size = "size = Vector2(3, 2)" if kind == "QuadMesh" else ""
        parent = "Rig" if rig else "."
        lamp = "SpotLight3D" if spot else "OmniLight3D"
        scene = f"""[gd_scene format=3]
[ext_resource type="Texture2D" path="res://grid.png" id="art"]

[sub_resource type="StandardMaterial3D" id="mat"]
diffuse_mode = 1
specular_mode = 2
{fields}

[sub_resource type="{kind}" id="shape"]
material = SubResource("mat")
{size}

[node name="Root" type="Node3D"]
[node name="Model" type="MeshInstance3D" parent="."]
mesh = SubResource("shape")
{pose}
[node name="View" type="Camera3D" parent="."]
position = Vector3(0, 0, 3)
projection = {0 if perspective else 1}
size = 2
{rig}
[node name="Lamp" type="{lamp}" parent="{parent}"]
position = Vector3({position})
{light}
{extra}
"""
        (work / "primitive" / f"{name}.tscn").write_text(scene)
        corpus[name] = packed(name + ".tscn")

    add("omni")
    add("spot", spot=True)
    add("zero", "omni_range = 0")
    add("outside", "omni_range = 0.99")
    add("behind", position="0, 0, -1")
    add("hidden", rig='[node name="Rig" type="Node3D" parent="."]\nvisible = false', spot=True)
    add("negative", "light_negative = true")
    add("range", "omni_range = 1.4")
    add("offset", position="-0.5, 0.25, 0.35")
    add("tint", "light_color = Color(0.25, 1, 0.75, 1)\nlight_energy = 0.5")
    for decay in (-1, 0, 0.5, 1.5, 2, 4):
        add(f"decay-{decay}", f"omni_attenuation = {decay}", position="0, 0, 1.2")
    for angle in (15, 30, 60, 90):
        add(f"cone-{angle}", f"spot_angle = {angle}", spot=True)
    for softness in (0.25, 0.5, 2, 4):
        add(f"rim-{softness}", f"spot_angle_attenuation = {softness}", spot=True)
    add("turned", "rotation_degrees = Vector3(0, 180, 0)", spot=True)
    add("tilt", "rotation_degrees = Vector3(15, 30, 0)", spot=True)
    add("parent", "spot_range = 2\nspot_attenuation = 2", spot=True,
        rig='[node name="Rig" type="Node3D" parent="."]\nscale = Vector3(2, 1, 1)\nposition = Vector3(0.5, 0, 0)')
    add("sphere", kind="SphereMesh", position="0.5, 0, 1")
    add("perspective", pose="rotation_degrees = Vector3(25, 10, 0)", perspective=True, spot=True)
    add("texture", fields='albedo_texture = ExtResource("art")\ntexture_filter = 0')
    sun = '[node name="Sun" type="DirectionalLight3D" parent="."]\nlight_energy = 0.125'
    blue = ('[node name="Blue" type="OmniLight3D" parent="."]\nposition = Vector3(0.5, 0, 1)\n'
            'light_color = Color(0, 0, 1, 1)')
    add("mixed", "light_color = Color(1, 0, 0, 1)", spot=True, position="-0.5, 0, 1", extra=blue + "\n" + sun)
    add("subtract", "light_negative = true", spot=True, extra=sun)
    add("energy", "light_energy = 0.245")
    add("subnormal", "omni_attenuation = 15\nlight_energy = 12000", position="0, 0, 2")
    add("near", "omni_attenuation = 4", position="0, 0, 0.04")
    add("over", "omni_attenuation = 6\nlight_energy = 0.5", position="0, 0, 0.05")
    add("over-tint", "omni_attenuation = 6\nlight_color = Color(0.01, 0, 0.5, 1)", position="0, 0, 0.05",
        fields="emission_enabled = true\nemission = Color(0.25, 0.25, 0.25, 1)")
    add("over-cone", "spot_attenuation = 6", position="0, 0, 0.05", spot=True, extra=sun)
    add("zero-ray", "omni_attenuation = 2", position="0.03125, 0.03125, 0", extra=sun)
    add("rig-view", "spot_angle_attenuation = 2\nspot_angle = 55", spot=True,
        rig='[node name="Rig" type="Node3D" parent="."]\nrotation_degrees = Vector3(0, 25, 0)')
    add("away", "spot_angle = 120\nrotation_degrees = Vector3(0, 100, 0)", spot=True)
    add("side", "spot_angle = 100\nrotation_degrees = Vector3(0, 90, 0)", spot=True)
    add("eight", "light_energy = 0.1", extra="".join(
        f'[node name="B{i}" type="OmniLight3D" parent="."]\nposition = Vector3(0, 0, 1)\nlight_energy = 0.1\n'
        for i in range(7)))
    for angle in (0.01, 0.0139, 0.014):
        add(f"small-{angle}", f"spot_angle = {angle}", spot=True)
    add("small-back", "spot_angle = 0.01\nrotation_degrees = Vector3(0, 180, 0)", spot=True)
    add("small-away", "spot_angle = 0.01", spot=True, position="2, 0, 1")
    add("tiny-range", "omni_range = 0.0001\nomni_attenuation = 0", position="0.03125, 0.03125, 0.0002")
    add("tiny-cone", "spot_range = 0.0001\nspot_attenuation = 0", spot=True, position="0.03125, 0.03125, 0.0002")
    add("skip-first", "omni_range = 0.1", extra='[node name="S" type="SpotLight3D" parent="."]\nposition = Vector3(0, 0, 1)')


def validate_local_lights(frames):
    def pixel(label, x=24, y=16):
        start = 4 * (48 * y + x)
        return frames["local-" + label][start:start + 4]

    black = bytes((0, 0, 0, 255)) * (48 * 32)
    controls = {"zero", "outside", "behind", "hidden", "negative", "turned", "subnormal",
                "small-0.014", "small-back", "small-away", "tiny-range", "tiny-cone"}
    if {k[6:] for k, f in frames.items() if k.startswith("local-") and f == black} != controls:
        raise AssertionError("unexpected dark surface under positional lights")
    if not (pixel("omni")[0] > 250 and pixel("omni")[0] > pixel("omni", 36)[0] > pixel("omni", 0, 0)[0] > 0):
        raise AssertionError("missing radial attenuation")
    if not (pixel("range")[0] > 0 and pixel("range", 0, 0)[0] == 0 and pixel("spot")[0] > 250):
        raise AssertionError("missing range cutoff or center of cone")
    if frames["local-skip-first"] != frames["local-spot"]:
        raise AssertionError("out-of-range light changed the spot")
    if any(frames["local-small-" + a] != frames["local-omni"] for a in ("0.01", "0.0139")):
        raise AssertionError("unexpected spot attenuation when the cone cosine rounds to one")
    for group in (("decay--1", "decay-0", "decay-0.5", "decay-1.5", "decay-2", "decay-4"),
                  ("rim-0.25", "rim-0.5", "spot", "rim-2", "rim-4")):
        levels = [pixel(label, 36)[0] for label in group]
        if levels != sorted(set(levels), reverse=True):
            raise AssertionError(f"unexpected attenuation {levels}")
    counts = [sum(c > 0 for c in frames["local-" + label][0::4])
              for label in ("cone-15", "cone-30", "spot", "cone-60", "cone-90")]
    if counts != sorted(set(counts)) or not counts[0]:
        raise AssertionError(f"cone widths {counts}")
    r, g, b, a = pixel("mixed")
    if not (0 < g < r < b and a == 255 and pixel("subtract")[0] == 0 < pixel("subtract", 0, 0)[0]):
        raise AssertionError("missing colored or negative light")
