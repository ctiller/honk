"""Compare primitive surface arrays, sharing and active materials before pixel checks."""
from pathlib import Path
import shutil
import struct

HERE = Path(__file__).resolve().parent
PACKED = 0xffffffff


def packed(path, steps=(), *, opaque=False):
    name = ("res://primitive/" + path).encode()
    flags = len(steps) | (0x80000000 if opaque else 0)
    data = struct.pack("<II", PACKED, len(name)) + name + struct.pack("<I", flags)
    for step in steps:
        if isinstance(step, tuple):
            op, *args = step
            if op == "layers":
                data += struct.pack("<II", 1, *args)
            elif op == "box":
                data += struct.pack("<I6f", 4, *args)
            elif op == "move":
                data += struct.pack("<I3f", 5, *args)
            elif op == "camera":
                data += struct.pack("<II", 6, *args)
            elif op == "add-camera":
                data += struct.pack("<I", 11)
            elif op in ("first", "unset", "assign", "detach"):
                code = {"first": 7, "unset": 8, "assign": 9, "detach": 10}[op]
                data += struct.pack("<I", code)
                for path in args:
                    field = path.encode()
                    data += struct.pack("<I", len(field)) + field
            elif op in ("parent", "rename"):
                node, value = args
                data += struct.pack("<I", 2 if op == "parent" else 3)
                for field in (node.encode(), value.encode()):
                    data += struct.pack("<I", len(field)) + field
            else:
                raise ValueError(op)
        else:
            data += struct.pack("<If", 0, step)
    return data


def add_primitives(work, corpus):
    dest = work / "primitive"
    shutil.copytree(HERE / "fixtures/primitive", dest)
    corpus["shared primitives"] = packed("stage.tscn")

    def add(kind, label, fields="", material="", transform="rotation_degrees = Vector3(23, -31, 9)",
            before_mesh="", view="position = Vector3(0, 0, 3)\nfov = 55"):
        name = f"{kind}-{label}"
        scene = f"""[gd_scene format=3]

[sub_resource type="StandardMaterial3D" id="color"]
shading_mode = 0
albedo_color = Color(0.25, 0.5, 1, 1)
{material}

[sub_resource type="{kind}" id="shape"]
material = SubResource("color")
{fields}

[node name="Model" type="MeshInstance3D"]
{before_mesh}
mesh = SubResource("shape")
{transform}

[node name="View" type="Camera3D" parent="."]
top_level = true
{view}
"""
        (dest / f"{name}.tscn").write_text(scene, encoding="utf-8")
        corpus[name] = packed(name + ".tscn")

    for kind in ("BoxMesh", "QuadMesh", "PlaneMesh", "SphereMesh", "CapsuleMesh", "CylinderMesh"):
        add(kind, "default", material="cull_mode = 2")
        add(kind, "uv2", "add_uv2 = true", "cull_mode = 2")
    for kind, fields in (
        ("BoxMesh", "size = Vector3(1.6, 0.9, 1.35)\nsubdivide_width = 2\nsubdivide_height = 4\nsubdivide_depth = 5"),
        ("PlaneMesh", "size = Vector2(0.95, 1.61)\norientation = 0\nsubdivide_width = 13\nsubdivide_depth = 7"),
        ("QuadMesh", "size = Vector2(1.13, 0.84)\nsubdivide_depth = 3"),
        ("SphereMesh", "radius = 0.85\nheight = 1.25\nis_hemisphere = true\nradial_segments = 23\nrings = 9"),
        ("CapsuleMesh", "height = 2.7\nradius = 0.7\nradial_segments = 27\nrings = 5"),
        ("CylinderMesh", "top_radius = 0.63\nbottom_radius = 0.94\nheight = 1.73\nradial_segments = 33"),
    ):
        add(kind, "uv2-flip", fields + "\nadd_uv2 = true\nuv2_padding = 1.75\nflip_faces = true", "cull_mode = 1")
    add("CylinderMesh", "uv2-cone", "add_uv2 = true\nuv2_padding = 0\ntop_radius = 0\nbottom_radius = 1")
    add("SphereMesh", "toggle", "add_uv2 = true\nadd_uv2 = false")
    for padding in (2, 512):
        add("QuadMesh", f"uv2-wide-{padding}", "size = Vector2(858993472, 1)\n"
            f"add_uv2 = true\nuv2_padding = {padding}", transform="scale = Vector3(1e-9, 1, 1)")
    add("BoxMesh", "grid", "size = Vector3(1.7, 1.2, 0.7)\nsubdivide_width = 4\nsubdivide_height = 2\nsubdivide_depth = 6")
    add("BoxMesh", "inside", "flip_faces = true", "cull_mode = 1")
    # The 18-digit mantissa rounds separately from its scale. All three
    # components are close enough to midpoints to expose double rounding.
    add("BoxMesh", "rounding", "size = Vector3(1.50000029802322388, 150000029802322388e-17, 1.5000002980232238899)")
    green = """[sub_resource type="StandardMaterial3D" id="green"]
shading_mode = 0
albedo_color = Color(0, 1, 0, 1)"""
    override = 'surface_material_override/0 = SubResource("green")'
    add("BoxMesh", "early", material=green, before_mesh=override)
    add("BoxMesh", "late", material=green, transform=override + "\nrotation_degrees = Vector3(23, -31, 9)")
    for label, width in (("wrap", "9223372036854775808"), ("negate", "-9223372036854775809")):
        add("QuadMesh", label, f"size = Vector2({width}, 1)", "cull_mode = 2",
            transform="scale = Vector3(1e-19, 1, 1)")
    add("QuadMesh", "back", "flip_faces = true", "cull_mode = 1")
    for axis in range(3):
        add("PlaneMesh", f"face{axis}", f"orientation = {axis}\nsize = Vector2(2.3, 1.2)\n"
            "center_offset = Vector3(0.125, -0.25, 0.375)\nsubdivide_width = 6\nsubdivide_depth = 4", "cull_mode = 2")
    for i, n in enumerate((3, 7, 16, 29)):
        options = f"radial_segments = {n}\nrings = {i + 1}\n"
        add("SphereMesh", str(n), options + "height = 1.35\nradius = 0.87")
        add("SphereMesh", f"half{n}", options + "is_hemisphere = true\nheight = 0.8\nradius = 1.1")
        add("CylinderMesh", str(n), options + "bottom_radius = 1.12\ntop_radius = 0.25\nheight = 1.6")
        add("CapsuleMesh", str(n), options + "height = 2.2\nradius = 0.78")
    add("CapsuleMesh", "clamp", "radius = 1.25\nheight = 1.75\nrings = 0")
    add("CapsuleMesh", "extend", "height = 1.25\nradius = 1\nrings = 0")
    add("CylinderMesh", "cone", "top_radius = 0\nbottom_radius = 1.25\nrings = 0")
    add("CylinderMesh", "open", "cap_top = false\ncap_bottom = false\nradial_segments = 11")
    add("CylinderMesh", "top", "cap_bottom = false\nradial_segments = 8")
    add("CylinderMesh", "bottom", "cap_top = false\nradial_segments = 8", "cull_mode = 2")
    # The gap exceeds the tolerance at the smaller value only.
    pair = (1.0967199802398682, 1.0967309474945068)
    for label, values in (("rising", pair), ("falling", pair[::-1])):
        def twice(key, scale=1):
            return "".join(f"{key} = {scale * value}\n" for value in values)

        add("CylinderMesh", label, twice("height") + twice("top_radius") + twice("bottom_radius"))
        add("CylinderMesh", label + "-edge", twice("height"), "cull_mode = 2", transform="",
            view="position = Vector3(0, 0.548362, 3)\nprojection = 1\nsize = 0.0001")
        add("SphereMesh", label, twice("height") + twice("radius"))
        add("CapsuleMesh", label, twice("height", 4) + twice("radius"))

    for kind in ("TorusMesh", "PrismMesh"):
        add(kind, "default")
        add(kind, "uv2", "add_uv2 = true")
        add(kind, "inside", "flip_faces = true", "cull_mode = 1")

    for rings, sides in ((3, 3), (5, 9), (7, 8), (11, 41), (17, 13), (23, 19), (32, 64), (70, 5)):
        fields = f"rings = {rings}\nring_segments = {sides}\nadd_uv2 = true\nuv2_padding = 1.75"
        for inner, outer in ((0.25, 0.86), (0.86, 0.25), (0, 1.2)):
            dims = f"inner_radius = {inner}\nouter_radius = {outer}"
            name = f"uv2-{rings}-{sides}-{inner}-{outer}"
            add("TorusMesh", name, f"{fields}\n{dims}")
            add("TorusMesh", name + "-flip", f"{fields}\n{dims}\nflip_faces = true", "cull_mode = 1")

    for w, h, d in ((0, 0, 0), (3, 0, 5), (0, 4, 2), (4, 4, 7), (1, 9, 8), (9, 3, 6)):
        grid = f"subdivide_width = {w}\nsubdivide_height = {h}\nsubdivide_depth = {d}"
        for peak in (0, 0.125, 0.5, 0.859375, 1):
            name = f"uv2-{w}-{h}-{d}-{peak}"
            props = (f"{grid}\nsize = Vector3(1.65, 1.18, 0.72)\nleft_to_right = {peak}\n"
                     "add_uv2 = true\nuv2_padding = 1.84375")
            add("PrismMesh", name, props)
            add("PrismMesh", name + "-flip", props + "\nflip_faces = true", "cull_mode = 1")
    add("PrismMesh", "clamp", "subdivide_width = 4\nsubdivide_width = -1\nsubdivide_height = -2\nsubdivide_depth = -3")
    add("TorusMesh", "uv2-signed", "inner_radius = -0.25\nadd_uv2 = true", "cull_mode = 2")
    add("TorusMesh", "uv2-negative", "inner_radius = -0.5\nouter_radius = -1\nadd_uv2 = true", "cull_mode = 2")
    add("PrismMesh", "left", "left_to_right = -0.75")
    add("PrismMesh", "right", "left_to_right = 1.5")
    add("PrismMesh", "uv2-padding", "size = Vector3(2.42857142857, 0.78571428571, 1.78571428571)\n"
        "left_to_right = 1.03125\nadd_uv2 = true\nuv2_padding = 1.84375\nsubdivide_height = 4")


def validate_primitives(frames):
    for kind in ("TorusMesh", "PrismMesh"):
        if any(frames[f"{kind}-{key}"] != frames[f"{kind}-default"] for key in ("inside", "uv2")):
            raise AssertionError(f"UV2 or reversed winding and cull mode changed {kind} coverage")
    for name, frame in frames.items():
        if name.startswith(("TorusMesh-", "PrismMesh-")) and name.endswith("-flip") and frame != frames[name[:-5]]:
            raise AssertionError(f"reversing both winding and culling changed {name} coverage")
    if len({frames[f"PrismMesh-{key}"] for key in ("default", "left", "right")}) != 3:
        raise AssertionError("prism ridge position did not change coverage")


def geometry(corpus, data):
    offset = 0
    records = {}

    def read(fmt):
        nonlocal offset
        size = struct.calcsize(fmt)
        if offset + size > len(data):
            raise AssertionError(f"short geometry trace at {offset}")
        value = struct.unpack_from(fmt, data, offset)
        offset += size
        return value

    for label, case in corpus.items():
        if case[:4] != struct.pack("<I", PACKED):
            continue
        start = offset
        ids = []
        resources = 0
        while True:
            marker, = read("<I")
            if marker == 0:
                break
            key, = read("<i")
            if marker != 1 or key < -1 or key > resources:
                raise AssertionError(f"bad resource code in {label}")
            ids.append(key)
            if key == -1:
                continue
            saved = label.startswith("saved-")
            large = label == "saved-large"
            hybrid = label.startswith("saved-hybrid")
            surfaces, = read("<I")
            if surfaces != (2 if large else 4 if saved else 1):
                raise AssertionError(f"bad surface count in {label}")
            for i in range(surfaces):
                r, g, b, cull = read("<3fI")
                if label.startswith("material-implicit"):
                    if cull != 0x80000000:
                        raise AssertionError("expected mobile fallback material")
                    cull = 0
                if cull > 2 or not all(0 <= x <= 1 for x in (r, g, b)):
                    raise AssertionError(f"bad material in {label}")
                if key < resources:
                    continue
                length, = read("<I")
                name = data[offset:offset + length].decode()
                offset += length
                expected = f"Δ{65536+i}" if large else f"Face {i}" if saved else ""
                if name != expected:
                    raise AssertionError(f"bad surface name in {label}: {name!r}")
                points, count, normals, tangents, colors, uv, uv2 = read("<7I")
                no_readback = (label.startswith("saved-compressed") and i == 0) or (
                    (hybrid or label.startswith("saved-compressed")) and i == 2)
                if (not no_readback and not 0 < points <= 1048576) or count > points * 6 or count % 3:
                    raise AssertionError(f"bad surface in {label}")
                if saved:
                    n = 65536 + i if large else 6 if hybrid and i == 3 else 3
                    directions = n if not large and i & 1 else 0
                    attrs = n if not large and i & 2 else 0
                    if (points, count, normals, tangents, colors, uv, uv2) != (
                            0 if no_readback else n, 3 if large or directions else 0, directions, directions, attrs, attrs, attrs):
                        raise AssertionError(f"missing saved channel in {label} surface {i}")
                elif not count or (normals, tangents, colors, uv) != (points, points, 0, points):
                    raise AssertionError(f"bad primitive channels in {label}")
                if (not no_readback and uv2 not in (0, points)) or ("-uv2" in label and not uv2):
                    raise AssertionError(f"bad UV2 count in {label}: {uv2}")
                if label == "SphereMesh-toggle" and uv2:
                    raise AssertionError("disabling UV2 left a stale channel")
                offset += points * 12
                indices = read(f"<{count}I")
                if count and (max(indices) >= points or (large and max(indices) != points - 1)):
                    raise AssertionError(f"bad index in {label}")
                offset += normals * 12 + tangents * 16 + colors * 16 + (uv + uv2) * 8
            if key == resources:
                resources += 1
        if label.startswith("layers-") and ids != [0, 0, 0]:
            raise AssertionError(f"{label} expected three instances of one mesh, got {ids}")
        if label.startswith("budget-") and ids != ([0, 0] if label.endswith("-split") else [0]):
            raise AssertionError(f"{label} unexpected light probe geometry {ids}")
        if label.startswith("saved-") and ids != ([0, 0, 0] if label == "saved-shared" else [0]):
            raise AssertionError(f"{label} unexpected array mesh sharing {ids}")
        if not resources or (label == "shared primitives" and ids != [0, 0, 0, 0, -1, 1]):
            raise AssertionError(f"{label} unexpected sharing {ids}")
        records[label] = data[start:offset]
    if offset != len(data):
        raise AssertionError("extra geometry bytes")
    for label, record in records.items():
        if label.startswith("TorusMesh-uv2-") and "-0.86-0.25" in label:
            other = label.replace("-0.86-0.25", "-0.25-0.86")
            if other in records and record != records[other]:
                raise AssertionError(f"swapped radii changed {label} geometry")
    if "PrismMesh-clamp" in records and "PrismMesh-default" in records:
        if records["PrismMesh-clamp"] != records["PrismMesh-default"]:
            raise AssertionError("negative prism subdivisions did not reset to zero")
    return records


def compare_geometry(corpus, expected, actual):
    ref, got = geometry(corpus, expected), geometry(corpus, actual)
    for label, a in ref.items():
        b = got[label]
        if a != b:
            first = next((i for i, (x, y) in enumerate(zip(a, b)) if x != y), min(len(a), len(b)))
            pos = first - first % 4
            raise AssertionError(f"{label} geometry byte {first}: Godot={a[pos:pos+4].hex()} Honk={b[pos:pos+4].hex()}")
    return len(ref)
