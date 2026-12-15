"""Exercise the numeric and base64 encodings produced by ResourceSaver."""
if __package__:
    from .fingerprint import HERE, run
    from .primitive_cases import packed
else:
    from fingerprint import HERE, run
    from primitive_cases import packed


def add_saved(godot, work, corpus):
    run([godot, "--headless", "--path", work, "--script", HERE / "save_mesh_cases.gd"], work)
    folder = work / "primitive"
    numeric = (folder / "numeric.tres").read_text(encoding="utf-8")
    large = (folder / "large.tres").read_text(encoding="utf-8")
    if 'format=3' not in numeric or 'PackedByteArray("' in numeric or 'format=4' not in large or 'PackedByteArray("' not in large:
        raise AssertionError("missing saved buffer encoding")
    camera = """[node name="Stage" type="Node3D"]
[node name="Eye" type="Camera3D" parent="."]
position = Vector3(0, 0, 3)
projection = 1
size = 2
"""
    mesh = '[node name="Object" type="MeshInstance3D" parent="."]\n'
    external = '[ext_resource type="ArrayMesh" path="numeric.tres" id="m"]\n'
    attach = 'mesh = ExtResource("m")\n'
    blue = """[sub_resource type="StandardMaterial3D" id="b"]
shading_mode = 0
cull_mode = 2
albedo_color = Color(0, 0, 1, 1)
"""
    override = 'surface_material_override/1 = SubResource("b")\n'
    texture = """[ext_resource type="Texture2D" path="res://grid.png" id="image"]
[sub_resource type="StandardMaterial3D" id="tex"]
shading_mode = 0
albedo_texture = ExtResource("image")
texture_filter = 0
"""
    def add(label, text):
        name = "saved-" + label
        (folder / f"{name}.tscn").write_text("[gd_scene format=3]\n" + text, encoding="utf-8")
        corpus[name] = packed(name + ".tscn")

    add("numeric", external + camera + mesh + attach)
    for kind in ("compressed", "hybrid"):
        resource = (folder / f"{kind}.tres").read_text(encoding="utf-8")
        if ('PackedByteArray("' in resource) != (kind == "hybrid"):
            raise AssertionError(f"unexpected encoding for {kind}")
        source = external.replace("numeric", kind)
        add(kind, source + camera + mesh + attach)
        add(kind + "-texture", source + texture + camera + mesh + attach +
            'surface_material_override/3 = SubResource("tex")\n')
    add("large", external.replace("numeric", "large").replace("ArrayMesh", "Mesh") + camera + mesh + attach)
    inline = numeric.split("\n", 1)[1].replace("[resource]", '[sub_resource type="ArrayMesh" id="m"]')
    add("inline", inline + "\n" + camera + mesh + 'mesh = SubResource("m")\n')
    # VariantParser assigns dictionary entries in order. Earlier buffers
    # and metadata must not contribute to the final surface layout.
    repeated = inline
    for key, discarded in (("primitive", 6), ("format", -1), ("vertex_count", -2), ("index_count", 2147483648)):
        repeated = repeated.replace(f'"{key}":', f'"{key}": {discarded}, "{key}":')
    for key in ("vertex_data", "index_data", "attribute_data"):
        repeated = repeated.replace(f'"{key}":', f'"{key}": PackedByteArray(1, 2, 3), "{key}":')
    add("repeated", repeated + "\n" + camera + mesh + 'mesh = SubResource("m")\n')
    add("slot", external + blue + camera + mesh + attach + override)
    add("clear", external + blue + camera + mesh + attach + override + 'surface_material_override/1 = null\n')
    add("replace", external + blue + '[sub_resource type="BoxMesh" id="short"]\n' + camera + mesh +
        attach + override + 'mesh = SubResource("short")\n' + attach)
    add("reset", external + blue + camera + mesh + attach + override + "mesh = null\n" + attach)
    add("texture", external + texture + camera + mesh + attach + 'surface_material_override/3 = SubResource("tex")\n')
    child = '[gd_scene format=3]\n' + external + blue + '[node name="Part" type="MeshInstance3D"]\n' + attach + override
    (folder / "part.tscn").write_text(child)
    shared = '[ext_resource type="PackedScene" path="part.tscn" id="part"]\n' + blue + camera
    for i, fields in enumerate(('surface_material_override/1 = null', '', 'material_override = SubResource("b")')):
        shared += f'[node name="Part{i}" parent="." instance=ExtResource("part")]\n'
        shared += f'position = Vector3(0, {(1 - i) * 0.625}, 0)\nscale = Vector3(1, 0.375, 1)\n{fields}\n'
    add("shared", shared)


def validate_saved(frames):
    base = frames["saved-numeric"]
    slot = frames["saved-slot"]
    if frames["saved-compressed"] != frames["saved-hybrid"] or frames["saved-compressed-texture"] != frames["saved-hybrid-texture"]:
        raise AssertionError("compressed surface sharing or vertex layout changed pixels")
    if frames["saved-compressed"] == frames["saved-compressed-texture"]:
        raise AssertionError("missing compressed texture")
    if any(frames[f"saved-{k}"] != base for k in ("inline", "repeated", "clear", "replace")):
        raise AssertionError("inline geometry or cleared override changed the mesh")
    if slot != frames["saved-reset"] or slot == base or frames["saved-texture"] == base:
        raise AssertionError("missing surface material change")
    for i in range(4):
        start = 4 * (48 * 16 + 6 + 12 * i)
        if not base[start + 3] or (base[start:start+4] != slot[start:start+4]) != (i == 1):
            raise AssertionError(f"unexpected coverage or override on surface {i}")
    for x, expected in ((12, b"\xff\0\0\xff"), (36, b"\0\xff\0\xff")):
        i = 4 * (48 * 16 + x)
        if frames["saved-large"][i:i+4] != expected:
            raise AssertionError("missing high vertex index")
