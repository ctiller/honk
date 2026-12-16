"""Shared meshes with independently masked cameras, lights and receivers."""
if __package__:
    from .primitive_cases import packed
else:
    from primitive_cases import packed


# Lamp order deliberately differs from the rendering order. Each lamp
# saturates one channel across the whole screen when it reaches a strip.
LAMPS = (
    ("SpotLight3D", "spot_range = 10\nspot_attenuation = 0\nspot_angle = 80"),
    ("DirectionalLight3D", ""),
    ("OmniLight3D", "omni_range = 10\nomni_attenuation = 0"),
)


def layouts():
    # Camera mask, mesh layers, light layers, light cull masks.
    three = (1, 2, 4)
    default = (None,) * 3
    yield "defaults", None, default, default, default
    yield "zero-camera", 0, three, three, three
    yield "zero-mesh", -1, (0, 0, 0), three, default
    yield "zero-light", 7, three, (0, 0, 0), default
    yield "zero-receiver", 7, three, three, (0, 0, 0)
    yield "all", 7, three, three, three
    yield "overlap", 7, (3, 5, 6), three, three
    yield "separate", 1, (3, 5, 9), default, (2, 4, 8)
    yield "cross", 7, three, three, (4, 1, 2)
    yield "reserved", None, (1 << 19, 1 << 20, 1 << 31), default, default
    yield "signed", -1, (-2147483648, -2, -1), (1, 2, 4), (-2147483648, 1, 2)
    yield "wrap", 4294967299, (-2147483649, 1 << 32, 4294967298), (1, 2, 1 << 32), (1 << 32, 4294967297, -1)
    yield "extremes", (1 << 63) - 1, (-(1 << 63), 1 << 31, 1), default, (-2147483649, -(1 << 63), (1 << 63) - 1)
    yield "high-receiver", 1, (0x80000001, 0x100001, 1), default, (1 << 31, 1 << 20, 0)
    yield "current", 2, three, (2, 2, 2), default
    yield "parent", 6, three, (2, 4, 1), (4, 2, 1)
    yield "budget", 7, three, three, three
    for mask in range(1, 8):
        yield f"view-{mask}", mask, three, three, (7, 7, 7)
        yield f"lamp-{mask}", mask, (7, 7, 7), three, default
        yield f"receiver-{mask}", 7, three, default, (mask, mask ^ 7, mask)
    for i in range(32):
        bit = 1 << i
        yield f"bit-{i}", bit, (bit, bit ^ 0xffffffff, 0xffffffff), (bit, 0xffffffff, bit), (bit, 0xffffffff ^ bit, 0)


def field(name, value):
    return "" if value is None else f"{name} = {value}"


def add_layers(work, corpus):
    for label, camera, meshes, lamps, receivers in layouts():
        scene = """[gd_scene format=3]

[sub_resource type="StandardMaterial3D" id="mat"]
diffuse_mode = 1
specular_mode = 2

[sub_resource type="QuadMesh" id="quad"]
size = Vector2(1, 2)
material = SubResource("mat")

[node name="Root" type="Node3D"]
"""
        for i, layers in enumerate(meshes):
            child = label == "parent" and i > 0
            scene += f"""
[node name="Strip{i}" type="MeshInstance3D" parent="{'Strip0' if child else '.'}"]
{field("layers", layers)}
mesh = SubResource("quad")
position = Vector3({i if child else i - 1}, 0, 0)
"""
        if label == "current":
            scene += """
[node name="Other" type="Camera3D" parent="."]
cull_mask = 1
"""
        scene += f"""
[node name="View" type="Camera3D" parent="."]
position = Vector3(0, 0, 3)
projection = 1
size = 2
{field("cull_mask", camera)}
{"current = true" if label == "current" else ""}
"""
        for i, (kind, extra) in enumerate(LAMPS):
            if label == "budget":
                for j in range(8):
                    scene += f"""
[node name="Extra{i}_{j}" type="{kind}" parent="."]
layers = 8
position = Vector3(0, 0, 1)
"""
            rgb = tuple(int(i == j) for j in range(3))
            scene += f"""
[node name="Lamp{i}" type="{kind}" parent="."]
position = Vector3(0, 0, 4)
light_color = Color({rgb[0]}, {rgb[1]}, {rgb[2]}, 1)
light_energy = 4
{field("layers", lamps[i])}
{field("light_cull_mask", receivers[i])}
{extra}
"""
        name = "layers-" + label
        (work / "primitive" / f"{name}.tscn").write_text(scene)
        corpus[name] = packed(name + ".tscn")


def validate_layers(frames):
    for label, camera, meshes, lamps, receivers in layouts():
        view = 0xfffff if camera is None else camera & 0xffffffff
        row = bytearray()
        for layers in meshes:
            obj = 1 if layers is None else layers & 0xffffffff
            visible = bool(view & obj)
            color = []
            for lamp, receiver in zip(lamps, receivers):
                seen = view & (1 if lamp is None else lamp)
                lit = obj & (0xffffffff if receiver is None else receiver)
                color.append(255 if visible and seen and lit else 0)
            row.extend(bytes([*color, 255 if visible else 0]) * 16)
        if frames["layers-" + label] != row * 32:
            raise AssertionError(f"incorrect camera or light mask in {label}")
