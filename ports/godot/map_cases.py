"""Compare packed ORM, independent linear channels and their interaction with color maps."""
if __package__:
    from .primitive_cases import packed
else:
    from primitive_cases import packed


def plans():
    ao = "ao_enabled = true\nao_light_affect = 1"
    r = 'roughness_texture = ExtResource("map")'
    m = 'metallic_texture = ExtResource("map")'
    a = 'ao_texture = ExtResource("map")'
    orm = 'orm_texture = ExtResource("map")'
    shift = "uv1_scale = Vector3(-2,1.5,1)\nuv1_offset = Vector3(1.25,-0.25,0)"
    secondary = "ao_on_uv2 = true"
    detail = "detail_uv_layer = 1\nuv2_scale = Vector3(1.5,-1.75,1)\nuv2_offset = Vector3(0.25,0.125,0)"
    emission = 'emission_enabled = true\nemission_texture = ExtResource("map")\nemission_energy_multiplier = 0.25'
    albedo = 'albedo_texture = ExtResource("map")'
    both = f"{m}\nmetallic_texture_channel = 2\nmetallic = 1\n{r}\nroughness_texture_channel = 1\n{a}"
    combined = f"{both}\n{ao}"

    def scene(*properties, packed=False, diffuse=1, specular=2, angle=0, energy=0.5, filt=0, uv2=False, lights=1):
        kind = "ORMMaterial3D" if packed else "StandardMaterial3D"
        fields = "\n".join(properties)
        second = "add_uv2 = true\nuv2_padding = 8" if uv2 else ""
        lamps = "".join(f"""
[node name="Lamp{i}" type="DirectionalLight3D" parent="."]
rotation_degrees = Vector3(0,{angle},0)
light_energy = {energy / lights}
""" for i in range(lights))
        return f"""[gd_scene format=3]
[ext_resource type="Texture2D" path="res://channels.png" id="map"]
[ext_resource type="Texture2D" path="res://grid.png" id="grid"]
[ext_resource type="Texture2D" path="res://tones.png" id="tones"]
[sub_resource type="{kind}" id="mat"]
diffuse_mode = {diffuse}
specular_mode = {specular}
texture_filter = {filt}
{fields}

[sub_resource type="QuadMesh" id="quad"]
material = SubResource("mat")
size = Vector2(3, 2)
{second}
[node name="Root" type="Node3D"]
[node name="Model" type="MeshInstance3D" parent="."]
mesh = SubResource("quad")
[node name="View" type="Camera3D" parent="."]
position = Vector3(0,0,3)
projection = 1
size = 2
{lamps}"""

    yield "white", scene()
    yield "packed-missing", scene(packed=True)
    yield "packed-reset", scene(orm, "orm_texture = null", packed=True)
    yield "packed", scene(orm, packed=True)
    yield "standard", scene(both)
    yield "disabled", scene(a, "ao_light_affect = 1")
    yield "no-affect", scene(a, "ao_enabled = true")
    yield "no-ao", scene(ao)
    yield "unshaded", scene(combined, "shading_mode = 0")
    yield "missing", scene("metallic = 0.5", "metallic_texture = null")
    yield "reset", scene(m, "metallic = 0.5", "metallic_texture = null")
    yield "default-ao", scene(a, ao)
    yield "default-metallic", scene(m, "metallic = 0.75")
    yield "default-roughness", scene(r, diffuse=2, angle=60)
    for channel in range(5):
        for filt in (0, 1):
            yield f"metal-{channel}-{filt}", scene(m, "metallic = 0.75", f"metallic_texture_channel = {channel}", filt=filt)
            yield f"rough-{channel}-{filt}", scene(r, f"roughness_texture_channel = {channel}", diffuse=2, angle=60, filt=filt)
            yield f"ao-{channel}-{filt}", scene(a, ao, f"ao_texture_channel = {channel}", filt=filt)
    for filt in range(4):
        for tag, extra in [("base", ""), ("color", albedo), ("emit", emission), ("repeat", shift),
                           ("clamp", shift + "\ntexture_repeat = false"), ("all", emission + "\n" + albedo)]:
            yield f"packed-{tag}-{filt}", scene(orm, ao, extra, packed=True, filt=filt)
            yield f"standard-{tag}-{filt}", scene(combined, extra, filt=filt)
    yield "separate", scene(combined, 'roughness_texture = ExtResource("grid")', 'ao_texture = ExtResource("tones")', diffuse=2, angle=60)
    yield "ao-shift", scene(a, ao, shift)
    yield "ao-secondary", scene(a, ao, secondary, uv2=True)
    yield "ao-secondary-shift", scene(a, ao, secondary, shift, uv2=True)
    yield "ao-transform", scene(a, ao, secondary, detail, uv2=True)
    yield "ao-absent", scene(a, ao, secondary)
    yield "ao-and-emission", scene(a, ao, secondary, detail, emission, "emission_on_uv2 = true", uv2=True)
    yield "packed-secondary", scene(orm, ao, secondary, detail, packed=True, uv2=True)
    yield "packed-ignore", scene(orm, ao, "roughness = 0.2\nmetallic = 0.1\nmetallic_specular = 0", packed=True)
    yield "partial", scene(a, ao, "ao_light_affect = 0.5")
    yield "eight", scene(combined, lights=8)
    yield "none", scene(combined, lights=0)
    yield "emit-only", scene(combined, emission, lights=0)
    yield "emit-reference", scene(emission, lights=0)
    for specular in (0, 1, 2):
        yield f"rough-spec-{specular}", scene(r, "roughness = 0.75", angle=45, specular=specular)
        yield f"ao-spec-{specular}", scene(a, ao, angle=30, specular=specular)
        yield f"packed-spec-{specular}", scene(orm, ao, angle=30, specular=specular, packed=True)
        yield f"standard-spec-{specular}", scene(combined, angle=30, specular=specular)


def add_maps(work, corpus):
    for label, source in plans():
        name = "maps-" + label
        (work / "primitive" / f"{name}.tscn").write_text(source)
        corpus[name] = packed(name + ".tscn")
        if label == "packed-base-0":
            head, rest = source.split('[sub_resource type="ORMMaterial3D" id="mat"]')
            fields, mesh = rest.split('[sub_resource type="QuadMesh"')
            resource = head.replace("[gd_scene", '[gd_resource type="ORMMaterial3D"') + "[resource]" + fields
            (work / "primitive" / "packed.tres").write_text(resource)
            for hint in ("ORMMaterial3D", "BaseMaterial3D", "Material"):
                name = "maps-external-" + hint
                scene = f"""[gd_scene format=3]
[ext_resource type="{hint}" path="res://primitive/packed.tres" id="mat"]
[sub_resource type="QuadMesh"{mesh}"""
                (work / "primitive" / f"{name}.tscn").write_text(scene.replace('SubResource("mat")', 'ExtResource("mat")'))
                corpus[name] = packed(name + ".tscn")


def validate_maps(frames):
    def frame(label):
        return frames["maps-" + label]

    def same(*labels):
        if len({frame(k) for k in labels}) != 1:
            raise AssertionError(f"expected equivalent material maps in {labels}")

    def distinct(*labels):
        if len({frame(k) for k in labels}) != len(labels):
            raise AssertionError(f"missing material map variation in {labels}")

    def varies_in_cell(data):
        # Each texel covers a 12 by 16 pixel cell. Filtering moves edges
        # even when the final quantized palette stays the same.
        red = data[::4]
        return any(red[48 * y + x] != red[48 * (y - y % 16) + x - x % 12]
                   for y in range(32) for x in range(48))

    if frame("none") != bytes((0, 0, 0, 255)) * (48 * 32) or frame("unshaded") != b"\xff" * (48 * 32 * 4):
        raise AssertionError("unexpected direct lighting without lights or shading")
    same("white", "disabled", "no-affect", "no-ao")
    same("none", "packed-missing", "packed-reset", "ao-absent")
    same("missing", "reset")
    same("emit-only", "emit-reference")
    same("packed", "standard")
    same("packed-base-0", "eight", "packed-secondary", "packed-ignore",
         "external-ORMMaterial3D", "external-BaseMaterial3D", "external-Material")
    same("ao-secondary", "ao-secondary-shift")
    distinct("none", "default-ao", "ao-shift", "ao-secondary", "ao-transform", "ao-and-emission", "partial", "white")
    distinct("separate", "packed", "packed-base-0", "packed-base-1")
    for field, label in (("metallic", "metal"), ("roughness", "rough"), ("ao", "ao")):
        same(f"default-{field}", f"{label}-0-0")
        distinct(*(f"{label}-{channel}-{filt}" for channel in range(5) for filt in (0, 1)))
        for channel in range(5):
            nearby = frame(f"{label}-{channel}-0")
            blended = frame(f"{label}-{channel}-1")
            if len(set(nearby[::4])) < 4 or varies_in_cell(nearby) or not varies_in_cell(blended):
                raise AssertionError(f"missing filtered variation for {label} channel {channel}")
    for filt in (0, 1):
        tags = ("base", "color", "emit", "repeat", "clamp", "all")
        distinct(*(f"packed-{tag}-{filt}" for tag in tags))
        for tag in tags:
            same(*(f"{kind}-{tag}-{mode}" for kind in ("packed", "standard") for mode in (filt, filt + 2)))
    for specular in range(3):
        same(f"packed-spec-{specular}", f"standard-spec-{specular}")
    distinct(*(f"rough-spec-{specular}" for specular in range(3)))
