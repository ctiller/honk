"""Exercise emission maps with shared samplers, both UV channels and lighting."""
if __package__:
    from .primitive_cases import packed
else:
    from primitive_cases import packed


GAINS = (0.0625, 0.125, 0.25, 0.375, 0.5, 0.625, 0.75, 0.875, 1, 1.125, 1.25,
         1.5, 1.75, 2, 2.5, 3, 4, 5, 8, 12, 16, 24, 32, 48, 64, 96, 128)
SHAPES = ("QuadMesh", "BoxMesh", "SphereMesh", "CylinderMesh", "CapsuleMesh", "PlaneMesh",
          "numeric", "compressed", "hybrid")


def plans():
    black = "0,0,0"
    white = "1,1,1"
    tint = "0.25,0.5,1"
    shift = "uv1_scale = Vector3(-2,1.5,7)\nuv1_offset = Vector3(1.25,-0.25,1)"
    secondary = "emission_on_uv2 = true"
    transform = "uv2_scale = Vector3(-1.5,1.75,1)\nuv2_offset = Vector3(0.125,0.25,0)"
    sun = """
[node name="Sun" type="DirectionalLight3D" parent="."]
light_energy = 0.375
"""

    def scene(*, color=black, op=0, energy=1, texture="grid", filt=0, fields="", mesh="QuadMesh",
              uv2=False, enabled=True, light="", pose=""):
        image = f'ExtResource("{texture}")' if texture else "null"
        transfer = '[ext_resource type="Texture2D" path="res://transfer.png" id="transfer"]' if texture == "transfer" else ""
        source = f'[ext_resource type="ArrayMesh" path="res://primitive/{mesh}.tres" id="saved"]'
        shape = ""
        instance = 'mesh = ExtResource("saved")\nsurface_material_override/3 = SubResource("mat")'
        if mesh.endswith("Mesh"):
            source = ""
            shape = f'[sub_resource type="{mesh}" id="shape"]\nmaterial = SubResource("mat")'
            if mesh == "QuadMesh":
                shape += "\nsize = Vector2(3, 2)"
            if uv2:
                shape += "\nadd_uv2 = true\nuv2_padding = 8"
            instance = 'mesh = SubResource("shape")'
        return f"""[gd_scene format=3]
[ext_resource type="Texture2D" path="res://grid.png" id="grid"]
[ext_resource type="Texture2D" path="res://tones.png" id="tones"]
{transfer}
{source}
[sub_resource type="StandardMaterial3D" id="mat"]
diffuse_mode = 1
specular_mode = 2
emission_enabled = {str(enabled).lower()}
emission = Color({color},0.5)
emission_energy_multiplier = {energy}
emission_operator = {op}
emission_texture = {image}
texture_filter = {filt}
{fields}
{shape}

[node name="Stage" type="Node3D"]
[node name="View" type="Camera3D" parent="."]
position = Vector3(0,0,3)
projection = 1
size = 2
[node name="Model" type="MeshInstance3D" parent="."]
{instance}
{pose}
{light}
"""

    yield "grid", scene()
    for gain in GAINS:
        yield f"transfer-{gain}", scene(texture="transfer", op=1, color=white, energy=gain)
        yield f"bilinear-{gain}", scene(texture="transfer", op=1, color=white, filt=1, energy=gain)
        if gain <= 4:
            yield f"filtered-{gain}", scene(texture="tones", op=1, color=white, filt=1, energy=gain)
    yield "disabled", scene(enabled=False, color=white)
    yield "multiply-black", scene(op=1)
    yield "multiply-white", scene(op=1, color=white)
    yield "clear", scene(fields="emission_texture = null", color=tint)
    yield "constant", scene(texture=None, color=tint)
    yield "missing", scene(texture=None, color=white, op=1)
    yield "zero", scene(energy=0, color=white)
    yield "unshaded", scene(fields="shading_mode = 0")
    yield "repeat", scene(fields=shift)
    yield "clamp", scene(fields=shift + "\ntexture_repeat = false")
    yield "linear", scene(filt=1)
    yield "linear-clamp", scene(filt=1, fields=shift + "\ntexture_repeat = false")
    yield "missing-uv", scene(fields=secondary)
    yield "missing-shift", scene(fields=secondary + "\nuv2_offset = Vector3(0.5,0.75,0)")
    yield "missing-detail", scene(fields=secondary + "\ndetail_uv_layer = 1\nuv2_offset = Vector3(0.5,0.75,0)")
    yield "particles", scene(fields="billboard_mode = 3\nparticles_anim_h_frames = 3\nparticles_anim_v_frames = 2")
    for op in (0, 1):
        for energy in (0.25, 0.75, 1, 2):
            for image in ("grid", "tones"):
                yield f"{image}-{op}-{energy}", scene(op=op, color=tint, energy=energy, texture=image)
        for filt in range(4):
            yield f"filter-{op}-{filt}", scene(op=op, color=tint, energy=0.5, filt=filt)
        for image in ("grid", "tones"):
            fields = f'albedo_texture = ExtResource("{image}")\nroughness = 0.5'
            yield f"sun-{op}-{image}", scene(op=op, color=tint, energy=0.25, fields=fields, light=sun)
            yield f"dark-{op}-{image}", scene(op=op, color=tint, energy=0.25, fields=fields)
    for mesh in SHAPES:
        pose = "rotation_degrees = Vector3(27,36,-9)" if mesh.endswith("Mesh") and mesh != "QuadMesh" else ""
        for name, extra in (("primary", ""), ("secondary", secondary), ("scaled", secondary + "\n" + transform),
                            ("detail", secondary + "\ndetail_uv_layer = 1\n" + transform),
                            ("ignore", secondary + "\n" + shift), ("inactive", transform)):
            yield f"{mesh}-{name}", scene(fields=extra, mesh=mesh, pose=pose, uv2=True)


def add_emission(work, corpus):
    for label, source in plans():
        name = case_name(label)
        (work / "primitive" / f"{name}.tscn").write_text(source)
        corpus[name] = packed(name + ".tscn")


def case_name(label):
    if label.startswith(("numeric-", "compressed-", "hybrid-")):
        mesh, test = label.split("-", 1)
        return f"saved-{mesh}-emission-{test}"
    return "emission-" + label


def validate_emission(frames):
    def frame(label):
        return frames[case_name(label)]

    def same(*names):
        if len({frame(n) for n in names}) != 1:
            raise AssertionError(f"expected identical emission in {names}")

    def distinct(*names):
        if len({frame(n) for n in names}) != len(names):
            raise AssertionError(f"missing emission variation in {names}")

    black = bytes((0, 0, 0, 255)) * (48 * 32)
    if frame("disabled") != black or frame("unshaded") != bytes([255]) * len(black):
        raise AssertionError("unexpected emission without shading or enable")
    same("disabled", "multiply-black", "missing", "zero")
    same("clear", "constant")
    same("grid", "multiply-white", "QuadMesh-primary")
    same("missing-uv", "missing-shift", "particles")
    distinct("missing-uv", "missing-detail", "grid", "disabled", "constant")
    for key in ("grid", "repeat", "clamp", "linear", "linear-clamp"):
        if frame(key) != frames["albedo-" + key]:
            raise AssertionError(f"emission and albedo sampler disagree for {key}")
    if frame("filtered-1") != frames["albedo-linear-tones"]:
        raise AssertionError("filtered emission differs from albedo at unit energy")
    distinct(*(f"filtered-{gain}" for gain in GAINS if gain <= 4))
    distinct(*(f"bilinear-{gain}" for gain in GAINS))
    for op in (0, 1):
        for image in ("grid", "tones"):
            distinct(*(f"{image}-{op}-{gain}" for gain in (0.25, 0.75, 1, 2)))
        same(f"filter-{op}-0", f"filter-{op}-2")
        same(f"filter-{op}-1", f"filter-{op}-3")
        distinct(f"filter-{op}-0", f"filter-{op}-1", "disabled")
        same(f"dark-{op}-grid", f"dark-{op}-tones")
        distinct(f"sun-{op}-grid", f"sun-{op}-tones", f"dark-{op}-grid")
    for mesh in SHAPES:
        same(mesh + "-primary", mesh + "-inactive")
        same(mesh + "-secondary", mesh + "-scaled", mesh + "-ignore")
        distinct(mesh + "-primary", mesh + "-secondary", mesh + "-detail")
    previous = bytes(256)
    for gain in GAINS:
        # Nearest sampling maps each of the 256 codes to a 3 by 2 cell.
        data = frame(f"transfer-{gain}")
        filtered = frame(f"bilinear-{gain}")
        if filtered == data or filtered[0::4] != filtered[1::4] or filtered[0::4] != filtered[2::4]:
            raise AssertionError(f"expected bilinear grayscale at gain {gain}")
        ramp = bytes(data[4 * (96 * y + 3 * x)] for y in range(16) for x in range(16))
        if ramp[0] or ramp != bytes(sorted(ramp)) or ramp == previous or any(a > b for a, b in zip(previous, ramp)):
            raise AssertionError(f"unexpected transfer curve at gain {gain}")
        expected = bytes(c for y in range(32) for x in range(48)
                         for c in (ramp[y // 2 * 16 + x // 3],) * 3 + (255,))
        if data != expected or (gain == 1 and len(set(ramp)) < 200):
            raise AssertionError(f"invalid grayscale texture at gain {gain}")
        previous = ramp
