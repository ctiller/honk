"""Identify the winning mobile light slots by color, including dark contenders."""
if __package__:
    from .primitive_cases import packed
else:
    from primitive_cases import packed


def lamp(kind, color="k", *, x=0, z=3, energy=32, radius=12, angle=80, extra=""):
    rgb = dict(k="0, 0, 0", r="1, 0, 0", g="0, 1, 0", b="0, 0, 1")[color]
    fields = f"""position = Vector3({x}, 0, {z})
light_color = Color({rgb}, 1)
light_energy = {energy}
{extra}"""
    if kind != "Directional":
        key = kind.lower()
        fields += f"\n{key}_range = {radius}\n{key}_attenuation = 0"
        if kind == "Spot":
            fields += f"\nspot_angle = {angle}"
    return kind, fields


def plans():
    # Each colored probe would saturate its channel by itself.
    for kind in ("Directional", "Omni", "Spot"):
        for marker in range(11):
            lamps = [lamp(kind, "r" if j == marker else "k", energy=16 + j) for j in range(11)]
            accepted = marker < 8 if kind == "Directional" else marker >= 3
            yield f"{kind}-slot-{marker}", lamps, "r" if accepted else "k"

    sun = lamp("Directional")
    green = lamp("Directional", "g")
    yield "sun-mask", [lamp("Directional", extra="light_cull_mask = 2")] * 8 + [green], "k"
    yield "sun-view", [lamp("Directional", extra="layers = 2")] * 8 + [green], "g"
    yield "sun-hidden", [lamp("Directional", extra="visible = false")] * 8 + [green], "g"

    for kind in ("Omni", "Spot"):
        strong = lamp(kind, energy=256)
        weak = lamp(kind, energy=8)
        red = lamp(kind, "r")
        seven = [strong] * 7
        yield kind + "-late", [weak] * 63 + [red], "r"
        yield kind + "-first", [red] + [strong] * 63, "k"
        yield kind + "-layers", [lamp(kind, energy=256, extra="layers = 2")] * 8 + [red], "k"
        yield kind + "-mask", [lamp(kind, energy=256, extra="light_cull_mask = 2")] * 8 + [red], "r"
        yield kind + "-hidden", [lamp(kind, energy=256, extra="visible = false")] * 8 + [red], "r"
        yield kind + "-bounds", [lamp(kind, x=24, energy=8192)] * 8 + [red], "r"
        # Extend the mesh past the camera's right plane. A light can
        # overlap only the offscreen part and still take a slot.
        yield kind + "-frustum", [red] + [lamp(kind, x=10, z=2, radius=5, energy=4096)] * 8, "k"
        yield kind + "-outside", [red] + [lamp(kind, x=19, z=2, radius=5, energy=4096)] * 8, "r"
        near = 0.00001 if kind == "Omni" else 6.00001
        yield kind + "-floor", [red] + [lamp(kind, z=near, energy=0.0000001)] * 8, "k"
        # The minimum surface thickness moves the center of this quad
        # by 0.000005 along Z, across the score cutoff for the first probe.
        for dz, result in ((0.00008, "k"), (0.000085, "r")):
            z = dz if kind == "Omni" else 6 + dz
            yield f"{kind}-planar-{dz}", [red] + [lamp(kind, z=z, energy=0)] * 8, result
        for dz, result in ((0, "g"), (0.000005, "k")):
            z = dz if kind == "Omni" else 6 + dz
            ranked = [lamp(kind, "g", energy=1024)] + [lamp(kind, energy=1200 + i) for i in range(7)]
            yield f"{kind}-thin-{dz}", ranked + [lamp(kind, z=z, energy=0.0001)], result
            masked = lamp(kind, z=z, energy=0.0001, extra="layers = 2")
            yield f"{kind}-thin-masked-{dz}", ranked + [masked], result
        yield kind + "-touch", [red] + [lamp(kind, x=13.5, energy=4096, angle=120)] * 8, "r"
        yield kind + "-overlap", [red] + [lamp(kind, x=13.49, energy=4096, angle=120)] * 8, "k"
        yield kind + "-range", seven + [lamp(kind, "g", radius=8), lamp(kind, "b", radius=16)], (
            "b" if kind == "Omni" else "g")
        yield kind + "-center", seven + [lamp(kind, "g", z=2), lamp(kind, "b", z=5)], (
            "g" if kind == "Omni" else "b")
        yield kind + "-split", seven + [lamp(kind, "r", x=-0.75), lamp(kind, "b", x=0.75)], "rb"
        for i in (0, 3, 4, 11):
            yield f"{kind}-tie-{i}", [lamp(kind, "r" if j == i else "k") for j in range(12)], "k" if i < 4 else "r"
        for n in (255, 256, 257):
            yield f"{kind}-limit-{n}", [red] + [weak] * (n - 1), "k" if n > 256 else "r"
        yield kind + "-reverse", [weak] * 256 + [red], "r"
        yield kind + "-negative", [red] + [lamp(kind, energy=256, extra="light_negative = true")] * 8, "k"

    for angle in (89.99999, 90, 90.00001, 120):
        yield f"angle-{angle}", [lamp("Spot", energy=256)] * 7 + [
            lamp("Spot", "g", z=2, angle=angle), lamp("Spot", "b", z=5, angle=angle)], "b" if angle < 90 else "g"
    yield "independent", ([sun] * 7 + [lamp("Omni")] * 7 + [lamp("Spot")] * 7 +
                          [green, lamp("Omni", "r", energy=64), lamp("Spot", "b", energy=64)] +
                          [lamp("Directional"), lamp("Omni", energy=8), lamp("Spot", energy=8)]), "w"


def add_budgets(work, corpus):
    for label, lamps, result in plans():
        width = 3 if len(result) == 1 else 1.5
        if label.endswith(("-frustum", "-outside")):
            width = 24
        scene = f"""[gd_scene format=3]

[sub_resource type="StandardMaterial3D" id="mat"]
diffuse_mode = 1
specular_mode = 2

[sub_resource type="QuadMesh" id="quad"]
size = Vector2({width}, 2)
material = SubResource("mat")

[node name="Root" type="Node3D"]
[node name="View" type="Camera3D" parent="."]
position = Vector3(0, 0, 3)
projection = 1
size = 2
cull_mask = 1
"""
        for i in range(len(result)):
            scene += f"""
[node name="Strip{i}" type="MeshInstance3D" parent="."]
mesh = SubResource("quad")
position = Vector3({width * (i + 0.5 - 0.5 * len(result))}, 0, 0)
"""
        for i, (kind, fields) in enumerate(lamps):
            scene += f"""
[node name="Lamp{i}" type="{kind}Light3D" parent="."]
{fields}
"""
        name = "budget-" + label
        (work / "primitive" / f"{name}.tscn").write_text(scene)
        corpus[name] = packed(name + ".tscn")


def validate_budgets(frames):
    colors = dict(k="000000", r="ff0000", g="00ff00", b="0000ff", w="ffffff")
    for label, _, result in plans():
        row = b"".join(bytes.fromhex(colors[c] + "ff") * (48 // len(result)) for c in result)
        if frames["budget-" + label] != row * 32:
            raise AssertionError(f"unexpected light selection in {label}")
