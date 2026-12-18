"""CanvasItem ownership, global transforms and rendering across non-canvas nodes."""
import struct


def plans():
    header = """[gd_scene format=3]
[sub_resource type="Environment" id="green"]
ambient_light_source = 2
ambient_light_color = Color(0,1,0,1)
[node name="Root" type="Node2D"]
position = Vector2(130,0)
modulate = Color(0,1,0,1)
texture_repeat = 2
"""
    square = """
[node name="Child" type="Node2D" parent="Bridge"]
position = Vector2(7,5)
[node name="Square" type="ColorRect" parent="Bridge/Child"]
offset_right = 4.0
offset_bottom = 3.0
color = Color(1,1,1,1)
"""
    edits = [("wait", 2, 0, 0), ("visible", 0, 0, 0), ("wait", 3, 0, 0),
             ("position", 0, 2, 1), ("visible", 0, 1, 0),
             ("reparent", 2, 0, 0), ("reparent", 2, 1, 0),
             ("reparent", 2, 0, 1), ("reparent", 2, 1, 1),
             ("remove", 2, 0, 0), ("add", 2, 1, 0)]
    for kind in ("WorldEnvironment", "Node3D", "MeshInstance3D", "Camera3D", "DirectionalLight3D",
                 "OmniLight3D", "SpotLight3D", "Node"):
        node = f'[node name="Bridge" type="{kind}" parent="."]\n'
        if kind == "WorldEnvironment":
            node += 'environment = SubResource("green")\n'
        elif kind != "Node":
            node += "position = Vector3(10,-20,30)\nvisible = false\n"
        yield kind, header + node + square, 1024, edits
    layer = """
[node name="Hud" type="CanvasLayer" parent="."]
offset = Vector2(4,6)
[node name="Anchor" type="Node2D" parent="Hud"]
position = Vector2(3,2)
[node name="Bridge" type="WorldEnvironment" parent="Hud/Anchor"]
environment = SubResource("green")
"""
    yield "layer", header + layer + square.replace('parent="Bridge', 'parent="Hud/Anchor/Bridge'), 0, [
        ("wait", 4, 0, 0), ("visible", 2, 0, 0), ("visible", 1, 0, 0),
        ("layer-offset", 1, 6, 4), ("wait", 4, 0, 0), ("reparent", 4, 1, 0),
        ("visible", 1, 1, 0), ("reparent", 4, 3, 1), ("wait", 5, 0, 0)]
    anchored = """
[node name="Bridge" type="Node3D" parent="."]
[node name="Panel" type="ColorRect" parent="Bridge"]
anchor_left = 0.5
anchor_top = 0.25
anchor_right = 1.0
anchor_bottom = 0.5
color = Color(1,0,0,1)
"""
    yield "anchors", header + anchored, 128, [
        ("wait", 2, 0, 0), ("visible", 0, 0, 0), ("wait", 2, 0, 0),
        ("visible", 0, 1, 0), ("reparent", 2, 0, 0), ("reparent", 2, 1, 0)]
    moving = """
[node name="Bridge" type="Node" parent="."]
[node name="Eye" type="Camera2D" parent="Bridge"]
position = Vector2(16,16)
"""
    yield "camera", header + moving + square, 0, [
        ("wait", 3, 0, 0), ("position", 2, 18, 15), ("position", 0, 4, 8),
        ("wait", 3, 0, 0), ("enabled", 2, 0, 0), ("wait", 3, 0, 0)]
    lighting = """
[node name="Bridge" type="Node3D" parent="."]
[node name="Sun" type="DirectionalLight2D" parent="Bridge"]
color = Color(1,0,0,1)
blend_mode = 2
"""
    yield "light", header + lighting + square, 0, [
        ("wait", 3, 0, 0), ("visible", 0, 0, 0), ("light-enabled", 2, 0, 0),
        ("light-enabled", 2, 1, 0), ("reparent", 2, 0, 0), ("visible", 0, 1, 0)]
    overlap = """
[node name="Clip" type="Control" parent="."]
offset_right = 1
offset_bottom = 1
clip_contents = true
z_index = 20
[node name="Bridge" type="Node" parent="Clip"]
[node name="Inner" type="WorldEnvironment" parent="Clip/Bridge"]
[node name="Second" type="Node3D" parent="."]
"""
    back = square.replace('parent="Bridge', 'parent="Clip/Bridge/Inner')
    front = square.replace('parent="Bridge', 'parent="Second').replace('Color(1,1,1,1)', 'Color(0,0,1,1)')
    front = front.replace('position =', 'show_behind_parent = true\nposition =')
    yield "overlap", header + overlap + back + front, 0, [
        ("wait", 4, 0, 0), ("z", 4, 1, 0), ("visible", 1, 0, 0), ("z", 7, 2, 0),
        ("visible", 7, 0, 0), ("visible", 7, 1, 0), ("z", 7, 1, 0)]
    material = """[gd_scene format=3]
[sub_resource type="CanvasItemMaterial" id="only"]
light_mode = 2
[node name="Root" type="Node"]
[node name="Bridge" type="WorldEnvironment" parent="."]
[node name="Panel" type="ColorRect" parent="Bridge"]
offset_left = 7
offset_top = 5
offset_right = 11
offset_bottom = 8
use_parent_material = true
material = SubResource("only")
[node name="Light" type="DirectionalLight2D" parent="Bridge/Panel"]
enabled = false
blend_mode = 2
color = Color(0,0,1,1)
"""
    yield "material", material, 0, [
        ("wait", 0, 0, 0), ("light-enabled", 1, 1, 0), ("wait", 0, 0, 0),
        ("light-enabled", 1, 0, 0)]


def write_mixed(work):
    for label, source, _, _ in plans():
        (work / f"mixed-{label}.tscn").write_text(source)


def add_mixed(camera):
    for label, _, flags, edits in plans():
        target = "Bridge/Panel" if label == "material" else "."
        camera("mixed " + label, flags, edits, "mixed-" + label, initial=target)


def check_mixed(frames, views, data, stride):
    def rect(x, y, w=4, h=3, color=b"\xff" * 4):
        image = bytearray(4096)
        for row in range(y, y + h):
            at = (row * 32 + x) * 4
            image[at:at + 4 * w] = color * w
        return bytes(image)

    for label, _, _, edits in plans():
        base = frames.index("camera mixed " + label)
        expected = [rect(7, 5)] * (1 + len(edits))
        if label == "layer":
            expected = [rect(11, 11)] * 4 + [rect(10, 7)] * 6
            expected[6] = bytes(4096)
        elif label == "anchors":
            expected = [rect(16, 8, 16, 8, bytes((255, 0, 0, 255)))] * 7
            expected[5] = bytes(4096)
        elif label == "camera":
            expected[2:5] = [rect(5, 6)] * 3
        elif label == "light":
            for index in (0, 1, 2, 4, 6):
                expected[index] = rect(7, 5, color=bytes((255, 0, 0, 255)))
        elif label == "overlap":
            for index in (0, 1, 4, 6, 7):
                expected[index] = rect(7, 5, color=bytes((0, 0, 255, 255)))
        elif label == "material":
            blue = rect(7, 5, color=bytes((0, 0, 255, 255)))
            expected = [bytes(4096), bytes(4096), blue, blue, bytes(4096)]
        else:
            expected[6] = rect(9, 6, color=bytes((0, 255, 0, 255)))
            expected[8] = rect(7, 5, color=bytes((0, 255, 0, 255)))
            expected[10] = bytes(4096)
        for step, image in enumerate(expected):
            start = (base + step) * stride
            if data[start + 32:start + stride] != image:
                raise AssertionError(f"wrong canvas inheritance in {frames[base + step]}")
        name = frames[base + 1]
        local = struct.unpack_from("<2f", data, (base + 1) * stride)
        screen = struct.unpack_from("<2f", views[name], 36)
        origin = (16, 8) if label == "anchors" else (7, 5)
        if local != origin or screen != ((11, 11) if label == "layer" else origin):
            raise AssertionError(f"wrong transform in {name}: {local}, {screen}")
