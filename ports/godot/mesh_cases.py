"""Compare loaded meshes under all combinations of canvas snapping."""
import struct


def add_polygon_cases(camera):
    for shape in ("concave", "gradient", "uv", "cutout", "faces", "reverse", "rotate", "linear", "offset",
                  "internal", "modulated", "atlas", "instances", "degenerate", "point", "edge", "seam", "mirror"):
        for flags in range(4):
            camera(f"polygon {shape} {flags}", flags, [
                ("position", 1, 1, -1), ("position", 1, 31, 1), ("scale", 1, -1, 1),
                ("position", 1, 27, -2)], f"polygon_{shape}")


def add_reshape_cases(camera):
    # Array setters take another node's current property or an empty array.
    # A vertex word packs the X and Y coordinates in quarter pixels.
    streams = {
        "contour": ("polygon_edit", [
            ("polygon", 1, 3, 0), ("vertex", 1, 4, 42 * 256 + 26), ("faces", 1, 3, 0),
            ("colors", 1, 3, 0), ("colors", 1, 2, 0), ("faces", 1, -1, 0),
            ("polygon", 1, -1, 0), ("polygon", 1, 2, 0), ("colors", 1, -1, 0),
            ("vertex", 2, 0, 14 * 256 + 24), ("polygon-offset", 1, 2, -5)]),
        "sharing": ("polygon_edit", [
            ("texture", 1, 2, 0), ("uv", 1, 2, 0), ("polygon-color", 1, 0x888, 8),
            ("texture", 2, 3, 0), ("texture", 1, 3, 0), ("texture", 2, 4, 0),
            ("texture", 1, -1, 0), ("texture", 2, -1, 0), ("colors", 2, -1, 0),
            ("texture", 1, 4, 0), ("texture", 4, 3, 0)]),
        "hidden": ("polygon_edit", [
            ("visible", 1, 0, 0), ("vertex", 3, 4, 20 * 256 + 46),
            ("polygon", 1, 3, 0), ("uv", 1, 3, 0), ("colors", 1, 3, 0), ("faces", 1, 3, 0),
            ("visible", 1, 1, 0), ("visible", 3, 1, 0), ("position", 3, 0, 12),
            ("vertex", 3, 4, 48 * 256 + 16), ("visible", 3, 0, 0)]),
        "atlas": ("polygon_atlas", [
            ("texture", 1, 2, 0), ("uv-point", 1, 2, 19 * 256 + 17),
            ("uv-offset", 1, -3, 2), ("uv-scale", 1, 3, 5), ("uv-rotation", 1, -3, 0),
            ("uv", 1, -1, 0), ("repeat", 1, 2, 0), ("texture", 1, -1, 0),
            ("polygon-color", 1, 0x482, 6), ("texture", 1, 2, 0)]),
        "internal": ("polygon_faces", [
            ("vertex", 1, 4, 81 * 256 + 32), ("polygon-color", 1, 0x824, 8),
            ("border", 1, 9, 0), ("invert", 1, 1, 0), ("antialiased", 1, 1, 0),
            ("border", 1, 28, 0), ("invert", 1, 0, 0), ("faces", 1, -1, 0),
            ("colors", 1, -1, 0), ("polygon-offset", 1, 11, -8), ("invert", 1, 1, 0)]),
        "instances": ("polygon_instances", [
            ("polygon", 1, 2, 0), ("vertex", 1, 0, 16 * 256 + 10), ("texture", 1, 2, 0),
            ("texture", 2, -1, 0), ("faces", 2, 3, 0), ("faces", 3, -1, 0),
            ("polygon", 3, -1, 0), ("polygon", 3, 1, 0), ("move", 3, 0, 0),
            ("texture", 3, 1, 0), ("uv-rotation", 3, 7, 0)]),
    }
    for label, (path, edits) in streams.items():
        for flags in range(4):
            camera(f"reshape {label} {flags}", flags | 4096, edits, path)


def add_mesh_edits(camera):
    add_reshape_cases(camera)

    # Two signed 16-bit coordinates, in quarter pixels.
    def point(x, y):
        return (x << 16) | (y & 65535)

    strokes = {
        "points": ("line_empty", [
            ("line-add", 2, -1, point(95, 22)), ("line-add", 2, 0, point(12, 24)),
            ("line-add", 2, 1, point(44, 14)), ("line-point", 2, 2, point(49, 81)),
            ("line-remove", 2, 1, 0), ("line-remove", 2, 2, 0), ("line-remove", 2, 0, 0),
            ("line-points", 2, -1, 0), ("line-points", 2, 1, 0), ("line-width", 1, 14, 0),
            ("line-add", 3, 50, point(99, 94)), ("line-add", 3, 3, point(25, 102))]),
        "limits": ("line_sharp", [
            ("line-limit", 1, -2, 0), ("line-joint", 1, 1, 0), ("line-width", 1, 21, 0),
            ("line-joint", 1, 2, 0), ("line-precision", 1, 0, 0), ("line-caps", 1, 2, 2),
            ("line-precision", 1, 12, 0), ("line-aa", 1, 1, 0), ("line-closed", 1, 1, 0),
            ("line-width", 1, -12, 0), ("line-color", 1, 0x842, 7), ("line-width", 1, 30, 0)]),
        "caps": ("line_round", [
            ("line-caps", 1, 0, 1), ("line-caps", 1, 1, 0), ("line-caps", 1, 2, 0),
            ("line-caps", 1, 1, 2), ("line-closed", 1, 1, 0), ("line-remove", 1, 2, 0),
            ("line-remove", 1, 0, 0), ("line-point", 1, 1, point(112, 91)),
            ("line-add", 1, -3, point(-7, 99)), ("line-point", 1, 0, point(56, -9)),
            ("line-closed", 1, 0, 0)]),
        "textures": ("line_edit", [
            ("line-mode", 1, 2, 0), ("texture", 1, 3, 0), ("line-mode", 1, 1, 0),
            ("texture", 2, 6, 0), ("line-mode", 2, 2, 0), ("texture", 1, 4, 0),
            ("line-mode", 1, 0, 0), ("texture", 1, -1, 0), ("texture", 1, 5, 0),
            ("line-mode", 1, 1, 0), ("texture", 2, -1, 0), ("texture", 1, 6, 0)]),
        "resources": ("line_edit", [
            ("line-curve", 1, 2, 0), ("line-gradient", 1, 2, 0), ("line-gradient", 2, -1, 0),
            ("line-curve", 2, -1, 0), ("line-width", 1, 32, 0), ("line-caps", 1, 2, 2),
            ("line-gradient", 2, 1, 0), ("line-curve", 2, 1, 0), ("line-closed", 1, 1, 0),
            ("line-gradient", 1, -1, 0), ("line-curve", 1, -1, 0), ("line-closed", 1, 0, 0)]),
        "hidden": ("line_edit", [
            ("line-point", 6, 1, point(87, 79)), ("line-joint", 6, 2, 0),
            ("line-caps", 6, 1, 2), ("texture", 6, 4, 0), ("visible", 6, 1, 0),
            ("move", 6, 0, 0), ("line-points", 1, 6, 0), ("line-points", 6, -1, 0),
            ("line-points", 2, 1, 0), ("line-point", 1, 1, point(54, 90)),
            ("line-points", 6, 2, 0), ("line-points", 2, -1, 0)]),
        "instances": ("line_instances", [
            ("texture", 1, 2, 0), ("line-point", 1, 0, point(9, 6)), ("line-width", 2, 24, 0),
            ("line-points", 2, 1, 0), ("line-points", 3, -1, 0), ("texture", 2, -1, 0),
            ("line-points", 1, -1, 0), ("line-add", 2, 1, point(43, 26)),
            ("line-points", 3, 2, 0), ("line-closed", 3, 1, 0), ("line-points", 1, 3, 0)]),
    }
    for prop in ("curve", "gradient"):
        op = "line-" + prop
        strokes[prop] = (prop + "_instances", [
            (op, 3, 1, 0), (op, 1, 2, 0), (op, 4, -1, 0), (op, 2, -1, 0),
            (op, 1, 3, 0), (op, 3, -1, 0), (op, 4, 1, 0), ("line-color", 3, 0x841, 8)])
    for label, (path, edits) in strokes.items():
        for flags in range(4):
            camera(f"stroke {label} {flags}", flags | 8192, edits, path)
    add_resource_edits(camera)


def add_resource_edits(camera):
    # Stop colors use four nibbles in eighths. Offsets, values and
    # tangent slopes use signed thirty-seconds.
    streams = {
        "images": ("resource_edit", [
            ("stop-color", 1, 1, 0x8808), ("reverse", 3, 0, 0), ("stop-add", 2, 19, 0x7088),
            ("stop-offset", 4, 1, 23), ("stop-remove", 3, 2, 0), ("interpolation", 1, 1, 0),
            ("interpolation", 2, 2, 1), ("interpolation", 3, 0, 2), ("wait", 1, 0, 0)]),
        "stops": ("gradient_instances", [
            ("stop-color", 4, 0, 0x8408), ("stop-add", 1, 17, 0x8180), ("reverse", 2, 0, 0),
            ("line-gradient", 3, 4, 0), ("line-gradient", 1, -1, 0), ("stop-offset", 3, 1, 10),
            ("stop-remove", 4, 0, 0), ("stop-remove", 3, 1, 0), ("stop-color", 3, 0, 0x8284),
            ("line-gradient", 1, 2, 0), ("reverse", 2, 0, 0)]),
        "ties": ("gradient_partition", [
            ("stop-offset", 1, 1, 24), ("reverse", 1, 0, 0), ("stop-add", 1, 16, 0x8048),
            ("stop-color", 1, 7, 0x8800), ("interpolation", 1, 2, 0), ("stop-remove", 1, 1, 0),
            ("stop-offset", 1, 3, -4), ("stop-offset", 1, 4, 38), ("reverse", 1, 0, 0)]),
        "knots": ("curve_instances", [
            ("knot-value", 4, 1, 9), ("knot-add", 1, 7, 27), ("knot-offset", 4, 1, 27),
            ("line-curve", 3, 1, 0), ("line-curve", 4, 2, 0), ("knot-remove", 3, 2, 0),
            ("knot-offset", 2, 1, 24), ("knot-value", 4, 0, 14),
            # Don't draw through indeterminate baked endpoints between clear and insert.
            ("line-width", 1, 0, 0), ("line-width", 3, 0, 0), ("clear-knots", 1, 0, 0),
            ("knot-add", 3, -8, 47), ("line-width", 1, 16, 0), ("line-width", 3, 16, 0),
            ("knot-add", 1, 43, -4)]),
        "tangents": ("curve_domain", [
            ("left-mode", 1, 1, 1), ("right-mode", 1, 1, 1), ("knot-value", 1, 1, 25),
            ("knot-offset", 1, 2, 6), ("left-tangent", 1, 2, 83), ("right-tangent", 1, 2, -36),
            ("knot-add", 1, 35, 52), ("right-mode", 1, 3, 1), ("knot-remove", 1, 1, 0),
            ("knot-offset", 1, 1, -20)]),
        "bake": ("curve_instances", [
            ("resolution", 1, 1, 0), ("line-width", 4, 16, 0), ("line-width", 1, 16, 0),
            ("resolution", 4, 2, 0), ("knot-value", 1, 3, 20), ("resolution", 1, 1000, 0),
            ("knot-value", 4, 1, 31), ("resolution", 2, 5, 0), ("line-closed", 2, 1, 0)]),
        "reveal": ("curve_instances", [
            ("visible", 1, 0, 0), ("resolution", 4, 1, 0), ("visible", 1, 1, 0),
            ("resolution", 1, 2, 0), ("visible", 0, 0, 0), ("visible", 0, 1, 0),
            ("resolution", 1, 1, 0), ("remove", 1, 0, 0), ("add", 1, 0, 0),
            ("reparent", 4, 3, 1)]),
        "redraw": ("curve_instances", [
            ("resolution", 1, 1, 0), ("knot-count", 1, 4, 0), ("visible", 1, 1, 0),
            ("filter", 1, 0, 0), ("filter", 1, 2, 0), ("repeat", 0, 1, 0),
            ("resolution", 1, 2, 0), ("filter", 0, 1, 0), ("repeat", 1, 1, 0),
            ("resolution", 4, 1, 0), ("reparent", 1, 3, 1)]),
        "unchanged": ("line_edit", [
            ("resolution", 2, 1, 0), ("interpolation", 2, 0, 2), ("visible", 6, 1, 0),
            ("interpolation", 6, 0, 2), ("line-width", 2, 28, 0)]),
        "viewport": ("curve_instances", [
            ("filter", 1, 2, 0), ("repeat", 4, 1, 0), ("resolution", 4, 1, 0),
            ("viewport-filter", 0, 0, 0), ("viewport-repeat", 0, 1, 0),
            ("resolution", 1, 2, 0), ("viewport-repeat", 0, 1, 0), ("viewport-filter", 0, 1, 0)]),
        "empty": ("curve_empty", [
            ("knot-count", 1, 2, 0), ("knot-offset", 1, 1, 27), ("knot-value", 1, 0, 26),
            ("knot-count", 1, 3, 0), ("knot-value", 1, 2, 21), ("knot-count", 1, 1, 0),
            ("line-width", 1, 0, 0), ("clear-knots", 1, 0, 0), ("knot-add", 1, 11, 12),
            ("line-width", 1, 22, 0)]),
        "mixed": ("line_edit", [
            ("line-curve", 1, 6, 0), ("texture", 1, 4, 0), ("knot-value", 6, 0, 27),
            ("stop-color", 2, 0, 0x8808), ("visible", 6, 1, 0), ("stop-offset", 4, 2, 31),
            ("knot-add", 2, 24, 8), ("line-curve", 1, -1, 0), ("reverse", 6, 0, 0),
            ("right-tangent", 6, 0, -24)]),
    }
    for shape in ("shared", "atlas", "single"):
        streams[shape] = ("ramp_" + shape, [
            ("stop-color", 1, 0, 0x8840), ("stop-add", 1, 9, 0x8018), ("reverse", 1, 0, 0),
            ("interpolation", 1, 2, 2), ("stop-offset", 1, 0, 7), ("stop-remove", 1, 1, 0)])
    for label, (path, edits) in streams.items():
        for flags in range(4):
            camera(f"resource-edit {label} {flags}", flags | 16384, edits, path)


def add_line_cases(camera, scene):
    for shape in ("defaults", "sharp", "limit", "bevel", "round", "coarse", "overlap",
                  "reversal", "duplicate", "closed", "loop", "pair", "tile", "stretch",
                  "mirror", "seam", "plain", "atlas", "instances", "empty", "alpha"):
        for flags in range(4):
            camera(f"line {shape} {flags}", flags, [
                ("position", 1, -1, 2), ("position", 1, 31, 1), ("scale", 1, -1, 1),
                ("rotation", 1, -1, 0)], f"line_{shape}")

    # Isolate the two line texture failure modes. Mirroring changes
    # which corner receives the rounded joint weight. Six rows put
    # rounding boundaries between representable normalized coordinates.
    for dx, dy in ((1, 0), (0, -1), (-1, 1), (0, 0)):
        for height in (2, 6):
            samples = bytearray(struct.pack("<III", 5, 2, height))
            samples.extend(bytes.fromhex("FF0000FF 00FF00FF 0000FFFF 000000FF") * (height // 2))
            for j in range(1024):
                x = (j % 32) * 8 + (j // 32) % 8
                y = (j // 32) * 8
                tie = 0.5 if j >= 512 or height == 6 else 0
                u = dx + 0.25 + (x + tie) / 512
                v = dy + (0.5 + (y + tie) / 256) / height
                samples.extend(struct.pack("<ff", u, v))
            scene(f"linear grid {dx} {dy} {height}", [bytes(samples)], filtering=2, repeat=3)

    # Midpoints of consecutive bytes and a full black-to-white ramp
    # exercise sample rounding before multiplication by a tint.
    for width in (2, 256):
        samples = bytearray(struct.pack("<III", 5, width, 1))
        for i in range(width):
            value = i * 255 // (width - 1)
            samples.extend((value, value, value, 255))
        for j in range(1024):
            u = (j % 256 + 1) / 256 if width == 256 else 0.25 + (j % 256) / 512
            samples.extend(struct.pack("<ff", u, 0.5))
        scene(f"linear grid tint {width}", [bytes(samples)], filtering=2, mod=(1, 0.55, 0.125, 1))


def add_gradient_cases(camera):
    shapes = ["defaults", "single", "empty", "repeat", "unsorted", "closed", "textured", "resized",
              "instances", "partition", "lab_bend", "lab_loop"]
    for mode in ("linear", "constant", "cubic"):
        shapes.extend(f"{mode}_{space}" for space in ("srgb", "linear", "oklab"))
    for shape in shapes:
        for flags in range(4):
            camera(f"gradient {shape} {flags}", flags, [
                ("position", 1, 1, 2), ("position", 1, 31, 1), ("scale", 1, -1, 1),
                ("rotation", 1, -1, 0)], f"gradient_{shape}")


def add_curve_cases(camera):
    shapes = ["cubic", "bake1", "bake2", "bake5", "bake1000", "empty", "single",
              "taper", "caps", "stretch", "tile", "boxes", "domain", "duplicate",
              "linear", "resize", "negative", "loop", "bevel", "round", "pinch", "instances",
              "fields", "modes", "moved", "trailing"]
    for shape in shapes:
        for flags in range(4):
            camera(f"curve {shape} {flags}", flags, [
                ("position", 1, 1, 2), ("position", 1, 31, 1), ("scale", 1, -1, 1),
                ("rotation", 1, -1, 0)], f"curve_{shape}")


def add_ramp_cases(camera, playback, tick):
    shapes = [f"{fill}{repeat}" for fill in ("linear", "radial", "square", "conic") for repeat in range(3)]
    shapes.extend(["defaults", "row", "unit", "column", "collapsed", "empty", "single",
                   "placeholder", "null", "step", "lab", "light", "rgba", "hdr",
                   "hdr_row", "hdr_nearest", "atlas", "shared", "polygon", "stroke"])
    def ramp(shape):
        for flags in range(4):
            camera(f"ramp {shape} {flags}", flags, [
                ("position", 1, 12, 13), ("position", 1, 21, 17), ("scale", 1, -1, 1),
                ("rotation", 1, -1, 0)], f"ramp_{shape}")

    for shape in shapes:
        ramp(shape)
    for snap in range(4):
        playback("ramp_frames", "First", snap, [("play", 8, 0, "default"), tick, tick, tick], f" {snap}")
    # Exercise rounding of the same HDR texels at two scales. Both
    # include blended results close to a change in the green byte.
    ramp("scaled")
    ramp("fractional")
    ramp("cancel")
    ramp("rows")
    ramp("center")


def string_bytes(value):
    raw = value.encode()
    return struct.pack("<I", len(raw)) + raw


NAMES = {
    "atlas": {
        "images/crop.TRES": 'Crop "A" \\ B',
        "images/sheet.TrEs": "Sky 🌆",
        "palette.tres": "夕焼け ; # [色]",
    },
    "round": {"width.tres": "Width 🖌"},
    "row": {"row.tscn::g": "A\nB\tC", "row.tscn::t": "Mélange"},
    "players": {"library.tres": "Sunset & sunrise", "library.tres::h": "Second frame"},
    "scalars": {
        f"scalars.tscn::g{i}": value for i, value in enumerate((
            "false", "true", "<null>", "Ink", "-3", "123.2", "0.00125", "0.0", "4", "4.0",
            "1234567890.98765", "1000000000000000.4", "My gradient", "2.0"))
    },
}
NAMES["wrapper"] = NAMES["atlas"] | NAMES["row"]


def name_record(frame, data, offset):
    if not frame.startswith("camera named ") or len(frame.split()) != 4:
        return 0
    names = NAMES[frame.split()[2]]
    expected = b"".join(map(string_bytes, names.values()))
    if data[offset:offset + len(expected)] != expected:
        raise AssertionError(f"wrong resource names for {frame}: {data[offset:offset + len(expected)]!r}")
    return len(expected)


def add_resource_cases(camera, playback, tick):
    for shape in ("hdr", "atlas", "row", "polygon", "shared", "round"):
        for flags in range(4):
            start, end = ((1, 2), (31, 1)) if shape == "round" else ((12, 13), (21, 17))
            camera(f"resource {shape} {flags}", flags, [
                ("position", 1, *start), ("position", 1, *end), ("scale", 1, -1, 1),
                ("rotation", 1, -1, 0)], f"resource_{shape}")
    for snap in range(4):
        playback("resource_frames", "First", snap, [("play", 8, 0, "default"), tick, tick, tick], f" {snap}")
    for shape, names in NAMES.items():
        queries = struct.pack("<I", len(names)) + b"".join(string_bytes("res://named/" + path) for path in names)
        for flags in range(4):
            camera(f"named {shape} {flags}", flags | 64, [
                ("position", 1, 12, 13), ("position", 1, 21, 17), ("scale", 1, -1, 1),
                ("rotation", 1, -1, 0)], f"named/{shape}", queries)


def add_material_cases(camera):
    strip = [("position", 1, 12, 13), ("position", 1, 21, 17),
             ("scale", 1, -1, 1), ("rotation", 1, -1, 0)]
    cases = {
        "blend": strip, "light": strip, "shared": strip,
        "inherit": [("reparent", 2, 4, 1), ("reparent", 3, 0, 1),
                    ("reparent", 3, 1, 1), ("y-sort", 0, 0, 0)],
        "layer": [("layer", 2, -1, 0), ("layer", 2, 2, 0),
                  ("visible", 6, 0, 0), ("layer-offset", 2, 4, -3)],
        "order": [("z", 3, 4, 0), ("z", 2, 2, 0),
                  ("visible", 1, 0, 0), ("z", 4, -6, 0)],
    }
    for shape, edits in cases.items():
        for flags in range(4):
            camera(f"material {shape} {flags}", flags, edits, f"material/{shape}")


def check_meshes(corpus, ref, stride):
    # A missing dependency can yield a valid but blank scene in Godot.
    # Every external graph must also match the embedded version frame by frame.
    indices = {name: i for i, name in enumerate(corpus)}

    def check_images(kind, label, flags, pattern):
        start = indices[f"camera {kind} {label} {flags}"]
        images = [ref[j * stride + 32:(j + 1) * stride] for j in range(start, start + len(pattern))]
        observed = "".join(chr(65 + images.index(image)) for image in images)
        if observed != pattern:
            raise AssertionError(f"unexpected {kind} changes {label} {flags}: {observed}")

    for flags in range(4):
        # Check the oracle exercised the setters. A hidden edit should
        # appear on reveal, and clearing a contour must remove its pixels.
        for label, pattern in {
            "contour": "ABCDEDCHIAKL" if flags & 2 else "ABCCECCHIAKL",
            "sharing": "ABCDEFGHIJKL",
            "hidden": "ABBBBBBHIJKH",
            "atlas": "ABCDEFGHIJK",
            "internal": "ABBBEEGBIIKL",
            "instances": "ABCDEFGHIIKL",
        }.items():
            check_images("reshape", label, flags, pattern)
        for label, pattern in {
            "points": "ABCDEFGAAJJLM",
            "limits": "ABBDEDDHHJKKM",
            "caps": "ABCDEFGHIJKL",
            "textures": "ABBDEFGHIJKAA",
            "resources": "ABCDEFGHIJKLM",
            "hidden": "AAAAAFGHIJKLM",
            "instances": "ABCDEFGHIJKL",
            "curve": "ABCDEFGHI",
            "gradient": "ABCDEFGHI",
        }.items():
            check_images("stroke", label, flags, pattern)
        # Resolution changes alone leave cached strokes alone. Later edits
        # must still update users of the same resource, including textures.
        for label, pattern in {
            "images": "ABCDEFGHII",
            "stops": "ABCDEFGHIJKL",
            "ties": "ABCDEFGHIJ",
            "knots": "ABBBEFFFIJKKKNOP" if flags & 2 else "ABBBEFGGIJKKKNOP",
            "tangents": "ABBDEEGHHJK" if flags & 2 else "ABCDEEGHHJK",
            "bake": "AACDDFFFFJ" if flags & 2 else "AACDDFFHHJ",
            "reveal": "ABBDDFGGIJK",
            "redraw": "AAAAAFGGIJJI",
            "unchanged": "AAADDF",
            "viewport": "AAAAEFFFI",
            "empty": "AAADDFGAAAK",
            "mixed": "ABCDEFGHIJJ" if flags & 2 else "ABCDEFGHIJK",
            "shared": "ABCDEFG",
            "atlas": "ABCDEFG",
            "single": "ABCDEFG",
        }.items():
            check_images("resource-edit", label, flags, pattern)
        for shape, pattern in (("blend", "01234"), ("light", "01234"), ("shared", "01234"),
                               ("inherit", "01200"), ("layer", "01034"), ("order", "01234")):
            start = indices[f"camera material {shape} {flags}"]
            images = [ref[j * stride + 32:(j + 1) * stride] for j in range(start, start + 5)]
            if "".join(str(images.index(p)) for p in images) != pattern:
                raise AssertionError(f"unexpected material edit sequence {shape} {flags}")
            if shape in ("blend", "light"):
                row = images[0][16 * 32 * 4:]
                bars = [row[x * 4:x * 4 + 4] for x in range(3, 32, 5)]
                if len(set(bars)) != 6:
                    raise AssertionError(f"missing material modes {shape} {flags}")
                if shape == "blend":
                    mix, add, sub, mul, premul, replace = bars
                    if not (add[3] > mix[3] == premul[3] > row[3] > sub[3] > mul[3]
                            and premul[0] > mix[0] and replace == bytes([95, 63, 31, 127])):
                        raise AssertionError("unexpected canvas blend factors")
                elif bars[2] != row[:4] or bars[3][3] or bars[4][3] != row[3] or bars[5] != bytes([95, 63, 31, 0]):
                    raise AssertionError("lost light-only RGB or alpha")
    for i, frame in enumerate(corpus):
        if frame.startswith("camera named ") and len(frame.split()) == 4:
            if not any(ref[i * stride + 35:(i + 1) * stride:4]):
                raise AssertionError(f"empty named scene {frame}")
        if frame.startswith(("camera resource ", "playback First (resource_frames)")):
            embedded = frame.replace("resource round", "curve round").replace("resource", "ramp")
            j = indices[embedded]
            if ref[i * stride:(i + 1) * stride] != ref[j * stride:(j + 1) * stride]:
                raise AssertionError(f"external resources differ from {embedded}")
    ramps = {}
    curves = {}
    gradients = {}
    for i, frame in enumerate(corpus):
        if frame.startswith("camera ramp ") and len(frame.split()) == 4:
            pixels = ref[i * stride + 32:(i + 1) * stride]
            if not any(pixels[3::4]):
                raise AssertionError(f"empty gradient texture {frame}")
            if frame.endswith(" 0"):
                ramps[frame.split()[2]] = pixels
        if frame.startswith("camera curve ") and len(frame.split()) == 4:
            pixels = ref[i * stride + 32:(i + 1) * stride]
            if any(pixels[3::4]) == frame.startswith("camera curve empty "):
                raise AssertionError(f"unexpected curve coverage {frame}")
            if frame.endswith(" 0"):
                curves[frame.split()[2]] = pixels
        if frame.startswith("camera gradient ") and len(frame.split()) == 4:
            pixels = ref[i * stride + 32:(i + 1) * stride]
            if not any(pixels[3::4]):
                raise AssertionError(f"empty gradient fixture {frame}")
            if frame.endswith(" 0"):
                gradients[frame.split()[2]] = pixels
        if frame.startswith("camera polygon ") and len(frame.split()) == 4:
            pixels = ref[i * stride + 32:(i + 1) * stride]
            if not any(pixels[3::4]):
                raise AssertionError(f"empty polygon fixture {frame}")
            if frame.startswith("camera polygon gradient ") and len(set(pixels[::4])) < 20:
                raise AssertionError(f"missing vertex color interpolation {frame}")
        if frame.startswith("camera line ") and len(frame.split()) == 4:
            pixels = ref[i * stride + 32:(i + 1) * stride]
            empty = frame.startswith("camera line empty ")
            if any(pixels[3::4]) == empty:
                raise AssertionError(f"unexpected line coverage {frame}")
        if frame.startswith("linear grid "):
            pixels = ref[i * stride + 32:(i + 1) * stride]
            if min(pixels[3::4]) != 255 or len(set(pixels[::4])) < 100:
                raise AssertionError(f"missing linear samples {frame}")
    if ramps:
        for name, x, y in (("cancel", 15, 15), ("rows", 16, 16), ("center", 15, 15)):
            if ramps[name][(y * 32 + x) * 4] != 64:
                raise AssertionError(f"lost HDR contribution in {name}")
        for snap in range(4):
            i = corpus.index(f"playback First (ramp_frames) {snap}")
            a, b, c, d, e = (ref[j * stride + 32:(j + 1) * stride] for j in range(i, i + 5))
            # At 8 fps the first tick reaches progress 1 on frame zero.
            # The next tick emits frame_changed and switches to the HDR image.
            if a != b or a != c or a == d or a != e:
                raise AssertionError("gradient animation did not alternate byte and HDR frames")
        shapes = {ramps[f"{fill}{mode}"] for fill in ("linear", "radial", "square") for mode in range(3)}
        # Conic offsets already cover one turn, so repeat does not change this image.
        if len(shapes) != 9 or ramps["conic0"] in shapes or len({ramps[f"conic{m}"] for m in range(3)}) != 1:
            raise AssertionError("missing gradient fill or repeat modes")
        if ramps["hdr"] == ramps["rgba"] or len(set(ramps["hdr"][::4])) < 100:
            raise AssertionError("missing HDR interpolation")
    if curves:
        if len({curves[k] for k in ("bake1", "bake2", "bake5", "cubic", "domain")}) != 5:
            raise AssertionError("missing curve resolution or domain effects")
        if len({curves[k] for k in ("fields", "modes", "moved", "trailing")}) != 4:
            raise AssertionError("missing distinct curve field edits")
    if gradients:
        for mode in ("linear", "constant", "cubic"):
            images = {gradients[f"{mode}_{space}"] for space in ("srgb", "linear", "oklab")}
            if len(images) != (1 if mode == "constant" else 3):
                raise AssertionError(f"unexpected {mode} gradient color spaces")
        if len({gradients[f"{mode}_srgb"] for mode in ("linear", "constant", "cubic")}) != 3:
            raise AssertionError("missing gradient interpolation modes")
