"""Mobile distance and height fog, including consecutive opaque sky draws."""
if __package__:
    from .diffuse_cases import scene
    from .primitive_cases import packed
else:
    from diffuse_cases import scene
    from primitive_cases import packed


def stage(*opts, material="", kind=None, **kw):
    fields = "\n".join(opts)
    src = scene(material, kind=kind, **kw).replace("size = Vector2(3,2)", "size = Vector2(2,1)")
    env = f"""[sub_resource type="Environment" id="fog"]
background_mode = 1
background_color = Color(0.25,0.5,0.75,1)
ambient_light_source = 1
fog_enabled = true
{fields}
"""
    return src.replace("[sub_resource type=", env + "[sub_resource type=", 1) + """
[node name="World" type="WorldEnvironment" parent="."]
environment = SubResource("fog")
"""


def fog_cases():
    red = "fog_light_color = Color(1,0,0,1)"
    depth = "fog_mode = 1\nfog_depth_begin = 2\nfog_depth_end = 4"
    unlit = "shading_mode = 0"
    emission = "emission_enabled = true\nemission = Color(0,1,0,1)"
    colors = ("1,0,0", "0,1,0", "0,0,1")
    for i, index in enumerate((0, 0, 1, 1, 2, 2, 0, 2, 1)):
        src = stage("fog_sky_affect = 0", "fog_density = 0")
        yield f"history-{i}", src.replace("0.25,0.5,0.75", colors[index]), True
    yield "skip-alpha", stage("fog_sky_affect = 0"), False
    yield "skip-off", stage("fog_enabled = false"), True
    yield "resume", stage("fog_sky_affect = 0"), True
    for solid in (False, True):
        prefix = "solid-" if solid else "alpha-"
        for key, props in (
            ("default", ()), ("zero", ("fog_density = 0",)), ("off", ("fog_enabled = false",)),
            ("red", (red,)), ("dense", (red, "fog_density = 1",)), ("depth", (red, depth)),
            ("exp-zero", (red, "fog_mode = 0")), ("depth-first", (red, "fog_density = 0.1", depth)),
            ("depth-last", (red, depth, "fog_density = 0.1")), ("half-sky", (red, "fog_sky_affect = 0.5")),
            ("no-sky", (red, "fog_sky_affect = 0")),
            ("half-bg", (red, "fog_sky_affect = 0.5", "background_energy_multiplier = 0.5")),
            ("height", (red, "fog_height_density = 1")), ("height-negative", (red, "fog_height_density = -1")),
        ):
            yield prefix + key, stage(*props), solid
        for key, material in (("plain", unlit), ("disabled", "disable_fog = true"),
                              ("unlit-off", unlit + "\ndisable_fog = true"), ("emission", emission)):
            yield prefix + key, stage(red, depth, material=material), solid
    for d in (0.0001, 0.01, 0.1, 0.25, 0.5, 1.0):
        yield f"exp-{d}", stage(red, f"fog_density = {d}"), False
        yield f"curve-{d}", stage(red, depth, f"fog_depth_curve = {d}"), False
    for e in (0, 0.25, 0.5, 1.0, 2, 8):
        yield f"energy-{e}", stage(depth, f"fog_light_energy = {e}"), True
    yield "sphere", stage(red, depth, shape="SphereMesh"), True
    yield "perspective", stage(red, depth, perspective=True), True
    yield "orm", stage(red, depth, packed=True), True
    for energy in (0.125, 0.25, 0.5, 0.75, 1, 1.25, 2, 4):
        for sky in (0, 0.25, 0.75):
            yield f"background-{energy}-{sky}", stage(
                red, f"fog_sky_affect = {sky}", f"background_energy_multiplier = {energy}"), True
        yield f"emission-{energy}", stage(red, depth, material=f"{emission}\nemission_energy_multiplier = {energy}"), True
        yield f"height-{energy}", stage(red, "fog_height_density = 0.5", f"fog_height = {energy}"), True
    for d in (0.00001, 0.000099, 0.0001, 0.00011, 0.001, 0.02, -0.04, -0.5):
        yield f"tiny-{d}", stage(red, f"fog_height_density = {d}", "fog_height = 40", "fog_density = 0"), False
    for curve in (0.1, 0.2, 0.3, 0.4, 0.7, 1.25, 2, 4, 6):
        for shape in ("QuadMesh", "SphereMesh"):
            yield f"exp-{shape}-{curve}", stage(f"fog_density = {curve}", shape=shape), False
            yield f"depth-{shape}-{curve}", stage(depth, f"fog_depth_curve = {curve}", shape=shape), False
    for key, props in (("below", "fog_depth_end = 2.5\nfog_depth_begin = 3.5"),
                       ("default", "fog_depth_end = 4"), ("far", "fog_depth_begin = 1\nfog_depth_end = 0"),
                       ("negative", "fog_depth_end = -1"), ("beyond", "fog_depth_begin = 4\nfog_depth_end = 2")):
        src = stage(red, "fog_mode = 1", props).replace("size = 2\n", "size = 2\nfar = 5\n")
        yield "range-" + key, src, False
    for d in (0.1, 0.333, 0.5, 0.75, 1, 1.5):
        for key, material in (("texture", 'albedo_texture = ExtResource("grid")'), ("tint", "albedo_color = Color(0.25,0.5,0.75,1)")):
            yield f"unlit-{key}-{d}", stage(f"fog_density = {d}", material=unlit + "\n" + material), False

    yield "reset", stage(red, depth, "fog_mode = 0"), False
    yield "orm-off", stage(red, depth, material="disable_fog = true", packed=True), True
    yield "scatter-off", stage(red, "fog_sun_scatter = 0", "fog_aerial_perspective = 0"), False
    yield "lit", stage(red, depth, kind="DirectionalLight3D", angle=0), False
    yield "bright", stage(red, depth, kind="DirectionalLight3D", angle=0, energy=6), False
    yield "ambient", stage(red, depth, "ambient_light_source = 2", "ambient_light_color = Color(0,1,0,1)"), False
    yield "mapped", stage(red, depth, material='emission_enabled = true\nemission_texture = ExtResource("grid")'), False
    override = '[sub_resource type="Environment" id="other"]\nambient_light_source = 1\n'
    src = stage(red, depth).replace('[sub_resource type="Environment"', override + '[sub_resource type="Environment"', 1)
    yield "camera-off", src.replace("position =", 'environment = SubResource("other")\nposition ='), False
    yield "camera-on", src.replace('environment = SubResource("fog")', 'environment = SubResource("other")').replace(
        "position =", 'environment = SubResource("fog")\nposition ='), False

    for rotation in (0, 90, 180):
        src = stage(red, "fog_height_density = 1", "fog_height = 2")
        transform = f"position = Vector3(0,2,0)\nrotation_degrees = Vector3(0,0,{rotation})"
        yield f"height-rig-{rotation}", src.replace('[node name="Model"', transform + '\n[node name="Model"'), False
    yield "clear", stage(red, "background_mode = 0", "fog_sky_affect = 0.25"), True
    yield "clear-again", stage(red, "background_mode = 0", "fog_sky_affect = 0.25"), True
    for mode, base in ((1, "1,1,1"), (2, "0,0,0")):
        material = (f"{unlit}\nalbedo_color = Color({base},1)\ndetail_enabled = true\n"
                    f'detail_albedo = ExtResource("grid")\ndetail_blend_mode = {mode}')
        yield f"detail-{mode}", stage(depth, "fog_light_color = Color(0.5,0.5,0.5,1)", material=material), False
        yield f"detail-off-{mode}", stage(depth, "fog_light_color = Color(0.5,0.5,0.5,1)",
                                        material=material + "\ndisable_fog = true", packed=True), False
    for energy in (4, 100):
        for sky, gain in ((0, energy), (1, 1024)):
            src = stage("fog_light_color = Color(1,0.5,0.25,1)", f"background_energy_multiplier = {gain}",
                        f"fog_sky_affect = {sky}").replace("0.25,0.5,0.75,1", "1,1,1,1")
            yield f"bright-sky-{energy}-{sky}", src, True
    yield from aerial_cases()


AERIAL = (0, 0.01, 0.125, 0.25, 0.333, 0.5, 0.75, 1)


def aerial_cases():
    red = "fog_light_color = Color(1,0,0,1)"
    depth = "fog_mode = 1\nfog_depth_begin = 2\nfog_depth_end = 4"
    dense = "fog_density = 16"
    full = "fog_aerial_perspective = 1"
    # Separate the sky's previous clear from the material's black radiance.
    blue = "background_color = Color(0,0,1,1)"
    green = "background_color = Color(0,1,0,1)"
    yield "aerial-prime", stage(red, dense, blue), True
    yield "aerial-see-blue", stage(red, dense, full, green), True
    yield "aerial-skip", stage(red, dense, full, blue), False
    yield "aerial-see-green", stage(red, dense, full), True
    yield "aerial-near-one", stage(red, "fog_aerial_perspective = 0.0000001"), True
    for opaque in (False, True):
        prefix = "aerial-solid-" if opaque else "aerial-alpha-"
        for value in AERIAL:
            aerial = f"fog_aerial_perspective = {value}"
            for label, fields in (("red", (red, dense)), ("depth", (depth,)), ("natural", ()),
                                  ("reset", ("background_mode = 0",)), ("same", ("background_mode = 1",)),
                                  ("half", ("fog_sky_affect = 0.5",)), ("dark", ("fog_light_energy = 0",)),
                                  ("bright", ("fog_light_energy = 4", "background_energy_multiplier = 1.25"))):
                yield f"{prefix}{label}-{value}", stage(aerial, *fields), opaque
            yield f"{prefix}override-{value}", stage("background_mode = 0", aerial, red, dense), opaque
            yield f"{prefix}off-{value}", stage(aerial, dense, material="disable_fog = true", packed=True), opaque
            yield f"{prefix}unlit-{value}", stage(aerial, "fog_density = 0.5", material="shading_mode = 0"), opaque


def add_fog(work, corpus):
    for label, source, opaque in fog_cases():
        name = f"fog-{label}"
        path = name + ".tscn"
        (work / "primitive" / path).write_text(source)
        corpus[name] = packed(path, (), opaque=opaque)


def validate_fog(frames):
    def frame(label):
        return frames["fog-" + label]

    def same(base, *others):
        for label in others:
            if frame(label) != frame(base):
                raise AssertionError(f"fog mismatch between {label} and {base}")

    def distinct(*labels):
        if len({frame(label) for label in labels}) != len(labels):
            raise AssertionError(f"missing fog variation in {labels}")

    black = bytes((0, 0, 0, 255))
    red = bytes((255, 0, 0, 255))
    green = bytes((0, 255, 0, 255))
    blue = bytes((0, 0, 255, 255))
    for i, expected in enumerate((black, red, red, green, green, blue, blue, red, blue)):
        if frame(f"history-{i}")[:4] != expected:
            raise AssertionError(f"incorrect fog history on draw {i}")
    if frame("resume")[:4] != green:
        raise AssertionError("transparent or fog-disabled draw changed the sky")
    if frame("bright-sky-4-1")[:4] != bytes((255, 137, 0, 255)) or frame("bright-sky-100-1")[:4] != black:
        raise AssertionError("lost the sky blend's single-precision cancellation")
    center = 4 * (16 * 48 + 24)
    if frame("aerial-near-one")[:4] != red:
        raise AssertionError("near-full fog tint failed to resolve to red")
    for label, background in (("see-blue", blue), ("skip", bytes((0, 0, 255, 0))), ("see-green", green)):
        data = frame("aerial-" + label)
        if data[:4] != background or data[center:center + 4] != black:
            raise AssertionError(f"wrong sky history or material radiance in aerial-{label}")
    for prefix in ("aerial-alpha-", "aerial-solid-"):
        for key in ("reset", "same"):
            same(prefix + key + "-0", *(prefix + key + f"-{v}" for v in AERIAL[1:]))
        for key in ("red", "override", "depth", "unlit"):
            distinct(*(prefix + key + f"-{v}" for v in AERIAL))
        for v in AERIAL:
            data = frame(prefix + f"red-{v}")
            if data[center:center + 4] != frame(prefix + f"override-{v}")[center:center + 4]:
                raise AssertionError(f"flat background changed the mesh tint at {v}")
            if frame(prefix + f"off-{v}")[center:center + 4] != black:
                raise AssertionError("aerial perspective reached an opted-out surface")
    for v in AERIAL:
        same(f"aerial-alpha-natural-{v}", f"aerial-alpha-half-{v}")
        same("alpha-off", f"aerial-alpha-off-{v}", f"aerial-alpha-dark-{v}")
    same("alpha-default", "aerial-alpha-natural-0", "aerial-alpha-same-1")
    same("alpha-off", "aerial-alpha-red-1", "aerial-alpha-depth-1")
    distinct(*(f"aerial-solid-dark-{v}" for v in AERIAL))
    for label, rgb in (("detail-1", (204, 255, 255)), ("detail-2", (92, 0, 0)),
                       ("detail-off-1", (255, 255, 255)), ("detail-off-2", (0, 0, 0))):
        if frame(label)[center:center + 4] != bytes((*rgb, 255)):
            raise AssertionError(f"premature detail clamp or wrong fog opt-out in {label}")
    same("alpha-red", "reset", "scatter-off", "alpha-half-sky", "alpha-no-sky")
    same("alpha-off", "alpha-zero", "alpha-disabled", "tiny-0.0001", "range-below", "range-default")
    same("alpha-height", "height-rig-0")
    same("alpha-height-negative", "height-rig-180")
    same("alpha-depth", "camera-on", "curve-1.0")
    same("alpha-emission", "ambient")
    same("solid-depth", "orm")
    same("solid-disabled", "orm-off")
    for prefix in ("alpha-", "solid-"):
        same(prefix + "dense", prefix + "exp-zero")
        same(prefix + "depth", prefix + "depth-first")
        distinct(*(prefix + key for key in ("depth", "depth-last", "red", "dense", "plain", "disabled", "unlit-off")))
    distinct("alpha-height", "alpha-height-negative", "height-rig-90", "alpha-red")
    distinct("solid-red", "solid-no-sky", "solid-half-sky", "solid-half-bg")
    distinct("alpha-zero", "tiny-0.00011", "tiny-0.001", "tiny-0.02")
    distinct("range-below", "range-beyond", "range-far", "range-negative")
    distinct("lit", "bright", "alpha-depth", "alpha-emission", "mapped")
    distinct(*(f"curve-{v}" for v in (0.0001, 0.01, 0.1, 0.25, 0.5, 1.0)))
    distinct(*(f"emission-{v}" for v in (0.125, 0.25, 0.5, 0.75, 1, 1.25, 2, 4)))
    for label, _, opaque in fog_cases():
        data = frame(label)
        if opaque and data[3::4] != b"\xff" * 1536:
            raise AssertionError(f"transparent pixel in opaque fog frame {label}")
        if label.startswith("alpha-") and data[3::4] != frame("alpha-off")[3::4]:
            raise AssertionError(f"fog changed coverage in {label}")
    for y in range(32):
        for x in range(48):
            p = 4 * (y * 48 + x)
            covered = 8 <= x < 40 and 8 <= y < 24
            if frame("camera-off")[p:p + 4] != (black if covered else bytes(4)):
                raise AssertionError(f"camera failed to override fog at {x},{y}")
            if frame("alpha-off")[p:p + 4] != (black if covered else bytes((64, 127, 191, 0))):
                raise AssertionError(f"invalid transparent clear or coverage at {x},{y}")
