"""Clearcoat highlights and the underlying material under direct lights."""
if __package__:
    from .diffuse_cases import scene
    from .primitive_cases import packed
else:
    from diffuse_cases import scene
    from primitive_cases import packed


def plans():
    coat = "clearcoat_enabled = true"
    black = "albedo_color = Color(0,0,0,1)"
    color = "albedo_color = Color(0.25,0.5,0.75,1)"
    texture = 'clearcoat_texture = ExtResource("c")'
    mapped = 'normal_enabled = true\nnormal_texture = ExtResource("n")'
    detail = 'detail_enabled = true\ndetail_normal = ExtResource("n")'
    shifted = 'uv1_scale = Vector3(-2,1.5,1)\nuv1_offset = Vector3(1.25,-0.25,0)'
    packed = 'orm_texture = ExtResource("c")\nao_enabled = true\nao_light_affect = 1'
    off = "light_specular = 0\n"
    glow = 'emission_enabled = true\nemission = Color(0.25,0.25,0.25,1)'

    def highlight(*fields, angle=0, **options):
        return scene(coat, black, *fields, angle=angle, **options)

    yield "dark", scene(black, angle=0)
    yield "disabled", scene(black, texture, "clearcoat = 1", angle=0)
    yield "default", highlight()
    yield "null", highlight(texture, "clearcoat_texture = null")
    yield "rear", highlight(angle=180)
    yield "no-light", highlight(kind=None)
    yield "no-gain", highlight(extra=off)
    yield "unlit", highlight("shading_mode = 0")
    yield "no-base", highlight("roughness = 0", spec=0)
    yield "metal", highlight("metallic = 1")
    yield "orm", highlight(packed=True)
    yield "normals", highlight(mapped)
    yield "detail", highlight(detail)
    yield "combined", highlight(mapped, detail)
    yield "mask", highlight(texture)
    yield "rg", highlight('clearcoat_texture = ExtResource("n")')
    yield "ignore-ba", highlight('clearcoat_texture = ExtResource("o")')
    yield "grid", highlight('clearcoat_texture = ExtResource("grid")')
    yield "grid-center", highlight('clearcoat_texture = ExtResource("grid")', "uv1_offset = Vector3(-0.25,0,0)")
    yield "shared", highlight(texture, 'albedo_texture = ExtResource("c")')
    yield "masked-depth", highlight(texture, "clearcoat = 0.5\nclearcoat_roughness = 0.75")
    yield "mask-packed", highlight(texture, packed, packed=True)
    for strength in (0, 0.125, 0.25, 0.5, 0.75, 1):
        yield f"strength-{strength}", highlight(f"clearcoat = {strength}")
        yield f"base-{strength}", scene(coat, color, f"clearcoat = {strength}", angle=0, extra=off)
    for rough in (0, 0.01, 0.1, 0.25, 0.5, 0.75, 1):
        yield f"rough-{rough}", highlight(f"clearcoat_roughness = {rough}")
    for filt in range(4):
        yield f"repeat-{filt}", highlight(texture, shifted, filt=filt)
        yield f"clamp-{filt}", highlight(texture, shifted, "texture_repeat = false", filt=filt)
    for angle in (-35, -10, 10, 35, 65, 90, 110):
        yield f"angle-{angle}", highlight(angle=angle)
    for mode in range(4):
        yield f"diffuse-{mode}", scene(coat, color, angle=40, diffuse=mode)
    for spec in (0, 1, 2):
        for metal in (0, 0.5, 1):
            yield f"spec-{spec}-{metal}", scene(coat, "roughness = 0.45", f"metallic = {metal}",
                                                  "clearcoat = 0.625", angle=25, spec=spec)
    for spec in (0.1, 0.5, 1):
        yield f"dielectric-{spec}", highlight("roughness = 0.5", f"metallic_specular = {spec}", spec=0)
    yield "packed", scene(coat, color, packed, texture, mapped, detail, angle=25, spec=0, packed=True)
    yield "rim", scene(coat, "rim_enabled = true", angle=0)
    yield "back", scene(coat, "backlight_enabled = true\nbacklight = Color(1,1,1,1)")
    yield "all", scene(coat, texture, color, "rim_enabled = true\nbacklight_enabled = true", mapped, detail,
                       'backlight_texture = ExtResource("c")', glow, angle=15)
    yield "glow", highlight(glow)
    yield "red", highlight(extra="light_color = Color(1,0,0,1)\n")
    yield "negative", highlight(glow, extra="light_negative = true\n")
    yield "dim", highlight(energy=0.001)
    yield "bright", highlight(energy=4)
    yield "gain", highlight(extra="light_specular = 0.5\n")
    yield "tinted", scene(coat, color, "roughness = 0.65\nmetallic = 0.75", angle=20, spec=0)
    yield "tinted-base", scene(color, "roughness = 0.65\nmetallic = 0.75", angle=20, spec=0)
    yield "tinted-mask", scene(coat, color, "roughness = 0.65\nmetallic = 0.75", texture, angle=20, spec=0)
    yield "coat-off", scene(color, coat, "clearcoat = 0\nroughness = 0.65\nmetallic = 0.75", angle=20, spec=0)
    yield "pitch", highlight(angle=35, perspective=True)
    yield "twice", highlight(energy=0.125, extra="""
[node name="Other" type="DirectionalLight3D" parent="."]
light_energy = 0.125
""")
    for shape in ("SphereMesh", "BoxMesh"):
        yield shape, scene(coat, angle=30, shape=shape)
    yield "perspective", highlight(perspective=True)
    for kind in ("OmniLight3D", "SpotLight3D"):
        for gain in (0, 0.5, 1):
            yield f"{kind}-{gain}", highlight(kind=kind, extra=f"light_specular = {gain}\n").replace(
                "position = Vector3(0,0,-2)", "position = Vector3(0,0,2)")


def add_clearcoat(work, corpus):
    for label, source in plans():
        name = "coat-" + label
        (work / "primitive" / f"{name}.tscn").write_text(source)
        corpus[name] = packed(name + ".tscn")


def validate_clearcoat(frames):
    def frame(label):
        return frames["coat-" + label]

    def same(first, *others):
        for label in others:
            if frame(first) != frame(label):
                raise AssertionError(f"clearcoat mismatch between {first} and {label}")

    def distinct(*labels):
        if len({frame(label) for label in labels}) != len(labels):
            raise AssertionError(f"missing clearcoat variation in {labels}")

    same("dark", "disabled", "rear", "no-light", "no-gain", "unlit", "strength-0", "grid",
         "angle-65", "angle-90", "angle-110", "OmniLight3D-0", "SpotLight3D-0")
    same("default", "null", "no-base", "metal", "orm", "normals", "strength-1", "rough-0.5",
         "dielectric-0.1", "dielectric-0.5", "twice")
    same("gain", "strength-0.5")
    same("tinted-base", "coat-off")
    same("detail", "combined")
    same("mask", "shared")
    same("rg", "ignore-ba")
    same("spec-1-1", "spec-2-1")
    for mode in ("repeat", "clamp"):
        for i in (0, 1):
            same(f"{mode}-{i}", f"{mode}-{i + 2}")
    distinct("mask", "masked-depth", "mask-packed", "repeat-0", "repeat-1", "clamp-0", "clamp-1")
    distinct("dark", "default", "dim", "bright", "glow", "negative", "packed", "all")
    distinct("tinted", "tinted-mask", "tinted-base")
    distinct("base-0", "base-1")
    distinct(*(f"rough-{v}" for v in (0, 0.01, 0.1, 0.25, 0.5, 0.75, 1)))
    distinct(*(f"spec-{v}-0.5" for v in (0, 1, 2)))
    distinct(*(f"angle-{v}" for v in (-35, -10, 10, 35)), "perspective", "pitch")
    if frame("dark") != bytes((0, 0, 0, 255)) * 1536:
        raise AssertionError("expected black opaque surface")
    for kind in ("OmniLight3D", "SpotLight3D"):
        distinct("dark", f"{kind}-0.5", f"{kind}-1")
    center = (16 * 48 + 24) * 4
    levels = [frame(f"strength-{v}")[center] for v in (0, 0.125, 0.25, 0.5, 0.75, 1)]
    if levels != sorted(set(levels)) or levels[-1] < 240:
        raise AssertionError("incorrect clearcoat strength response")
    for p in range(0, 6144, 4):
        x = p // 4 % 48
        # Shifting the red stripe over the highlight selects a mirror
        # coat (green zero). Other stripes have zero strength.
        expected = frame("rough-0" if 12 <= x < 28 else "dark")
        if frame("grid-center")[p:p + 4] != expected[p:p + 4]:
            raise AssertionError("incorrect clearcoat RG or UV1")
        if x < 12 and (frame("mask")[p] != 0 or frame("tinted-mask")[p:p + 4] != frame("tinted-base")[p:p + 4]):
            raise AssertionError("zero red changed the base")
        if frame("red")[p:p + 4] != bytes((frame("default")[p], 0, 0, 255)):
            raise AssertionError("incorrect clearcoat light color")
    for key, data in frames.items():
        if not key.startswith("coat-"):
            continue
        if key in {"coat-SphereMesh", "coat-BoxMesh", "coat-perspective", "coat-pitch"}:
            if set(data[3::4]) != {0, 255} or len(set(data[::4])) < 3:
                raise AssertionError(f"missing shaded silhouette in {key}")
        elif data[3::4] != b"\xff" * 1536:
            raise AssertionError(f"incorrect coverage in {key}")


# Pairs of (pixel, wide channel) bounds for Iris Xe and GeForce.
LIMITS = {
    **dict.fromkeys(("default", "null", "no-base", "metal", "orm", "normals", "strength-1", "rough-0.5",
                     "dielectric-0.1", "dielectric-0.5", "twice"), ((30, 48), (22, 0))),
    **dict.fromkeys(("detail", "combined"), ((28, 30), (25, 0))),
    **dict.fromkeys(("mask", "shared"), ((13, 6), (29, 39))),
    **dict.fromkeys(("rg", "ignore-ba"), ((20, 15), (16, 18))),
    **dict.fromkeys(("grid-center", "rough-0"), ((8, 18), (2, 0))),
    "masked-depth": ((9, 18), (12, 12)), "mask-packed": ((7, 6), (14, 12)),
    "strength-0.125": ((8, 0), (14, 42)), "strength-0.25": ((10, 12), (13, 36)),
    **dict.fromkeys(("strength-0.5", "gain"), ((50, 60), (60, 108))),
    "strength-0.75": ((10, 0), (52, 72)), "rough-0.1": ((14, 0), (9, 0)), "rough-0.25": ((8, 0), (41, 0)),
    "rough-0.75": ((40, 48), (33, 36)), "rough-1": ((24, 0), (40, 60)),
    **dict.fromkeys(("repeat-0", "repeat-2"), ((13, 15), (15, 27))),
    **dict.fromkeys(("clamp-0", "clamp-2"), ((8, 6), (11, 24))),
    **dict.fromkeys(("repeat-1", "repeat-3"), ((13, 18), (11, 21))),
    **dict.fromkeys(("clamp-1", "clamp-3"), ((8, 3), (8, 12))),
    **dict.fromkeys(("angle--35", "angle-35"), ((6, 12), (8, 21))),
    "angle--10": ((48, 36), (70, 66)), "angle-10": ((43, 36), (61, 66)), "diffuse-0": ((6, 2), (2, 0)),
    "diffuse-1": ((4, 0), (6, 0)), "diffuse-2": ((8, 4), (12, 6)), "diffuse-3": ((4, 0), (8, 4)),
    "spec-0-0": ((14, 0), (13, 0)), "spec-0-0.5": ((92, 0), (84, 0)), "spec-0-1": ((120, 6), (132, 0)),
    "spec-1-0": ((5, 0), (3, 0)), "spec-1-0.5": ((8, 0), (10, 0)),
    **dict.fromkeys(("spec-1-1", "spec-2-1"), ((19, 24), (15, 12))),
    "spec-2-0": ((12, 0), (9, 0)), "spec-2-0.5": ((5, 0), (17, 0)), "dielectric-1": ((53, 72), (81, 132)),
    "packed": ((10, 6), (10, 3)), "all": ((82, 0), (1, 0)), "glow": ((14, 0), (43, 48)),
    "red": ((30, 16), (22, 0)), "negative": ((4, 0), (16, 48)), "bright": ((72, 24), (148, 60)),
    "tinted": ((147, 14), (165, 20)),
    **dict.fromkeys(("tinted-base", "coat-off"), ((116, 18), (162, 34))),
    "tinted-mask": ((133, 20), (149, 19)), "pitch": ((0, 0), (4, 0)), "SphereMesh": ((10, 0), (7, 0)),
    "perspective": ((20, 48), (20, 24)), "OmniLight3D-1": ((8, 24), (16, 24)),
    "SpotLight3D-0.5": ((4, 12), (14, 24)), "SpotLight3D-1": ((9, 24), (0, 0)),
}


def compare_clearcoat(label, ref, got, iris):
    # For each device bound changed pixels and, separately, channels
    # crossing more than one sRGB code. Require adjacent output levels.
    pixels, wide = LIMITS.get(label, ((0, 0), (0, 0)))[0 if iris else 1]
    low = (0, 6, 13, 18, 22, 25, 28, 31, 34 if iris else 33, 36, 38, 40, 42, 44, 46,
           48, 49, 51, 53, 54, 56, 57, 58, 60, 61, 62, 64, 65, 66, 67, 68, 70)
    adjacent = set(zip(low, low[1:]))
    # Black and clipping transitions have their own directed channel caps.
    if iris:
        edges = {"repeat-1": {(0, 6): 3, (6, 0): 3}, "repeat-3": {(0, 6): 3, (6, 0): 3},
                 "spec-0-1": {(254, 255): 6}, "all": {(254, 255): 1}, "tinted": {(255, 254): 2}}
    else:
        edges = {"rg": {(6, 0): 3}, "ignore-ba": {(6, 0): 3}, "masked-depth": {(6, 0): 6},
                 "strength-0.5": {(6, 0): 24}, "gain": {(6, 0): 24}, "angle--35": {(6, 0): 6},
                 "angle-35": {(6, 0): 6}, "spec-0-1": {(254, 255): 12}, "all": {(255, 254): 1}}
    budget = edges.get(label, {})
    gray = not label.startswith("diffuse-") and label not in {
        "all", "red", "tinted", "tinted-base", "tinted-mask", "coat-off"}
    count = 0
    for p in range(0, len(ref), 4):
        a, b = ref[p:p + 4], got[p:p + 4]
        if a == b:
            continue
        count += 1
        valid = count <= pixels and a[3] == b[3] == 255
        if gray:
            valid &= a[0] == a[1] == a[2] and b[0] == b[1] == b[2]
        elif label == "red":
            valid &= a[1] == a[2] == b[1] == b[2] == 0
        for x, y in zip(a[:3], b[:3]):
            if x == y:
                continue
            lo, hi = min(x, y), max(x, y)
            valid &= (lo, hi) in adjacent if lo < 70 else hi - lo == 1
            if hi - lo > 1:
                wide -= 1
                valid &= wide >= 0
            if lo == 0 or hi == 255:
                budget[x, y] = budget.get((x, y), 0) - 1
                valid &= budget[x, y] >= 0
        if not valid:
            y, x = divmod(p // 4, 48)
            raise AssertionError(f"coat-{label} ({x},{y}) Godot={tuple(a)} Honk={tuple(b)}, pixel {count}/{pixels}")
    return count
