"""Compare StandardMaterial3D vertex transforms against Godot mobile."""
if __package__:
    from .primitive_cases import packed
else:
    from primitive_cases import packed


def scene(mode, *, orbit="0,0,0", pose="0,0,0", scale="1,1,1", origin="0,0,0", bounds="",
          keep=False, fixed=False, grow=None, extra="", lighting="", cull=0,
          shape="QuadMesh", dimensions="size = Vector2(1.5,1)", z=3, lens="projection = 1\nsize = 2"):
    shading = "diffuse_mode = 1\nspecular_mode = 2" if lighting else "shading_mode = 0"
    offset = "" if grow is None else f"grow = true\ngrow_amount = {grow}"
    return f"""[gd_scene format=3]
[ext_resource type="Texture2D" path="res://grid.png" id="art"]

[sub_resource type="StandardMaterial3D" id="mat"]
{shading}
albedo_texture = ExtResource("art")
texture_filter = 0
cull_mode = {cull}
billboard_mode = {mode}
billboard_keep_scale = {str(keep).lower()}
fixed_size = {str(fixed).lower()}
{offset}
{extra}

[sub_resource type="{shape}" id="shape"]
material = SubResource("mat")
{dimensions}

[sub_resource type="StandardMaterial3D" id="white"]
shading_mode = 0

[sub_resource type="QuadMesh" id="bg"]
size = Vector2(100,100)
material = SubResource("white")

[node name="Stage" type="Node3D"]
[node name="Rig" type="Node3D" parent="."]
rotation_degrees = Vector3({orbit})
[node name="View" type="Camera3D" parent="Rig"]
position = Vector3(0,0,{z})
{lens}
[node name="Back" type="MeshInstance3D" parent="Rig/View"]
mesh = SubResource("bg")
position = Vector3(0,0,-20)
[node name="Front" type="MeshInstance3D" parent="."]
mesh = SubResource("shape")
position = Vector3({origin})
rotation_degrees = Vector3({pose})
scale = Vector3({scale})
{bounds}
{lighting}
"""


def frustums():
    for keep in (0, 1):
        lens = f"projection = 2\nkeep_aspect = {keep}\nnear = 0.05\nsize = 0.1"
        # Both boxes intersect the taller, wider view only.
        for axis, origin in (("x", "3.5,0,0"), ("y", "0,2.5,0")):
            bounds = f"custom_aabb = AABB({origin},0.2,0.2,0.2)"
            yield f"clip-{axis}-{keep}", scene(1, lens=lens, bounds=bounds)
        # At 48:32 these two asymmetric frusta are identical.
        size = "0.09375" if keep == 0 else "0.0625"
        offset = (f"projection = 2\nkeep_aspect = {keep}\nnear = 0.0625\nsize = {size}\n"
                  "frustum_offset = Vector2(0.015625,-0.0078125)")
        for mode in range(4):
            for fixed in (0, 1):
                label = f"{mode}-{fixed}-{keep}"
                yield "center-" + label, scene(mode, fixed=bool(fixed), lens=lens)
                yield "offset-" + label, scene(mode, fixed=bool(fixed), lens=offset)


def plans():
    yield from frustums()
    scale = "1.5,0.75,0.5"
    pose = "23,48,12"
    tilted = "-27,32,14"
    for mode in range(4):
        yield f"plain-{mode}", scene(mode)
        yield f"rotated-{mode}", scene(mode, pose=pose)
        yield f"scaled-{mode}", scene(mode, scale=scale)
        yield f"keep-{mode}", scene(mode, pose=pose, scale=scale, keep=True)
        for name, orbit in (("yaw", "0,52,0"), ("pitch", "35,0,0"), ("roll", "0,0,41"), ("mixed", tilted)):
            yield f"{name}-{mode}", scene(mode, orbit=orbit)
            yield f"{name}-shift-{mode}", scene(mode, orbit=orbit, origin="-0.31,0.16,0.12", pose=pose, cull=2)
        for cull in range(3):
            yield f"mirror-{mode}-{cull}", scene(mode, scale="-1,1,1", keep=True, cull=cull)
        for z in (2, 4, 8):
            yield f"depth-{mode}-{z}", scene(mode, pose=pose, lens="fov = 62", z=z, fixed=True,
                                             dimensions="size = Vector2(0.69,0.43)")
        for size in (1, 3, 7):
            yield f"size-{mode}-{size}", scene(mode, orbit=tilted, fixed=True, lens=f"projection = 1\nsize = {size}")
        yield f"frustum-{mode}", scene(mode, fixed=True, dimensions="size = Vector2(0.5,0.25)",
                                      lens="projection = 2\nsize = 0.072\nfrustum_offset = Vector2(0.011,0.004)")
    for grid in ((1, 1), (3, 2), (3, 1), (1, 2)):
        h, v = grid
        fields = f"particles_anim_h_frames = {h}\nparticles_anim_v_frames = {v}"
        yield f"atlas-{h}-{v}", scene(3, pose=pose, extra=fields)
        yield f"loop-{h}-{v}", scene(3, extra=fields + "\nparticles_anim_loop = true")
    shift = "uv1_offset = Vector3(1,1,0)\nparticles_anim_h_frames = 3\nparticles_anim_v_frames = 2"
    yield "atlas-shift", scene(3, extra=shift)
    yield "atlas-ignored", scene(1, extra=shift)
    for name, bounds in (("bounds", ""), ("small-margin", "extra_cull_margin = 1"),
                         ("wide-margin", "extra_cull_margin = 3"),
                         ("custom", "custom_aabb = AABB(-4,-1,-1,8,2,2)"),
                         ("cleared", "custom_aabb = AABB(0,0,0,0,0,0)")):
        yield name, scene(1, origin="2.1,0,0", scale="0.2,1,1", bounds=bounds)
    behind = "custom_aabb = AABB(-1,-1,4,2,2,1)"
    yield "behind", scene(1, bounds=behind)
    yield "moved", scene(1, origin="0.5,0,0")
    for name, y in (("inside", "0.99999"), ("touch", "1"), ("outside", "1.00001")):
        yield f"edge-{name}", scene(1, bounds=f"custom_aabb = AABB(0,{y},0,0.1,0.1,0.1)")
    yield "behind-margin", scene(1, bounds=behind + "\nextra_cull_margin = 2")
    for mode in range(4):
        for label, size in (("point", "0,0,0"), ("x", "0.1,0,0"), ("y", "0,0.1,0"), ("z", "0,0,0.1")):
            box = f"custom_aabb = AABB(1,0,0,{size})"
            yield f"box-{mode}-{label}", scene(mode, bounds=box)
            if label == "point":
                yield f"box-{mode}-margin", scene(mode, bounds=box + "\nextra_cull_margin = 0.1")
    offset = "custom_aabb = AABB(-1,-1,-3,2,2,1)"
    yield "range", scene(1, bounds=offset + "\nvisibility_range_end = 4")
    yield "range-margin", scene(1, bounds=offset + "\nvisibility_range_end = 4\nextra_cull_margin = 5")
    yield "range-near", scene(1, bounds=offset + "\nvisibility_range_begin = 4")
    lamp = """
[node name="Point" type="OmniLight3D" parent="."]
position = Vector3(0,0,1)
omni_range = 2
omni_attenuation = 0
light_energy = 16
"""
    yield "point", scene(1, lighting=lamp)
    yield "point-miss", scene(1, lighting=lamp, bounds=offset)
    yield "point-match", scene(1, lighting=lamp, bounds=offset + "\nextra_cull_margin = 2")
    yield "growth-off", scene(0, pose=pose, extra="grow_amount = 0.5")
    for i, amount in enumerate((-0.5, 0, 0.5)):
        for mode in range(4):
            yield f"grow-{mode}-{i}", scene(mode, grow=amount, lens="fov = 55", z=2.5)
        yield f"slide-{i}", scene(0, grow=amount, pose=pose)
    sun = """
[node name="Sun" type="DirectionalLight3D" parent="."]
light_energy = 0.625
rotation_degrees = Vector3(31,15,10)
"""
    for mode in range(4):
        for i, orbit in enumerate(("0,0,0", tilted)):
            yield f"sun-{mode}-{i}", scene(mode, lighting=sun, pose=pose, orbit=orbit, scale=scale,
                                           keep=True, cull=2)
        for i, mesh in enumerate(("BoxMesh", "SphereMesh")):
            yield f"solid-{mode}-{i}", scene(mode, shape=mesh, dimensions="", orbit=tilted,
                                             pose=pose, scale=scale, keep=True, grow=0.08, cull=2)
        yield f"lamp-{mode}", scene(mode, lighting=sun, pose=pose, orbit=tilted, shape="BoxMesh",
                                    dimensions="", scale=scale, grow=0.12, keep=True, cull=2)
        yield f"back-{mode}", scene(mode, lighting=sun, pose="11,160,17", cull=1,
                                    origin="-0.25,0,0", grow=0.35, lens="fov = 48")
        yield f"double-{mode}", scene(mode, lighting=sun, pose="11,160,17", cull=2,
                                      origin="-0.25,0,0", grow=0.35, lens="fov = 48")


def box_edits():
    empty = ("box", 1, 0, 0, 0, 0, 0)
    clear = ("box", 0, 0, 0, 0, 0, 0)
    behind = ("box", -1, -1, 4, 2, 2, 1)
    return (empty, ("layers", 3), clear, behind, empty, clear, empty)


def add_billboards(work, corpus):
    for label, source in plans():
        name = "billboard-" + label
        (work / "primitive" / f"{name}.tscn").write_text(source)
        corpus[name] = packed(name + ".tscn")
    for i in range(len(box_edits())):
        corpus[f"billboard-edit-{i}"] = packed("billboard-plain-1.tscn", box_edits()[:i + 1])
    point = ("box", 2, 1, 1, 0, 0, 0)
    solid = ("box", 0, 0, 0, 0.2, 0.2, 0.2)
    steps = (point, ("move", 0.5, 0, 0), solid, point, ("move", 0, 0, 0))
    for mode in range(4):
        for n in (2, 3, 5):
            corpus[f"billboard-move-{mode}-{n}"] = packed(f"billboard-plain-{mode}.tscn", steps[:n])
    for edit in (("move", 0.5, 0, 0), ("layers", 3)):
        paused = (("camera", 0), edit, point, ("camera", 1))
        corpus[f"billboard-camera-{edit[0]}"] = packed("billboard-plain-1.tscn", paused)


def validate_billboards(frames):
    def frame(name):
        return frames["billboard-" + name]

    def same(a, *others):
        for b in others:
            if frame(a) != frame(b):
                raise AssertionError(f"expected {a} to match {b}")

    def distinct(*names):
        if len({frame(n) for n in names}) != len(names):
            raise AssertionError(f"missing variation among {names}")

    for mode in (1, 2, 3):
        same("plain-0", f"plain-{mode}", f"rotated-{mode}", f"scaled-{mode}", f"yaw-{mode}")
        same("scaled-0", f"keep-{mode}")
    for name in ("yaw", "pitch", "roll", "mixed"):
        same("plain-0", f"{name}-1", f"{name}-3")
    distinct("mixed-0", "mixed-1", "mixed-2")
    same("rotated-0", "growth-off", "slide-1")
    distinct("slide-0", "slide-1", "slide-2")
    for mode in range(4):
        same(f"depth-{mode}-2", f"depth-{mode}-4", f"depth-{mode}-8")
        same(f"size-{mode}-1", f"size-{mode}-3", f"size-{mode}-7")
        distinct(*(f"grow-{mode}-{i}" for i in range(3)))
    for h in (1, 3):
        for v in (1, 2):
            same(f"atlas-{h}-{v}", f"loop-{h}-{v}")
    distinct("atlas-1-1", "atlas-3-2", "atlas-1-2", "atlas-3-1", "atlas-shift")
    same("plain-0", "atlas-1-1", "atlas-ignored")
    if frame("bounds") != bytes([255]) * (48 * 32 * 4):
        raise AssertionError("the original bounds must be culled before billboarding")
    same("bounds", "small-margin", "cleared", "behind", "range", "range-margin")
    same("wide-margin", "custom")
    distinct("bounds", "custom", "plain-0")
    same("plain-0", "behind-margin", "range-near")
    same("point", "point-match")
    distinct("point", "point-miss")
    same("double-0", "back-0")
    distinct("moved", "plain-0")
    same("moved", "camera-move")
    same("plain-0", "camera-layers")
    same("bounds", "edge-touch", "edge-outside")
    same("plain-0", "edge-inside")
    same("bounds", "clip-x-0", "clip-y-0")
    same("center-1-0-1", "clip-x-1", "clip-y-1")
    distinct("bounds", "center-1-0-0", "center-1-0-1", "center-1-1-0", "center-1-1-1")
    for mode in range(4):
        for fixed in (0, 1):
            label = f"{mode}-{fixed}"
            same(f"offset-{label}-0", f"offset-{label}-1")
            distinct("bounds", f"offset-{label}-0", f"center-{label}-0", f"center-{label}-1")
    for i, visible in enumerate((True, False, True, False, False, True, True)):
        same("plain-0" if visible else "bounds", f"edit-{i}")
    for mode in range(4):
        same("bounds", f"box-{mode}-point")
        same("plain-0", f"move-{mode}-2")
        same("moved", f"move-{mode}-3", f"move-{mode}-5")
        same("plain-0", *(f"box-{mode}-{s}" for s in ("x", "y", "z", "margin")))
