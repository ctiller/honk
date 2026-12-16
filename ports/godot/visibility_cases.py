"""Observe each level of a visibility hierarchy in a separate vertical strip."""
if __package__:
    from .distance_cases import camera
    from .primitive_cases import packed
else:
    from distance_cases import camera
    from primitive_cases import packed


def stage(z):
    scene = '[gd_scene format=3]\n'
    for key, color in (("r", "1,0,0"), ("g", "0,1,0"), ("b", "0,0,1"), ("w", "1,1,1")):
        scene += f"""
[sub_resource type="StandardMaterial3D" id="{key}"]
shading_mode = 0
albedo_color = Color({color},1)
"""
    return scene + f"""
[sub_resource type="StandardMaterial3D" id="lit"]
diffuse_mode = 1
specular_mode = 2

[sub_resource type="QuadMesh" id="quad"]
size = Vector2(1,2)

{camera(z)}
[node name="Back" type="MeshInstance3D" parent="."]
mesh = SubResource("quad")
material_override = SubResource("b")
scale = Vector3(3,1,1)
position = Vector3(0,0,-3)
"""


def strip(name, x, material, settings="", parent=".", target=""):
    ref = f'visibility_parent = NodePath("{target}")' if target else ""
    return f"""
[node name="{name}" type="MeshInstance3D" parent="{parent}"]
position = Vector3({x},0,0)
mesh = SubResource("quad")
material_override = SubResource("{material}")
{settings}
{ref}
"""


def plans():
    limits = "visibility_range_begin = 5\nvisibility_range_end = 11"
    margins = limits + "\nvisibility_range_begin_margin = 1\nvisibility_range_end_margin = 1"
    near = strip("Detail", 1, "g", target="../Front")
    far = strip("Front", -1, "r", limits)
    path = (3, 7, 14, 3)
    result = "bbg rbb bbb bbg"
    yield "siblings", far + near, path, result
    yield "forward", near + far, path, result
    yield "child", far + strip("Detail", 2, "g", parent="Front", target=".."), path, result
    group = '[node name="Group" type="Node3D" parent="."]\nvisibility_parent = NodePath("../Front")\n'
    leaf = strip("Detail", 1, "g", "top_level = true", parent="Group")
    yield "inherited", group + leaf + far, path, result
    other = strip("Other", 0, "w", "visibility_range_begin = 8")
    override = strip("Extra", 1, "g", target="../../Other", parent="Group")
    yield "override", far + other + group + override, path, "bbg rbg bwb bbg"
    yield "fan", group + leaf + strip("Extra", 0, "w", parent="Group") + far, path, "bwg rbb bbb bwg"
    yield "unbounded", strip("Front", -1, "r") + near, path, "rbb rbb rbb rbb"
    yield "hidden", strip("Front", -1, "r", limits + "\nvisible = false") + near, path, "bbg bbg bbg bbg"
    yield "empty", '[node name="Front" type="MeshInstance3D" parent="."]\n' + limits + "\n" + near, path, "bbg bbg bbg bbg"
    yield "masked", strip("Front", -1, "r", limits + "\nlayers = 0") + near, path, "bbg bbb bbb bbg"
    yield "offscreen", strip("Front", -3, "r", limits) + near, path, "bbg bbb bbb bbg"
    yield "parent-edit", far + near, (7, ("layers", 0), 3, ("layers", 1), 14), "rbb bbb bbg bbg bbb"
    yield "rename", far + near, (7, ("rename", "Front", "Distant"), 3, 14, 7), "rbb rbb bbg bbb rbb"
    yield "retarget", far + other + group + leaf, (
        7, ("parent", "Group", "../Other"), 9, ("parent", "Group", ""),
        ("parent", "Group", "../Front"), 3), "rbb rbg rwb rwg rwb bwg"
    yield "inherit-again", far + other + group + override, (
        7, ("parent", "Group/Extra", ""), 3, ("parent", "Group", "../Other"), 7), "rbg rbb bbg bbg bbg"
    # Losing the last dependent moves a proxy out of the prepass but
    # leaves its last cull flags in place until it is reindexed.
    for z, tag in ((3, "near"), (7, "shown"), (14, "far")):
        before = "bbg" if z == 3 else "rbb" if z == 7 else "bbb"
        after = "rbg" if z == 7 else "bbg"
        yield f"unlink-{tag}", far + near, (
            z, ("parent", "Detail", ""), 3, 14, 7, ("layers", 3), 14, 3
        ), " ".join([before] + [after] * 4 + ["rbg", "bbg", "bbg"])

    for mode in range(3):
        proxy = strip("Front", -1, "r", margins + f"\nvisibility_range_fade_mode = {mode}")
        walk = (4.5, 7, 4.5, 3, 4.5, 6.5, 11, 13, 11, 8)
        expected = ("bbg rbb rbb bbg bbg rbb rbb bbb bbb rbb" if mode == 0
                    else "rbg rbb rbg bbg rbg rbb rbg bbb rbg rbb")
        yield f"margins-{mode}", proxy + near, walk, expected
    # A masked parent advances its own hysteresis even outside the camera layers.
    yield "masked-walk", strip("Front", -1, "r", margins + "\nlayers = 0") + near, (
        4.5, 7, 4.5, 3), "bbg bbb bbb bbg"

    distant = strip("Front", -1, "r", "visibility_range_begin = 8\nvisibility_range_end = 12")
    middle = strip("Middle", 0, "w", limits, target="../Front")
    close = strip("Detail", 1, "g", target="../Middle")
    for i, nodes in enumerate((distant + middle + close, close + distant + middle, middle + close + distant)):
        yield f"chain-{i}", nodes, (3, 6, 9, 13, 6, 3), "bbg bwb rbb bbb bwb bbg"
    # Leaf ranges update inside the frustum even while the parent hides them.
    child = strip("Detail", 1, "g", margins, target="../Front")
    yield "leaf-history", far + child, (7, 4.5, 3, 4.5), "rbb bbg bbb bbb"
    # Intermediate proxies instead skip their own check while suppressed.
    branch = strip("Middle", 0, "w", margins, target="../Front")
    yield "branch-history", far + branch + close, (7, 4.5, 3, 4.5), "rbb bbg bbg bbg"

    for kind in ("Omni", "Spot", "Directional"):
        lamp = f"""
[node name="Lamp" type="{kind}Light3D" parent="Group"]
position = Vector3(1,0,3)
light_color = Color(0,1,0,1)
light_energy = 32
"""
        if kind != "Directional":
            lamp += f"{kind.lower()}_range = 12\n{kind.lower()}_attenuation = 0\n"
        if kind == "Spot":
            lamp += "spot_angle = 80\n"
        lit = strip("Receiver", 1, "lit")
        expected = "bbg rbg bbg bbg" if kind == "Directional" else "bbg rbk bbk bbg"
        yield kind, far + group + lamp + lit, path, expected


def add_visibility(work, corpus):
    for label, nodes, steps, _ in plans():
        name = "visibility-" + label
        (work / "primitive" / f"{name}.tscn").write_text(stage(steps[0]) + nodes)
        for i in range(len(steps)):
            corpus[f"{name}-{i}"] = packed(name + ".tscn", steps[1:i + 1])


def validate_visibility(frames):
    colors = dict(r="ff0000", g="00ff00", b="0000ff", w="ffffff", k="000000")
    for label, _, steps, expected in plans():
        if len(steps) != len(expected.split()):
            raise AssertionError(label)
        for i, strips in enumerate(expected.split()):
            name = f"visibility-{label}-{i}"
            row = b"".join(bytes.fromhex(colors[c] + "ff") * 16 for c in strips)
            if frames[name] != row * 32:
                raise AssertionError(f"wrong visibility in {name}")
