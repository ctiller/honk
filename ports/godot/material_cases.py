"""StandardMaterial3D direct-light response in Godot mobile."""
if __package__:
    from .primitive_cases import packed
else:
    from primitive_cases import packed


def add_materials(work, corpus):
    def add(label, fields="", light="", angle=0, kind="QuadMesh", pose="", lamp="DirectionalLight3D",
            perspective=False, energy=0.5, extra="", view_size=2):
        name = "material-" + label
        material = binding = ""
        if fields is not None:
            material = '[sub_resource type="StandardMaterial3D" id="mat"]\n' + fields
            binding = 'material = SubResource("mat")'
        size = "size = Vector2(3, 2)" if kind == "QuadMesh" else ""
        scene = f"""[gd_scene format=3]
[ext_resource type="Texture2D" path="res://grid.png" id="art"]

{material}

[sub_resource type="{kind}" id="shape"]
{binding}
{size}

[node name="Root" type="Node3D"]
[node name="Model" type="MeshInstance3D" parent="."]
mesh = SubResource("shape")
{pose}
[node name="View" type="Camera3D" parent="."]
position = Vector3(0, 0, 3)
projection = {0 if perspective else 1}
size = {view_size}
[node name="Lamp" type="{lamp}" parent="."]
position = Vector3(0, 0, 1)
rotation_degrees = Vector3(0, {angle}, 0)
light_energy = {energy}
{light}
{extra}
"""
        (work / "primitive" / f"{name}.tscn").write_text(scene)
        corpus[name] = packed(name + ".tscn")

    add("implicit", None)
    add("implicit-angle", None, angle=75)
    add("implicit-sphere", None, kind="SphereMesh")
    add("implicit-side", None, kind="BoxMesh", pose="rotation_degrees = Vector3(5, 40, 50)")
    add("implicit-local", None, lamp="OmniLight3D")
    add("default")
    add("unlit", energy=0)
    add("explicit", "diffuse_mode = 0\nspecular_mode = 0\nroughness = 1\nmetallic = 0\nmetallic_specular = 0.5")
    black = "albedo_color = Color(0, 0, 0, 1)\n"
    add("mirror-off", black + "roughness = 0.0001", energy=0.001, view_size=0.006)
    add("mirror-peak", black + "roughness = 0.001", energy=0.001, view_size=0.006)
    add("mirror-rim", black + "roughness = 0.001", energy=0.001, view_size=0.03)
    add("mirror-wide", black + "roughness = 0.0002", energy=0.001, view_size=0.06)
    add("mirror-edge", black + "roughness = 0.05", energy=0.001, view_size=0.03)
    tint = "albedo_color = Color(0.75, 0.5, 0.25, 1)\n"
    diffuse = "specular_mode = 2\n"
    for angle in (0, 25, 45, 60, 75, 85, 105):
        add(f"burley-{angle}", diffuse, angle=angle)
        add(f"wrap-{angle}", diffuse + "diffuse_mode = 2\nroughness = 0.5", angle=angle)
        add(f"toon-{angle}", diffuse + "diffuse_mode = 3\nroughness = 0.5", angle=angle)
    for rough in (0, 0.125, 0.25, 0.5, 0.75, 1):
        add(f"gloss-{rough}", black + f"roughness = {rough}")
    for strength in (0, 0.25, 0.75, 1):
        add(f"specular-{strength}", black + f"roughness = 0.5\nmetallic_specular = {strength}")
    for metal in (0, 0.25, 0.5, 0.75, 1):
        add(f"metal-{metal}", tint + f"metallic = {metal}\nroughness = 0.75")
    add("metal-disabled", diffuse + "metallic = 1")
    add("lamp-off", black + "roughness = 0.5", "light_specular = 0")
    add("lamp-bright", black + "roughness = 0.5", "light_specular = 2")
    add("colored", black + "roughness = 0.5", "light_color = Color(1, 0.5, 0, 1)")
    add("negative", black + "roughness = 0.5", "light_negative = true")
    add("emission", black + "emission_enabled = true\nemission = Color(0.25, 0, 0, 1)")
    add("texture", 'albedo_texture = ExtResource("art")\ntexture_filter = 0\nmetallic = 0.5')
    add("lambert", tint + "diffuse_mode = 1")
    add("toon-highlight", tint + "specular_mode = 1\nroughness = 0.25", angle=45)
    add("toon-black", black + "specular_mode = 1\nroughness = 0.25")
    add("tilt", tint, pose="rotation_degrees = Vector3(22, 17, 0)", perspective=True)
    add("sphere", tint, kind="SphereMesh")
    add("sphere-metal", tint + "metallic = 1\nroughness = 0.75", kind="SphereMesh")
    add("sphere-perspective", tint + "metallic = 0.7\nroughness = 0.5", kind="SphereMesh", perspective=True)
    add("sphere-toon", tint + "diffuse_mode = 3\nspecular_mode = 1\nroughness = 0.25", kind="SphereMesh")
    for lamp in ("OmniLight3D", "SpotLight3D"):
        add(lamp, tint, lamp=lamp)
        add(lamp + "-gloss", black + "roughness = 0.5", lamp=lamp)
        add(lamp + "-off", black, lamp=lamp, light="light_specular = 0")
    add("mixed", tint + "roughness = 0.75", angle=25, extra=(
        '[node name="Fill" type="OmniLight3D" parent="."]\nposition = Vector3(0.75, 0, 1)\n'
        'light_color = Color(0.5, 0.5, 1, 1)\nlight_energy = 0.25'))


def validate_materials(frames):
    material = {k[9:]: v for k, v in frames.items() if k.startswith("material-")}
    dark = {"unlit", "burley-105", "gloss-0", "specular-0", "metal-disabled", "lamp-off", "negative",
            "mirror-off", "toon-black", "OmniLight3D-off", "SpotLight3D-off"}
    if {k for k, f in material.items() if f == bytes((0, 0, 0, 255)) * (48 * 32)} != dark:
        raise AssertionError("unexpected black material or missing opaque surface")
    if material["default"] != material["explicit"] or material["implicit"] == material["default"]:
        raise AssertionError("unexpected fallback or StandardMaterial3D defaults")
    if material["mirror-peak"] != b"\xff" * (48 * 32 * 4):
        raise AssertionError("missing saturated GGX highlight")
    for label, counts in (("rim", {1466}), ("wide", {488}), ("edge", {1068, 1074})):
        if material["mirror-" + label][::4].count(255) not in counts:
            raise AssertionError(f"unexpected GGX highlight coverage at {label}")

    def center(name):
        offset = (16 * 48 + 24) * 4
        return material[name][offset:offset + 3]

    for order in (("gloss-1", "gloss-0.75", "gloss-0.5", "lamp-bright", "gloss-0.25"),
                  ("specular-0", "specular-0.25", "gloss-0.5", "specular-0.75", "specular-1"),
                  ("metal-1", "metal-0.75", "metal-0.5", "metal-0.25", "metal-0"),
                  ("burley-105", "wrap-105", "toon-105")):
        red = [center(name)[0] for name in order]
        if red != sorted(set(red)):
            raise AssertionError(f"unexpected material response {order}: {red}")
    r, g, b = center("colored")
    if not r > g > b == 0 or center("toon-highlight")[0] <= center("lambert")[0]:
        raise AssertionError("missing colored or toon highlight")
    for name in ("sphere-metal", "sphere-toon", "sphere-perspective", "implicit-sphere", "implicit-side"):
        if len(set(material[name][0::4])) < 5:
            raise AssertionError(f"{name} lacks shading variation")


def material_limits(iris):
    # Observed RGB maxima per scene. The coarsest sRGB steps near black
    # (13 to 18 and 18 to 22) each span just one mobile linear code.
    if iris:
        groups = {
            1: "implicit implicit-angle implicit-side implicit-local mirror-edge burley-60 burley-75 burley-85 "
               "gloss-0.125 gloss-0.25 specular-0.75 specular-1 metal-0 texture sphere sphere-perspective "
               "OmniLight3D SpotLight3D",
            2: "implicit-sphere gloss-0.5 metal-0.25 metal-0.5 metal-0.75 metal-1 lamp-bright toon-highlight tilt mixed",
            3: "gloss-0.75 colored sphere-metal sphere-toon SpotLight3D-gloss",
            4: "specular-0.25",
        }
    else:
        groups = {
            1: "implicit-angle implicit-sphere implicit-side implicit-local mirror-edge burley-60 burley-75 burley-85 gloss-0.25 "
               "gloss-0.5 specular-0.75 specular-1 metal-0 metal-0.5 texture toon-highlight tilt sphere "
               "sphere-perspective sphere-toon",
            2: "gloss-0.125 gloss-0.75 metal-0.25 metal-0.75 metal-1 lamp-bright mixed",
            3: "colored sphere-metal",
            4: "specular-0.25",
            5: "gloss-1 emission",
        }
    return {"material-" + label: limit for limit, labels in groups.items() for label in labels.split()}
