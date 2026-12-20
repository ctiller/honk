"""Canvas mesh geometry, shared instance buffers and particle-sheet sampling."""
import struct
import zlib

TRACE = 1 << 20
COLORS = (0xff0000, 0x00ff00, 0x0000ff, 0xffff00, 0xff00ff, 0x00ffff, 0xffffff, 0x804020)
PHASES = (-2, 0, 2, 4, 6, 8, 10, 12, 14, 16, 18, 26)
EDITS = (("instance-phase", 1, 1, 14), ("instance-phase", 1, 1, -3),
         ("instance-count", 1, 2, 0), ("instance-phase", 1, 5, 18),
         ("instance-move", 1, 5, 4), ("instance-count", 1, -1, 0),
         ("instance-count", 1, 0, 0), ("instance-count", 1, 12, 0),
         ("position", 1, 2, 1), ("visible", 1, 0, 0),
         ("instance-phase", 1, 0, 7), ("visible", 1, 1, 0))
SHIFT = (("position", 1, 9, 11), ("rotation", 1, 2, 0), ("scale", 1, -1, 1),
         ("visible", 1, 0, 0), ("visible", 1, 1, 0))


def rgba(value):
    return value.to_bytes(3, "big") + b"\xff"


def sheet(wrap):
    return f"""[sub_resource type="CanvasItemMaterial" id="sheet"]
particles_animation = true
particles_anim_h_frames = 4
particles_anim_v_frames = 2
particles_anim_loop = {str(wrap).lower()}
"""


def group(colors, custom=True, basis=False):
    values = []
    for i, phase in enumerate(PHASES):
        a, b, c, d = (1, 0, 0, 1)
        if basis:
            a, b, c, d = ((0, -1, 1, 0), (-1, 0, 0, 1), (1, 0, 0, -1), (0, 1, 1, 0))[i % 4]
        values.extend([a, b, 0, 5 + 7 * (i % 4), c, d, 0, 6 + 8 * (i // 4)])
        if colors:
            values.extend([1, i % 2, int(i % 3 != 0), 1])
        if custom:
            values.extend([0.25, 0.5, phase / 16, 1])
    return f"""use_colors = {str(colors).lower()}
use_custom_data = {str(custom).lower()}
instance_count = 12
mesh = SubResource("quad")
buffer = PackedFloat32Array({", ".join(map(str, values))})
"""


def write_canvas_meshes(work, chunk):
    pixels = b"".join(b"\x00" + b"".join(rgba(COLORS[4 * (y // 4) + x // 4])
                                      for x in range(16)) for y in range(8))
    (work / "art/sheet.png").write_bytes(
        b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", 16, 8, 8, 6, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(pixels)) + chunk(b"IEND", b""))
    header = """[gd_scene format=3]
[ext_resource type="Texture2D" path="res://art/sheet.png" id="image"]
"""
    root = '[node name="Root" type="Node2D"]\n'
    quad = '[sub_resource type="QuadMesh" id="quad"]\nsize=Vector2(16,8)\n'
    texture = 'texture_filter=1\ntexture=ExtResource("image")\n'
    material = 'material=SubResource("sheet")\n'
    node = '[node name="Batch" type="MultiMeshInstance2D" parent="."]\n'
    for label, colors, wrap in (("clamp", False, False), ("loop", False, True), ("colors", True, True)):
        scene = header + quad + sheet(wrap) + '[sub_resource type="MultiMesh" id="batch"]\n'
        scene += group(colors) + root + node + 'multimesh=SubResource("batch")\n' + material + texture
        (work / f"batch-{label}.tscn").write_text(scene, encoding="utf8")
    (work / "batch.tres").write_text('[gd_resource type="MultiMesh" format=3]\n' + quad
                                     + '[resource]\n' + group(True), encoding="utf8")
    shared = header + '[ext_resource type="MultiMesh" path="res://batch.tres" id="set"]\n' + sheet(True)
    shared += root + material + node + 'multimesh=ExtResource("set")\nuse_parent_material=true\n' + texture
    shared += node.replace("Batch", "Copy") + 'multimesh=ExtResource("set")\nposition=Vector2(0,4)\n' + material + texture
    (work / "batch-shared.tscn").write_text(shared, encoding="utf8")
    scene = header + quad.replace("16,8", "18,8") + sheet(True).replace("h_frames = 4", "h_frames = 3")
    scene += '[sub_resource type="MultiMesh" id="batch"]\n' + group(False, basis=True)
    scene += root + node + 'multimesh=SubResource("batch")\n' + material + texture
    (work / "batch-basis.tscn").write_text(scene, encoding="utf8")
    clipped = scene.replace('instance_count = 12', 'custom_aabb = AABB(64,0,0,32,32,1)\ninstance_count = 12')
    (work / "batch-bounds.tscn").write_text(clipped, encoding="utf8")
    for label, colors in (("plain", False), ("tint", True)):
        scene = header + quad.replace("16,8", "4,4") + '[sub_resource type="MultiMesh" id="batch"]\n'
        scene += group(colors, False) + root + node + 'multimesh=SubResource("batch")\n'
        (work / f"batch-{label}.tscn").write_text(scene, encoding="utf8")
    for kind in ("Sprite2D", "MeshInstance2D"):
        for animated in (False, True):
            label = f"{kind}-{int(animated)}"
            scene = header + quad + sheet(False) + root
            scene += f'[node name="Image" type="{kind}" parent="."]\nposition=Vector2(16,16)\n' + texture
            if kind == "MeshInstance2D":
                scene += 'mesh=SubResource("quad")\n'
            scene += material
            if not animated:
                scene = scene.replace("particles_animation = true", "particles_animation = false")
            (work / f"single-{label}.tscn").write_text(scene, encoding="utf8")
    scene = header + sheet(False) + root
    for i, x in enumerate((5, 15, 25)):
        scene += f'[node name="S{i}" type="Sprite2D" parent="."]\nposition=Vector2({x},16)\n'
        scene += texture + material
    (work / "sheet-shared.tscn").write_text(scene, encoding="utf8")
    for packed in (0, 1):
        resource = f'[ext_resource type="ArrayMesh" path="res://array-{packed}.tres" id="faces"]\n'
        direct = header + resource + root + '[node name="Faces" type="MeshInstance2D" parent="."]\n'
        direct += 'position=Vector2(16,16)\nmesh=ExtResource("faces")\n' + texture
        (work / f"faces-{packed}.tscn").write_text(direct, encoding="utf8")
        batch = header + resource + sheet(True) + '[sub_resource type="MultiMesh" id="batch"]\n'
        batch += group(False).replace('SubResource("quad")', 'ExtResource("faces")')
        batch += root + node + 'multimesh=SubResource("batch")\n' + material + texture
        (work / f"batch-array-{packed}.tscn").write_text(batch, encoding="utf8")
    scene = header + quad + sheet(True) + '[sub_resource type="MultiMesh" id="batch"]\n' + group(False)
    scene += root + '[node name="Layer" type="CanvasLayer" parent="."]\noffset=Vector2(1,3)\n'
    scene += node.replace('parent="."', 'parent="Layer"') + 'multimesh=SubResource("batch")\n' + material + texture
    (work / "batch-layer.tscn").write_text(scene, encoding="utf8")

    for offset in (0, 64, "box-0", "box-64"):
        name = f"packed-{offset}"
        resource = f'[ext_resource type="ArrayMesh" path="res://{name}.tres" id="faces"]\n'
        direct = root + '[node name="Faces" type="MeshInstance2D" parent="."]\n'
        direct += 'position=Vector2(4,4)\nscale=Vector2(12,12)\nmesh=ExtResource("faces")\n'
        (work / f"single-{name}.tscn").write_text(header + resource + direct, encoding="utf8")
        batch = '[sub_resource type="MultiMesh" id="batch"]\ninstance_count=1\nmesh=ExtResource("faces")\n'
        batch += 'buffer=PackedFloat32Array(12,0,0,4, 0,12,0,4)\n'
        batch += root + node + 'multimesh=SubResource("batch")\n'
        (work / f"batch-{name}.tscn").write_text(header + resource + batch, encoding="utf8")
    for initial in (-1, 1):
        scene = header + quad + 'center_offset=Vector3(48,0,0)\n' + sheet(True)
        scene += '[sub_resource type="MultiMesh" id="batch"]\nuse_custom_data=true\ninstance_count=2\n'
        scene += f'visible_instance_count={initial}\nmesh=SubResource("quad")\n'
        scene += 'buffer=PackedFloat32Array(1,0,0,6, 0,1,0,8, 0,0,0,1, 1,0,0,-44, 0,1,0,8, 0,0,0.5,1)\n'
        scene += root + node + 'multimesh=SubResource("batch")\n' + material + texture
        scene += '[node name="Other" type="Node2D" parent="."]\n'
        (work / f"cached-{initial}.tscn").write_text(scene, encoding="utf8")
        if initial == -1:
            inherited = scene.replace("texture_filter=1\n", "")
            (work / "cached-inherit.tscn").write_text(inherited, encoding="utf8")


def add_canvas_meshes(camera):
    for flags in range(4):
        for label in ("clamp", "loop", "colors", "shared"):
            edits = list(EDITS)
            if label in ("colors", "shared"):
                edits.extend([("instance-color", 1, 6, 1), ("instance-color", 1, 3, 2)])
            if label == "shared":
                edits.extend([("instance-phase", 2, 6, 12), ("instance-count", 2, 3, 0),
                              ("instance-move", 2, 2, 7), ("instance-count", 2, -1, 0),
                              ("texture", 2, -1, 0), ("texture", 2, 1, 0)])
            camera(f"multimesh {label} {flags}", TRACE | flags, edits, f"batch-{label}")
        for packed in (0, 1):
            camera(f"multimesh array-{packed} {flags}", TRACE | flags, EDITS, f"batch-array-{packed}")
            camera(f"sheet array-{packed}-0 {flags}", flags, SHIFT, f"faces-{packed}")
        camera(f"multimesh basis {flags}", TRACE | flags, EDITS, "batch-basis")
        camera(f"multimesh bounds {flags}", TRACE | flags,
               [("position", 1, -4, 0), ("visible", 1, 0, 0), ("visible", 1, 1, 0)], "batch-bounds")
        for label in ("plain", "tint"):
            edits = [("instance-move", 1, 2, -7), ("instance-count", 1, 4, 0),
                     ("instance-count", 1, 0, 0), ("instance-count", 1, -1, 0)]
            if label == "tint":
                edits.append(("instance-color", 1, 1, 1))
            camera(f"multimesh {label} {flags}", TRACE | flags, edits, f"batch-{label}")
        camera(f"multimesh layer {flags}", TRACE | flags,
               [("layer-offset", 1, -1, 4), ("instance-phase", 2, 1, 9),
                ("scale", 2, -1, 1), ("position", 2, 32, 0)], "batch-layer")
        camera(f"sheet shared {flags}", flags,
               [("visible", i, value, 0) for i, value in ((1, 0), (2, 0), (1, 1), (2, 1))], "sheet-shared")
        for kind in ("Sprite2D", "MeshInstance2D"):
            for animated in (0, 1):
                label = f"{kind}-{animated}"
                camera(f"sheet {label} {flags}", flags, SHIFT, f"single-{label}")

    for flags in range(4):
        for offset in (0, 64, "box-0", "box-64"):
            name = f"packed-{offset}"
            camera(f"sheet {name} {flags}", flags, [], f"single-{name}")
            camera(f"multimesh {name} {flags}", flags | TRACE, [], f"batch-{name}")
        changes = {
            "move": (("instance-move", 1, 1, 128), ("instance-move", 1, 1, -128)),
            "image": (("texture", 1, -1, 0), ("texture", 1, 1, 0)),
            "show": (("visible", 1, 0, 0), ("visible", 1, 1, 0)),
            "filter": (("filter", 1, 2, 0), ("filter", 1, 1, 0)),
            "repeat": (("repeat", 1, 2, 0), ("repeat", 1, 1, 0)),
            "inherit": (("filter", 0, 1, 0), ("filter", 0, 2, 0)),
            "viewport": (("viewport-filter", 0, 0, 0), ("viewport-filter", 0, 1, 0)),
            "wrap": (("viewport-repeat", 0, 1, 0), ("viewport-repeat", 0, 0, 0)),
            "entry": (("remove", 1, 0, 0), ("add", 1, 0, 0)),
            "parent": (("reparent", 1, 2, 1), ("reparent", 1, 0, 1)),
            "order": (("move", 1, 1, 0), ("move", 1, 0, 0)),
        }
        changes["initial"] = changes["move"]
        changes["override"] = changes["inherit"]
        for mode, actions in changes.items():
            path = "cached-1" if mode == "initial" else "cached--1"
            if mode in ("inherit", "viewport"):
                path = "cached-inherit"
            edits = [("instance-count", 1, 1, 0), *actions,
                     ("instance-count", 1, -1, 0), ("instance-move", 1, 1, 0)]
            camera(f"multimesh cache-{mode} {flags}", flags | TRACE, edits, path)


def check_bound_case(label, step, data, drawn):
    mode = label.split()[1]
    if mode.startswith("packed-"):
        expected = 144 if mode in ("packed-0", "packed-box-64") else 0
        record = struct.pack("<IIIIiI6f", 1, 1, 1, 0, -1, 1, 12, 0, 0, 12, 4, 4)
    else:
        expected = 16 if mode in ("cache-order", "cache-override") else (16, 16, 0, 0, 0, 16)[step]
        count = 1 if 1 <= step <= 3 or step == 0 and mode == "cache-initial" else -1
        x = 20 if step == 2 and mode in ("cache-initial", "cache-move") else -44
        record = struct.pack("<IIIIiI", 1, 1, 1, 2, count, 2)
        for tx, phase in ((6, 0), (x, 0.5)):
            record += struct.pack("<10f", 1, 0, 0, 1, tx, 8, 0, 0, phase, 1)
    if label.startswith("multimesh ") and data[68:] != record:
        raise AssertionError(f"wrong instance data in {label} step {step}")
    if drawn != expected:
        raise AssertionError(f"wrong coverage in {label} step {step}: {drawn} != {expected}")


def check_canvas_meshes(frames, views, pixels, stride):
    indices = {name: i for i, name in enumerate(frames)}
    seen = set()

    def check(label, flags, edits, path):
        mode = label.split()[1]
        color = mode in ("colors", "shared", "tint")
        custom = mode not in ("plain", "tint")
        shared = mode == "shared"
        nodes = [1, 2] if shared else [2 if mode == "layer" else 1]
        visible = -1
        phases = list(PHASES)
        shifts = [0] * 12
        colors = [(1, i % 2, int(i % 3 != 0), 1) for i in range(12)]
        for step in range(len(edits) + 1):
            name = "camera " + label
            if step:
                op, target, a, b = edits[step - 1]
                name += f" {step} {op} node {target}"
                if op == "instance-count":
                    visible = a
                elif op == "instance-move":
                    shifts[a] += b / 2
                elif op == "instance-phase":
                    phases[a] = b
                elif op == "instance-color":
                    colors[a] = (b / 4, 1, 0, 1)
            seen.add(name)
            start = indices[name] * stride + 32
            image = pixels[start:start + 4096]
            drawn = sum(alpha != 0 for alpha in image[3::4])
            if mode.startswith(("packed-", "cache-")):
                check_bound_case(label, step, views[name], drawn)
                continue
            if not step and mode.startswith("array-"):
                black = sum(image[i:i + 4] == rgba(0) for i in range(0, len(image), 4))
                expected = 28 if label.startswith("sheet ") else 8
                if black != expected:
                    raise AssertionError(f"missing second mesh surface in {name}")
            if label.startswith("sheet shared "):
                visible_sprites = ((5, 15, 25), (15, 25), (25,), (5, 25), (5, 15, 25))[step]
                if drawn != 16 * len(visible_sprites):
                    raise AssertionError(f"missing shared sheet pixels in {name}")
                for x in visible_sprites:
                    at = 4 * (32 * 16 + x)
                    if image[at:at + 4] != rgba(COLORS[0]):
                        raise AssertionError(f"wrong shared sheet cell at {x} in {name}")
                continue
            if label.startswith("sheet "):
                if not step and drawn != (16 if mode.endswith("-1") else 128):
                    raise AssertionError(f"wrong animation scale in {name}")
                if (step == 4) != (drawn == 0):
                    raise AssertionError(f"missing canvas mesh visibility change in {name}")
                continue
            data = views[name]
            if struct.unpack_from("<I", data, 68)[0] != len(nodes):
                raise AssertionError(f"wrong MultiMesh holder count in {name}")
            pos = 72
            for node in nodes:
                header = struct.unpack_from("<IIIiI", data, pos)
                if header != (node, nodes[0], int(color) + 2 * custom, visible, 12):
                    raise AssertionError(f"unexpected MultiMesh header in {name}: {header}")
                pos += 20
                for i in range(12):
                    basis = (1, 0, 0, 1)
                    if mode in ("basis", "bounds"):
                        basis = ((0, 1, -1, 0), (-1, 0, 0, 1), (1, 0, 0, -1), (0, 1, 1, 0))[i % 4]
                    values = (*basis, 5 + 7 * (i % 4) + shifts[i], 6 + 8 * (i // 4))
                    if color:
                        values += colors[i]
                    if custom:
                        values += (0.25, 0.5, phases[i] / 16, 1)
                    if struct.unpack_from(f"<{len(values)}f", data, pos) != values:
                        raise AssertionError(f"unexpected instance {i} for {name} node {node}")
                    pos += len(values) * 4
            if pos != len(data):
                raise AssertionError(f"extra instance data in {name}")
            if mode == "bounds" or visible == 0:
                if drawn:
                    raise AssertionError(f"culled instances drew pixels in {name}")
            elif not step:
                expected = 384 if shared else 288 if mode == "basis" else 192
                if drawn != expected:
                    raise AssertionError(f"expected {expected} pixels in {name}, got {drawn}")
            if mode in ("loop", "clamp") and step <= 8 and visible != 0:
                for i in range(12 if visible == -1 else visible):
                    frame = phases[i] // 2
                    cell = frame % 8 if mode == "loop" else min(max(frame, 0), 7)
                    x = 5 + 7 * (i % 4) + int(shifts[i])
                    y = 6 + 8 * (i // 4)
                    at = 4 * (32 * y + x)
                    if image[at:at + 4] != rgba(COLORS[cell]):
                        raise AssertionError(f"wrong cell {cell} in {name} instance {i}")

    add_canvas_meshes(check)
    if len(seen) != 992 or seen != {k for k in frames if k.startswith(("camera multimesh ", "camera sheet "))}:
        raise AssertionError("incomplete canvas mesh corpus")
