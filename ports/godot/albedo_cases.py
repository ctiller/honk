"""Generate the same PNG inputs and packed materials for both renderers."""
import struct
import zlib

if __package__:
    from .primitive_cases import packed
else:
    from primitive_cases import packed


def write_images(work):
    def chunk(tag, data):
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data))

    def image(name, width, height, pixel):
        rows = b"".join(b"\0" + bytes(v for x in range(width) for v in pixel(x, y)) for y in range(height))
        (work / f"{name}.png").write_bytes(
            b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b""))

    image("grid", 3, 2, lambda x, y: (255 * (x == 0), 255 * (x == 1), 255 * y, 127 if x == 0 else 255))
    image("tones", 4, 2, lambda x, y: (64 * x, 64 + 64 * y, 255 - 32 * (x + y), 255))
    image("knee", 1, 1, lambda x, y: (9, 10, 11, 255))
    image("transfer", 16, 16, lambda x, y: (x + 16 * y,) * 3 + (255,))
    image("channels", 4, 2, lambda x, y: (64 * x, 32 + 128 * y + 24 * x, 255 - 32 * (x + 3 * y), 255 - 64 * x))
    slopes = [(128, 128), (255, 128), (128, 255), (255, 255), (64, 96), (0, 128), (128, 0), (176, 208)]
    image("slopes", 4, 2, lambda x, y: (*slopes[4 * y + x], 255, 255))
    image("other", 4, 2, lambda x, y: (*slopes[4 * y + x], 37 * x, 64 + 64 * y))


def add_albedo(work, corpus):
    def add(label, fields="", image="grid", filt="texture_filter = 0", kind="QuadMesh", extra=""):
        name = "albedo-" + label
        mesh = "size = Vector2(3, 2)" if kind == "QuadMesh" else ""
        pose = "" if kind == "QuadMesh" else "rotation_degrees = Vector3(29, 13, -7)"
        lens = "projection = 1\nsize = 2" if kind == "QuadMesh" else "fov = 55"
        scene = f"""[gd_scene format=3]
[ext_resource type="Texture2D" path="res://{image}.png" id="art"]

[sub_resource type="StandardMaterial3D" id="mat"]
shading_mode = 0
albedo_texture = ExtResource("art")
{filt}
{fields}

[sub_resource type="{kind}" id="shape"]
material = SubResource("mat")
{mesh}

[node name="Model" type="MeshInstance3D"]
mesh = SubResource("shape")
{pose}

[node name="View" type="Camera3D" parent="."]
top_level = true
position = Vector3(0, 0, 3)
{lens}
{extra}
"""
        (work / "primitive" / f"{name}.tscn").write_text(scene)
        corpus[name] = packed(name + ".tscn")

    shift = "uv1_scale = Vector3(-2, 1.5, 7)\nuv1_offset = Vector3(1.25, -0.25, 1)"
    tint = "albedo_color = Color(0.25, 0.5, 1, 0.25)"
    add("grid")
    add("mip-nearest", filt="texture_filter = 2")
    add("clear", "albedo_texture = null")
    add("tones", image="tones")
    add("tint", tint)
    add("tones-tint", tint, "tones")
    add("repeat", shift)
    add("clamp", shift + "\ntexture_repeat = false")
    add("linear", filt="texture_filter = 1")
    add("default", filt="")
    add("linear-clamp", shift + "\ntexture_repeat = false", filt="texture_filter = 1")
    add("linear-tint", tint, filt="texture_filter = 1")
    for kind in ("BoxMesh", "PlaneMesh", "SphereMesh", "CapsuleMesh", "CylinderMesh"):
        add(kind, kind=kind)

    # A solid first draw moves the transfer table away from offset zero.
    # Use two images and reuse the first through an external material.
    dest = work / "primitive"
    (dest / "shared.tres").write_text("""[gd_resource type="StandardMaterial3D" format=3]
[ext_resource type="Texture2D" path="res://grid.png" id="grid"]
[resource]
shading_mode = 0
albedo_texture = ExtResource("grid")
texture_filter = 0
""")
    scene = """[gd_scene format=3]
[ext_resource type="Material" path="res://primitive/shared.tres" id="grid"]
[ext_resource type="Texture2D" path="res://tones.png" id="tones"]
[sub_resource type="StandardMaterial3D" id="white"]
shading_mode = 0
[sub_resource type="StandardMaterial3D" id="second"]
shading_mode = 0
albedo_texture = ExtResource("tones")
texture_filter = 0
[sub_resource type="QuadMesh" id="quad"]
size = Vector2(0.75, 2)
material = ExtResource("grid")
[node name="Root" type="Node3D"]
[node name="Camera" type="Camera3D" parent="."]
position = Vector3(0, 0, 3)
projection = 1
size = 2
"""
    for i in range(4):
        scene += f'[node name="Part{i}" type="MeshInstance3D" parent="."]\n'
        scene += f'position = Vector3({(i - 1.5) * 0.75}, 0, 0)\nmesh = SubResource("quad")\n'
        if i != 1:
            scene += 'surface_material_override/0 = SubResource("second")\n'
        if i == 0:
            scene += 'material_override = SubResource("white")\n'
        elif i == 3:
            scene += 'material_override = ExtResource("grid")\n'
    (dest / "albedo-shared.tscn").write_text(scene)
    corpus["albedo-shared"] = packed("albedo-shared.tscn")
    add("linear-tones", image="tones", filt="texture_filter = 1")
