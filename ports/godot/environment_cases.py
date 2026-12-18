"""Godot mobile background and ambient light under camera and world environments."""
if __package__:
    from .diffuse_cases import scene
    from .primitive_cases import packed
else:
    from diffuse_cases import scene
    from primitive_cases import packed


MOVE = ("first", "Group")
RESET = ("unset", "Group/Second")
EDITS = {
    "move": [MOVE],
    "empty-move": [MOVE, ("unset", "Empty")],
    "same": [MOVE, ("assign", "Group/Second", "Other")],
    "equal-resource": [MOVE, ("assign", "Group/Second", "Other")],
    "refresh": [MOVE, RESET, ("assign", "Group/Second", "Other")],
    "unset": [MOVE, ("unset", "World")],
    "detach": [MOVE, ("detach", "Other")],
    "remove": [MOVE, ("detach", "Group")],
    "switch": [("unset", "World")],
    "hide-worlds": [("detach", "Group"), ("detach", "Other"), ("unset", "World")],
}


def plans():
    custom = "background_mode = 1\nbackground_color = Color(0.25,0.5,0.75,1)"
    ambient = "ambient_light_source = 2\nambient_light_color = Color(0.75,0.5,0.25,1)"
    gray = "ambient_light_source = 2\nambient_light_color = Color(0.5,0.5,0.5,1)"
    white = "ambient_light_source = 2\nambient_light_color = Color(1,1,1,1)"
    disabled = "disable_ambient_light = true"
    ao = 'ao_enabled = true\nao_texture = ExtResource("c")'
    glow = 'emission_enabled = true\nemission = Color(0.25,0.25,0.25,1)'
    mask = 'albedo_texture = ExtResource("grid")'
    normal = 'normal_enabled = true\nnormal_texture = ExtResource("n")'
    coat = "clearcoat_enabled = true"
    world = '[node name="World" type="WorldEnvironment" parent="."]\nenvironment = SubResource("env")\n'
    other = '[sub_resource type="Environment" id="alt"]\n' + ambient + "\n"

    def stage(env=custom, *fields, camera="", lamp=False, full=False, **options):
        resource = f'[sub_resource type="Environment" id="env"]\n{env}\n' if env is not None else ""
        source = scene(*fields, angle=0, kind="DirectionalLight3D" if lamp else None, **options)
        source = source.replace('[sub_resource type=', other + resource + '[sub_resource type=', 1)
        if not full:
            source = source.replace("size = Vector2(3,2)", "size = Vector2(2,1)")
        return source.replace("projection = 1", camera + "\nprojection = 1") + (world if env is not None else "")

    for opaque in (False, True):
        prefix = "solid-" if opaque else "alpha-"
        for label, env in (
                ("absent", None), ("empty", ""), ("default", "background_color = Color(1,0,0,1)"),
                ("color", custom), ("alpha", custom.replace("0.75,1", "0.75,0.25")),
                ("off", custom + "\nambient_light_source = 1"), ("ambient", ambient),
                ("independent", custom + "\n" + ambient), ("black", "background_mode = 1"),
                ("explicit", custom + "\nambient_light_source = 0\nambient_light_energy = 0"),
                ("sky-mix", ambient + "\nambient_light_sky_contribution = 0\nreflected_light_source = 1")):
            yield prefix + label, stage(env), opaque
        for multiplier in (0, 0.125, 0.5, 1, 1.5, 2, 4, 16):
            gain = f"\nbackground_energy_multiplier = {multiplier}"
            yield prefix + f"bg-{multiplier}", stage(custom + gain), opaque
            yield prefix + f"separate-{multiplier}", stage(custom + gain + "\n" + ambient), opaque
        for label, ref in (("override", 'SubResource("alt")'), ("null", "null"), ("external", 'ExtResource("sky")')):
            source = stage(camera="environment = " + ref)
            if label == "external":
                source = source.replace('[sub_resource type=', '[ext_resource type="Environment" path="res://flat.tres" id="sky"]\n[sub_resource type=', 1)
            yield prefix + label, source, opaque
        yield prefix + "camera", stage(None, camera='environment = SubResource("alt")'), opaque
        yield prefix + "world-null", stage().replace('environment = SubResource("env")', 'environment = null'), opaque
        yield prefix + "empty-world", stage().replace(world, '[node name="Empty" type="WorldEnvironment" parent="."]\n' + world), opaque
        yield prefix + "first", stage() + world.replace('"World"', '"Second"').replace('"env"', '"alt"'), opaque
        yield prefix + "hidden", stage().replace('mesh = SubResource("mesh")', 'visible = false\nmesh = SubResource("mesh")'), opaque
    for energy in (0, 0.01, 0.125, 0.25, 0.5, 0.75, 1, 1.5, 2, 4, 16):
        yield f"energy-{energy}", stage(ambient + f"\nambient_light_energy = {energy}"), False
    for metal in (0, 0.125, 0.25, 0.5, 0.75, 1):
        yield f"metal-{metal}", stage(ambient, f"metallic = {metal}"), False
    for amount in (0, 0.5, 1):
        for lamp in (False, True):
            yield f"ao-{amount}-{lamp}", stage(white, ao, f"ao_light_affect = {amount}", lamp=lamp, full=True), False
    for i in range(5):
        yield f"channel-{i}", stage(gray, ao, f"ao_texture_channel = {i}", full=True), False
    for mode in range(4):
        yield f"coat-{mode}", stage(gray, coat, diffuse=mode), False
        yield f"direct-{mode}", stage(gray, lamp=True, diffuse=mode), False
    for label, fields in (
            ("opt-out", (disabled,)), ("emission", (glow,)), ("emission-only", (glow, disabled)),
            ("normals", (normal,)), ("coat-normal", (coat, normal)), ("mask", (mask,)),
            ("detail", ('detail_enabled = true\ndetail_albedo = ExtResource("c")',)),
            ("vertex", ("vertex_color_use_as_albedo = true",)), ("unshaded", ("shading_mode = 0",)),
            ("tint", ("albedo_color = Color(0.25,0.5,1,1)",)), ("zero", ("albedo_color = Color(0,0,0,1)",))):
        yield label, stage(gray, *fields), False
    yield "opt-out-direct", stage(gray, disabled, lamp=True), False
    yield "direct-only", stage(None, lamp=True), False
    yield "orm", stage(white, 'ao_enabled = true\norm_texture = ExtResource("c")', packed=True, full=True), False
    yield "orm-off", stage(white, 'orm_texture = ExtResource("c")', packed=True, full=True), False
    yield "orm-default", stage(white, packed=True), False
    secondary = stage(white, ao, "ao_on_uv2 = true", full=True)
    yield "ao-missing", secondary, False
    yield "ao-uv2", secondary.replace('material = SubResource', 'add_uv2 = true\nuv2_padding = 8\nmaterial = SubResource'), False
    yield "sphere", stage(gray, coat, shape="SphereMesh"), False
    yield "gloss", stage(gray, coat, "roughness = 0.5", lamp=True, spec=0), False
    yield "packed-off", stage(white, disabled, 'orm_texture = ExtResource("c")', packed=True), False
    yield "empty-override", stage(camera='environment = SubResource("alt")').replace(ambient, ""), False
    yield "world-reset", stage() + "environment = null\n", False
    yield "no-environment", stage(camera='environment = SubResource("alt")\nenvironment = null'), True
    for gain in (0, 0.25, 0.75, 1, 1.5, 2, 4):
        yield f"clear-{gain}", stage(f"background_energy_multiplier = {gain}"), True
    for value in (0.01, 0.05, 0.1, 0.125, 0.2, 0.3, 0.4, 0.45, 0.55, 0.6, 0.625, 0.7, 0.8, 0.9, 1):
        yield f"gray-{value}", stage(f"background_mode = 1\nbackground_color = Color({value},{value},{value},1)"), False
    rig = stage().replace('[node name="View"', '[node name="Main"')
    rig += """
[node name="Rig" type="Node3D" parent="."]
[node name="View" type="Camera3D" parent="Rig"]
position = Vector3(0,0,3)
projection = 1
size = 2
environment = SubResource("alt")
"""
    yield "rig", rig, False
    yield "select", rig, False
    yield "no-camera", rig, False
    yield "no-camera-solid", rig, True
    group = stage() + """
[node name="Group" type="Node3D" parent="."]
[node name="Second" type="WorldEnvironment" parent="Group"]
environment = SubResource("alt")
[node name="Other" type="WorldEnvironment" parent="."]
environment = SubResource("alt")
[node name="Empty" type="WorldEnvironment" parent="."]
"""
    for label in EDITS:
        if label == "equal-resource":
            # A different resource with identical properties still
            # changes registration. The same reference is a no-op.
            duplicate = group.replace(other, other + other.replace('"alt"', '"copy"'))
            yield label, duplicate.replace('parent="."]\nenvironment = SubResource("alt")',
                                           'parent="."]\nenvironment = SubResource("copy")'), False
        else:
            yield label, group, False
    for label, source in (("late-camera", stage()), ("late-move", group)):
        before = source.index('[node name="View"')
        after = source.index('[node name="World"')
        yield label, source[:before] + source[after:], False
    for gain in (1, 0.5, 1.25):
        for i in range(86):
            rgb = ",".join(str(((3 * i + j) % 256) / 255) for j in range(3))
            fields = f"background_mode = 1\nbackground_color = Color({rgb},1)\nbackground_energy_multiplier = {gain}"
            yield f"ramp-{gain}-{i}", stage(fields), True


def add_environment(work, corpus):
    (work / "flat.tres").write_text("""[gd_resource type="Environment" format=3]
[resource]
ambient_light_source = 2
ambient_light_color = Color(0.75,0.5,0.25,1)
""")
    clear = [("camera", 1), ("camera", 0)]
    edits = {"select": [("camera", 1)], "no-camera": clear, "no-camera-solid": clear, **EDITS}
    edits["late-camera"] = [("add-camera",)]
    edits["late-move"] = [MOVE, ("add-camera",)]
    for label, source, opaque in plans():
        path = f"env-{label}.tscn"
        (work / "primitive" / path).write_text(source)
        corpus["env-" + label] = packed(path, edits.get(label, ()), opaque=opaque)


def validate_environment(frames):
    def frame(label):
        return frames["env-" + label]

    def same(first, *others):
        for label in others:
            if frame(first) != frame(label):
                raise AssertionError(f"environment mismatch between {first} and {label}")

    def distinct(*labels):
        if len({frame(label) for label in labels}) != len(labels):
            raise AssertionError(f"missing environment variation in {labels}")

    for prefix in ("alpha-", "solid-"):
        same(prefix + "absent", *(prefix + key for key in ("empty", "default", "world-null")))
        same(prefix + "color", *(prefix + key for key in ("alpha", "explicit", "bg-1", "null", "empty-world", "first")))
        same(prefix + "ambient", *(prefix + key for key in ("sky-mix", "override", "external", "camera")))
        same(prefix + "independent", prefix + "separate-1")
        distinct(prefix + "color", prefix + "off", prefix + "independent", prefix + "ambient")
        distinct(*(prefix + f"bg-{v}" for v in (0, 0.125, 0.5, 1, 1.5, 2, 4, 16)))
        center = 4 * (16 * 48 + 24)
        for v in (0, 0.125, 0.5, 1, 1.5, 2, 4, 16):
            separate = frame(prefix + f"separate-{v}")
            if (separate[:4] != frame(prefix + f"bg-{v}")[:4]
                    or separate[center:center + 4] != frame(prefix + "ambient")[center:center + 4]):
                raise AssertionError("coupled background and ambient energies")
    same("alpha-absent", "alpha-black", "energy-0", "metal-1", "opt-out", "zero", "orm-default", "packed-off",
         "empty-override", "world-reset")
    same("solid-color", "no-environment", "solid-hidden")
    same("solid-absent", "clear-1", "no-camera-solid")
    same("rig", "alpha-color")
    same("select", "alpha-ambient", "energy-1", "metal-0")
    same("alpha-color", "move", "same", "empty-move", "remove", "late-camera", "late-move")
    same("alpha-ambient", "unset", "switch", "refresh", "detach", "equal-resource")
    same("alpha-absent", "hide-worlds")
    ramps = [frame(f"ramp-1-{i}") for i in range(86)]
    if len({c for data in ramps for c in data[:3]}) < 190:
        raise AssertionError("missing mobile clear color variation")
    same("opt-out-direct", "direct-only")
    same("coat-0", "coat-1", "coat-2", "coat-normal")
    same("coat-3", "normals", "vertex")
    same("ao-0-False", "ao-0.5-False", "ao-1-False")
    distinct("direct-only", "direct-1", "direct-2", "normals", "coat-0", "emission", "emission-only", "unshaded")
    distinct("ao-0-True", "ao-0.5-True", "ao-1-True", "ao-0-False", "ao-missing", "ao-uv2", "orm", "orm-off")
    distinct(*(f"channel-{i}" for i in range(5)))
    distinct(*(f"energy-{v}" for v in (0, 0.01, 0.125, 0.25, 0.5, 0.75, 1, 1.5, 2, 4, 16)))
    for value in (0.25, 0.5, 0.75):
        same(f"metal-{value}", f"energy-{1 - value}")
    if frame("no-camera") != bytes(6144) or frame("solid-absent") != bytes((76, 76, 76, 255)) * 1536:
        raise AssertionError("incorrect viewport clear")
    if frame("alpha-hidden") != bytes((64, 127, 191, 0)) * 1536:
        raise AssertionError("missing transparent custom clear")
    for p in range(0, 6144, 4):
        y, x = divmod(p // 4, 48)
        covered = 8 <= x < 40 and 8 <= y < 24
        for key, color in (("alpha-color", (64, 127, 191)), ("alpha-off", (0, 0, 0)),
                           ("alpha-independent", (191, 127, 64))):
            expected = bytes((*color, 255)) if covered else bytes((64, 127, 191, 0))
            if frame(key)[p:p + 4] != expected:
                raise AssertionError(f"incorrect background or lighting at {x},{y} in {key}")
    for label, _, opaque in plans():
        data = frame(label)
        if opaque and data[3::4] != b"\xff" * 1536:
            raise AssertionError(f"transparent pixel on opaque viewport in {label}")
        if label.startswith("alpha-") and label != "alpha-hidden" and data[3::4] != frame("alpha-color")[3::4]:
            raise AssertionError(f"environment changed coverage in {label}")


def compare_environment(label, ref, got, iris):
    # Only the glossy surface with a direct light can differ. Require a
    # single grayscale level on a covered pixel, away from either clamp.
    limit = (38 if iris else 25) if label == "gloss" else 0
    count = 0
    for p in range(0, len(ref), 4):
        a, b = ref[p:p + 4], got[p:p + 4]
        if a == b:
            continue
        count += 1
        if (count > limit or a[3] != 255 or b[3] != 255 or abs(a[0] - b[0]) != 1
                or not (a[0] == a[1] == a[2] and b[0] == b[1] == b[2])
                or min(a[0], b[0]) < 179 or max(a[0], b[0]) > 240):
            y, x = divmod(p // 4, 48)
            raise AssertionError(f"env-{label} ({x},{y}) Godot={tuple(a)} Honk={tuple(b)}, pixel {count}/{limit}")
    return count
