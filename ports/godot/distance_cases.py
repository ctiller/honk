"""Compare camera-dependent light energy and single-viewport geometry visibility."""
if __package__:
    from .budget_cases import lamp
    from .primitive_cases import packed
else:
    from budget_cases import lamp
    from primitive_cases import packed


def camera(z, offset=0):
    return f"""[node name="Root" type="Node3D"]
[node name="View" type="Camera3D" parent="."]
position = Vector3({-offset}, 0, {z})
h_offset = {offset}
projection = 1
size = 2
"""


def illuminated(z, lights, offset=0):
    scene = f"""[gd_scene format=3]

[sub_resource type="StandardMaterial3D" id="mat"]
diffuse_mode = 1
specular_mode = 2

[sub_resource type="QuadMesh" id="quad"]
size = Vector2(3, 2)
material = SubResource("mat")

{camera(z, offset)}
[node name="Front" type="MeshInstance3D" parent="."]
mesh = SubResource("quad")
"""
    for i, (kind, fields) in enumerate(lights):
        scene += f"""
[node name="Source{i}" type="{kind}Light3D" parent="."]
{fields}
"""
    return scene


def fading():
    enabled = "distance_fade_enabled = true"
    fade = enabled + "\ndistance_fade_begin = 2\ndistance_fade_length = 4\ndistance_fade_shadow = 1"
    for kind in ("Omni", "Spot"):
        def source(energy=0.5, extra=""):
            return lamp(kind, "r", energy=energy, extra=extra)

        # The camera is d units from the source, three more from the mesh.
        for d, weight in enumerate((1, 1, 1, 27/32, 1/2, 5/32, 0, 0)):
            yield f"{kind}-{d}", illuminated(d + 3, [source(extra=fade)]), weight
        for weight in (1, 27/32, 1/2, 5/32, 0):
            yield f"{kind}-energy-{weight}", illuminated(7, [source(0.5 * weight)]), weight
        yield kind + "-offset", illuminated(7, [source(extra=fade)], 3), 0.5
        # Four along the view axis and three across gives distance five.
        for suffix, energy, settings in (("side", 0.5, fade), ("side-fixed", 5/64, "")):
            light = lamp(kind, "r", x=3, energy=energy, extra=settings)
            yield f"{kind}-{suffix}", illuminated(7, [light]), None
        yield kind + "-disabled", illuminated(10, [source(extra=fade.replace("true", "false"))]), 1
        for d, weight in ((40, 1), (45, 0.5), (50, 0)):
            yield f"{kind}-default-{d}", illuminated(d + 3, [source(extra=enabled)]), weight
        for length in (0, -1):
            cut = fade.replace("length = 4", f"length = {length}")
            yield f"{kind}-cut-{length}", illuminated(5, [source(extra=cut)]), 1
            yield f"{kind}-past-{length}", illuminated(5.01, [source(extra=cut)]), 0
        # Eight stronger lamps beyond their fade still win the per-mesh slots.
        yield kind + "-rank", illuminated(10, [source()] + [lamp(kind, extra=fade)] * 8), 0
        # At the endpoint, a black light still consumes a view slot.
        for z, weight in ((9, 0), (10, 1)):
            blockers = [lamp(kind, energy=0.125, extra=fade + "\nlight_cull_mask = 2")] * 256
            yield f"{kind}-limit-{z}", illuminated(z, [source()] + blockers), weight
        sun = lamp("Directional", "r", energy=0.75)
        negative = "light_negative = true\n"
        yield kind + "-subtract", illuminated(7, [sun, source(extra=negative + fade)]), None
        yield kind + "-subtract-fixed", illuminated(7, [sun, source(0.25, negative)]), None
    yield "Directional", illuminated(10, [lamp("Directional", "r", extra=fade)]), None


def ranged(z, settings, offset=0, center=0):
    return f"""[gd_scene format=3]

[sub_resource type="StandardMaterial3D" id="back"]
shading_mode = 0
albedo_color = Color(0, 0, 1, 1)

[sub_resource type="StandardMaterial3D" id="front"]
shading_mode = 0
albedo_color = Color(1, 0, 0, 1)

[sub_resource type="QuadMesh" id="quad"]
size = Vector2(3, 2)
center_offset = Vector3(0, 0, {center})

{camera(z, offset)}
[node name="Back" type="MeshInstance3D" parent="."]
position = Vector3(0, 0, -3)
mesh = SubResource("quad")
material_override = SubResource("back")

[node name="Front" type="MeshInstance3D" parent="."]
mesh = SubResource("quad")
material_override = SubResource("front")
{settings}
"""


def walks():
    bands = """visibility_range_begin = 4
visibility_range_end = 10
visibility_range_begin_margin = 1
visibility_range_end_margin = 2"""
    # Revisit each band both after entering and after leaving the interval.
    path = (4, 6, 4, 2, 4, 6, 11, 13, 11, 6)
    for mode, expected in enumerate(("brrbbrrbbr", "rrrbrrrbrr", "rrrbrrrbrr")):
        settings = bands + f"\nvisibility_range_fade_mode = {mode}"
        yield f"bands-{mode}", ranged(path[0], settings), path, expected
    yield "begin", ranged(2, "visibility_range_begin = 5"), (2, 7, 14, 3), "brrb"
    yield "end", ranged(2, "visibility_range_end = 5"), (2, 7, 14, 3), "rbbr"
    yield "offset", ranged(4, "visibility_range_end = 4.5", offset=3), (4, 5), "rb"
    yield "center", ranged(4, "visibility_range_begin = 3", center=2), (4, 6), "br"
    yield "flat", ranged(4, "visibility_range_begin = 4"), (4, 4.001), "br"
    # A wide quad covers the view even with its center three units off axis.
    side = ranged(4, "visibility_range_end = 4.5").replace("Vector2(3, 2)", "Vector2(12, 2)")
    side = side.replace("visibility_range_end", "position = Vector3(3, 0, 0)\nvisibility_range_end")
    yield "side", side, (4, 3), "br"
    for initial in (1, 2, 3):
        # All masks pass the camera filter. Only an actual layer edit
        # removes the mesh from the spatial index and resets its history.
        scene = ranged(6, f"layers = {initial}\n{bands}")
        path = (6, 4, ("layers", 3), 6, 11, ("layers", 3), ("layers", 1))
        yield f"layers-{initial}", scene, path, "rrrrrrb" if initial == 3 else "rrbrrrb"


def add_distances(work, corpus):
    for label, scene, _ in fading():
        name = "fade-" + label
        (work / "primitive" / f"{name}.tscn").write_text(scene)
        corpus[name] = packed(name + ".tscn")
    for label, scene, path, _ in walks():
        name = "range-" + label
        (work / "primitive" / f"{name}.tscn").write_text(scene)
        # A separate prefix per sample keeps one image per fingerprint case.
        for i in range(len(path)):
            corpus[f"{name}-{i}"] = packed(name + ".tscn", path[1:i + 1])


def validate_distances(frames):
    red = bytes.fromhex("ff0000ff") * (48 * 32)
    blue = bytes.fromhex("0000ffff") * (48 * 32)
    if frames["fade-Directional"] != red:
        raise AssertionError("directional energy changed with distance")
    for label, _, weight in fading():
        kind = label.split("-")[0]
        if weight is not None and frames["fade-" + label] != frames[f"fade-{kind}-energy-{weight}"]:
            raise AssertionError(f"wrong energy in {label}")
    for kind in ("Omni", "Spot"):
        base = "fade-" + kind
        levels = [sum(frames[f"{base}-{i}"][::4]) for i in range(2, 7)]
        if levels[-1] or any(a <= b for a, b in zip(levels, levels[1:])):
            raise AssertionError(f"missing fade in {kind}")
        for probe in ("subtract", "side"):
            name = f"{base}-{probe}"
            if frames[name] != frames[name + "-fixed"] or not any(frames[name][::4]):
                raise AssertionError(f"wrong energy in {name}")
    for label, _, path, expected in walks():
        if len(path) != len(expected):
            raise AssertionError(label)
        for i, color in enumerate(expected):
            name = f"range-{label}-{i}"
            if frames[name] != (red if color == "r" else blue):
                raise AssertionError(f"wrong visibility in {name}")
