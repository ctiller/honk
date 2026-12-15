"""Canvas light membership, layer selection and material interaction."""
import struct
import zlib


def add_lighting_cases(camera):
    for snap in (0, 3):
        def lights(label, edits, path="directional"):
            camera(f"lighting {label} {snap}", snap, edits, path)

        lights("single", [
            ("rotation", 11, 12, 0), ("position", 11, -48, 83), ("energy", 11, 0, 0),
            ("energy", 11, 12, 0), ("light-color", 11, 0x481, 2),
            ("light-blend", 11, 1, 0), ("light-blend", 11, 2, 0),
            ("visible", 5, 0, 0), ("light-enabled", 11, 0, 0)])
        lights("layers", [
            ("light-layers", 11, 0, 2), ("light-layers", 11, -2, -1),
            ("light-layers", 11, -1, -2), ("layer", 6, -1, 0), ("light-layers", 11, -1, 0),
            ("layer", 8, 1, 0), ("light-layers", 11, -2, 2), ("visible", 10, 0, 0),
            ("visible", 10, 1, 0), ("reparent", 10, 6, 0), ("visible", 6, 0, 0)])
        lights("order", [
            ("light-enabled", 12, 1, 0), ("move", 12, 0, 0),
            ("remove", 11, 0, 0), ("add", 11, 10, 0),
            ("light-blend", 11, 1, 0), ("light-color", 12, 0x808, 4),
            ("light-blend", 12, 0, 0), ("visible", 11, 0, 0),
            ("remove", 10, 0, 0), ("visible", 11, 1, 0), ("add", 10, 0, 0)])
        lights("limit", [
            ("light-enabled", 10, 0, 0), ("light-enabled", 10, 1, 0),
            ("light-layers", 9, 1, 1), ("visible", 2, 0, 0), ("visible", 2, 1, 0),
            ("remove", 2, 0, 0), ("add", 2, 0, 0), ("light-enabled", 3, 0, 0)
        ], "directional_limit")


def check_lights(frames, ref, stride):
    samples = {}
    for i, name in enumerate(frames):
        if not name.startswith("camera lighting "):
            continue
        words = name.split()
        start = i * stride + 32
        pixels = ref[start:start + 4096]

        def card(x, y):
            return b"".join(pixels[p:p + 32] for p in range(128*y + x*4, 128*(y+8) + x*4, 128))

        key = words[2], int(words[3])
        row = samples.setdefault(key, [])
        row.append(tuple(card(x, y) for x, y in ((0, 0), (8, 0), (16, 0), (24, 0), (0, 8), (0, 16))))
    for snap in (0, 3):
        single = samples["single", snap]
        if single[0] != single[1] or single[1] != single[2] or len({v[1] for v in single}) != 1:
            raise AssertionError("lighting changed with direction, position or unshaded material")
        if any(len({v[c] for v in single[4:8]}) != 4 for c in (0, 2, 3)):
            raise AssertionError("color, subtract and mix must affect solid, light-only and textured draws")
        if any(single[3][2]) or not any(single[0][2]) or single[7][2] != single[8][2]:
            raise AssertionError("light-only should respond to energy and ignore modulation")
        layers = samples["layers", snap]
        dark, bright = layers[3], layers[7]
        if dark[4] == bright[4] or dark[5] == bright[5] or dark[0] == bright[0]:
            raise AssertionError("empty and inclusive layer ranges gave the same light")
        if layers[1][4:] != (bright[4], dark[5]) or layers[2][4:] != (dark[4], bright[5]):
            raise AssertionError("one-sided layer ranges")
        if layers[8] != dark or layers[9] != bright or layers[10] != bright or layers[11][0] != dark[0]:
            raise AssertionError("light rig visibility or reparenting")
        order = samples["order", snap]
        if order[1] != order[2] or order[1][0] == order[4][0] or order[7] != order[11]:
            raise AssertionError("light blending must follow entry order across moves and re-entry")
        limit = samples["limit", snap]
        if limit[0] != limit[1] or len(set(limit[:5])) != 3 or limit[0] != limit[2]:
            raise AssertionError("ninth light or layer filtering before the limit")
        if limit[4] != limit[6] or limit[6] != limit[7] or limit[3] != limit[5]:
            raise AssertionError("light selection after hiding and removing")


def add_points(camera):
    # Rotating a linear light over the light-only floor puts sample
    # weights on opposite sides of a rounding boundary on the two GPUs.
    camera("point precision 2", 2, [
        ("light-enabled", 7, 1, 0), ("filter", 0, 1, 0), ("filter", 0, 2, 0),
        ("light-blend", 7, 0, 0), ("scale", 6, 2, 1), ("rotation", 6, -3, 0),
        ("light-offset", 6, -7, 3), ("light-offset", 6, -3, -8), ("scale", 6, 1, 1),
        ("visible", 6, 1, 0), ("light-color", 6, 0x881, 8), ("rotation", 7, -7, 0)
    ], "point")
    for snap in (0, 3):
        def point(label, edits, path="point"):
            camera(f"point {label} {snap}", snap, edits, path)

        point("motion", [
            ("position", 6, -8, 4), ("light-offset", 6, 0, -8), ("light-scale", 6, 8, 0),
            ("position", 5, 22, 14), ("rotation", 5, 3, 0), ("scale", 6, 2, 1),
            ("position", 5, -50, -40), ("light-enabled", 6, 0, 0)])
        point("surface", [
            ("light-blend", 6, 1, 0), ("light-blend", 6, 2, 0), ("energy", 6, 0, 0),
            ("light-blend", 6, 0, 0), ("light-color", 6, 0x882, 2), ("energy", 6, 8, 0),
            ("visible", 11, 1, 0), ("texture", 6, 7, 0), ("texture", 6, -1, 0),
            ("texture", 6, 11, 0)])
        point("alpha", [
            ("texture", 6, 13, 0), ("energy", 6, 0, 0), ("energy", 6, 8, 0),
            ("light-color", 6, 0x842, 0), ("light-color", 6, 0x842, 8),
            ("light-blend", 6, 2, 0), ("filter", 0, 2, 0), ("light-scale", 6, 12, 0),
            ("light-enabled", 6, 0, 0)])
        point("range", [
            ("light-cull", 6, 2, 0), ("light-mask", 1, 3, 0), ("light-mask", 2, 1, 0),
            ("light-cull", 6, 3, 0), ("light-z", 6, 1, 2), ("z", 1, 1, 0),
            ("z", 2, 3, 0), ("light-z", 6, 0, 0), ("light-z", 6, -1, 3),
            ("light-layers", 6, 0, 3), ("light-layers", 6, 3, 3)])
        point("stack", [
            ("light-enabled", 8, 1, 0), ("light-enabled", 7, 1, 0),
            ("move", 7, 0, 0), ("remove", 6, 0, 0), ("add", 6, 5, 0),
            ("light-blend", 7, 1, 0), ("visible", 5, 0, 0), ("visible", 5, 1, 0),
            ("remove", 5, 0, 0), ("add", 5, 0, 0)])
        point("filter", [
            ("filter", 0, 2, 0), ("filter", 1, 1, 0), ("light-offset", 6, -1, 3),
            ("filter", 1, 2, 0), ("texture", 6, 7, 0), ("light-scale", 6, 16, 0),
            ("light-scale", 6, 8, 0), ("filter", 0, 1, 0)])
        point("camera", [
            ("enabled", 12, 1, 0), ("position", 12, 20, 12), ("zoom", 12, 8, 8),
            ("light-layers", 6, 0, 3), ("reparent", 5, 9, 0), ("layer-offset", 9, 4, 0),
            ("visible", 9, 0, 0), ("visible", 9, 1, 0), ("reparent", 5, 0, 0)])
        point("limit", [
            ("light-enabled", 17, 0, 0), ("light-enabled", 17, 1, 0),
            ("position", 2, 28, 8), ("position", 2, 8, 8), ("light-cull", 3, 2, 0),
            ("light-z", 4, 2, 3), ("light-layers", 5, 2, 2), ("remove", 6, 0, 0),
            ("add", 6, 0, 0)], "point_limit")


def check_points(frames, views, ref, stride):
    samples = {}
    for i, name in enumerate(frames):
        if not name.startswith("camera point "):
            continue
        words = name.split()
        expected = 12 if words[2] == "camera" and len(words) > 4 else -1
        if struct.unpack_from("<i", views[name])[0] != expected:
            raise AssertionError(f"unexpected point-light camera in {name}")
        start = i * stride + 32
        pixels = ref[start:start + 4096]

        def box(x, y, w, h):
            left = y*128 + x*4
            return b"".join(pixels[p:p + 4*w] for p in range(left, left + 128*h, 128))

        row = samples.setdefault((words[2], int(words[3])), [])
        row.append((box(0, 0, 32, 16), box(0, 16, 24, 16), box(24, 16, 8, 8), box(24, 24, 8, 8)))
    precision = samples["precision", 2]
    if precision[9] == precision[8] or precision[9] != precision[10] or precision[11][1] == precision[10][1]:
        raise AssertionError("rotated linear light or floor color unchanged")
    for snap in (0, 3):
        motion = samples["motion", snap]
        if len(set(motion)) != 8 or motion[-1] != motion[-2] or len({s[2] for s in motion}) != 1:
            raise AssertionError("point transform, viewport culling or unshaded material")
        surface = samples["surface", snap]
        if len(set(surface[:5])) != 5 or surface[4] != surface[5] or surface[7] != surface[10]:
            raise AssertionError("point blend, energy or shared texture restoration")
        if any(surface[9][1]) or not any(surface[4][1]) or surface[8][1] == surface[7][1]:
            raise AssertionError("light-only alpha should use texture coverage even at zero energy")
        alpha = samples["alpha", snap]
        if set(alpha[1][1][3::4]) != {0, 25, 26, 255} or alpha[2] != alpha[4] or alpha[2] == alpha[9]:
            raise AssertionError("texture alpha and light color alpha must be independent")
        if len(set(alpha[5:9])) != 4:
            raise AssertionError("point texture alpha must respond to blend, filtering and scale")
        ranges = samples["range", snap]
        lit, dark = ranges[0], ranges[8]
        if lit[0] == dark[0] or lit[1] == dark[1] or lit[3] == ranges[10][3]:
            raise AssertionError("point light ranges must affect world and overlay")
        if not all(ranges[i] == lit for i in (2, 4, 6, 9)) or ranges[1] != ranges[5] or ranges[3] != ranges[7]:
            raise AssertionError("item masks and final Z should isolate matching receivers")
        if ranges[11][:3] != dark[:3] or ranges[11][3] != ranges[10][3]:
            raise AssertionError("point layer bounds")
        stack = samples["stack", snap]
        if len(set(stack[:3])) != 3 or stack[2] != stack[3] or stack[2] == stack[5]:
            raise AssertionError("directional and point order across move and re-entry")
        if stack[6] != stack[8] or stack[6] != stack[10] or stack[7] != stack[9]:
            raise AssertionError("removal and hiding the rig must agree")
        filt = samples["filter", snap]
        if filt[0][0] != filt[2][0] or filt[1][1] != filt[2][1] or filt[3][0] == filt[4][0]:
            raise AssertionError("light filtering should follow the receiving item")
        camera = samples["camera", snap]
        if camera[0] != camera[1] or len(set(camera[1:7])) != 6 or camera[6] != camera[8]:
            raise AssertionError("point projection across camera and canvas changes")
        limit = samples["limit", snap]
        if len(set(limit[:3])) != 1 or limit[3] == limit[4] or limit[3] != limit[5]:
            raise AssertionError("the sixteenth point light should replace a culled light")
        if len(set(limit[5:9])) != 4 or limit[7] != limit[9]:
            raise AssertionError("Z, layer and tree changes at the point light limit")


def write_maps(work, chunk):
    def png(name, size, pixels):
        raw = b"".join(b"\0" + pixels[i:i+size*4] for i in range(0, len(pixels), size*4))
        header = struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)
        (work / "art" / name).write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header)
                                          + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b""))

    png("stone.png", 8, bytes([128, 128, 128, 255]) * 64)
    png("gloss.png", 4, b"".join(bytes((r, g, b, a)) for a in (255, 32, 128, 192)
                                for r, g, b in ((255, 255, 255), (255, 0, 0), (0, 255, 0), (0, 0, 255))))
    # Include equal XY pairs with different blue, diagonal and out-of-disk values.
    xy = [(128, 128), (230, 128), (128, 230), (25, 128), (128, 25), (51, 51), (204, 51),
          (204, 204), (51, 204), (255, 255), (255, 0), (0, 0), (0, 255), (128, 128), (128, 230), (230, 128)]
    png("directions.png", 4, b"".join(bytes((x, y, i*17, 255)) for i, (x, y) in enumerate(xy)))


def add_mapped_lights(camera):
    # Combined lights put a channel at the framebuffer rounding boundary.
    camera("normal rounding 1", 1025, [
        ("light-enabled", 7, 1, 0), ("filter", 0, 2, 0), ("light-height", 7, 89, 0),
        ("filter", 1, 1, 0), ("rotation", 6, 9, 0), ("energy", 7, 7, 0)], "normals")
    camera("normal rounding 3", 1027, [
        ("light-enabled", 7, 1, 0), ("filter", 0, 2, 0), ("light-color", 7, 2183, 8), ("light-color", 6, 1542, 2),
        ("flip", 2, 0, 1), ("position", 7, 9, 2), ("rotation", 6, 6, 0),
        ("rotation", 7, -5, 0), ("filter", 0, 1, 0)], "normals")
    for snap in (0, 3):
        def run(label, edits):
            camera(f"normal {label} {snap}", 1024 | snap, edits, "normals")

        run("sun", [
            ("light-height", 6, 0, 0), ("light-height", 6, 8, 0), ("light-height", 6, 2, 0),
            ("rotation", 6, 4, 0), ("scale", 6, 2, -2), ("light-enabled", 6, 0, 0),
            ("light-enabled", 6, 1, 0), ("light-blend", 6, 2, 0)])
        run("axes", [
            ("mirror", 1, 1, 0), ("mirror", 1, 1, 1), ("flip", 2, 0, 1),
            ("flip", 2, 1, 1), ("rotation", 1, 3, 0), ("scale", 1, -2, 1),
            ("reparent", 1, 9, 1), ("scale", 9, 2, 1), ("rotation", 9, -2, 0)])
        run("point", [
            ("light-enabled", 6, 0, 0), ("light-enabled", 7, 1, 0),
            ("light-height", 7, 0, 0), ("light-height", 7, 128, 0),
            ("position", 7, 4, 12), ("light-offset", 7, 10, 0),
            ("light-enabled", 6, 1, 0), ("light-blend", 7, 2, 0), ("light-cull", 7, 0, 0)])
        run("maps", [
            ("normal-map", 1, -1, 0), ("normal-map", 2, 8, 0), ("normal-map", 4, 8, 0),
            ("normal-map", 3, 12, 0), ("normal-map", 1, 8, 0),
            ("texture", 2, 4, 0), ("normal-map", 4, -1, 0), ("texture", 2, 1, 0)])
        run("samplers", [
            ("canvas-filter", 1, 2, 0), ("normal-map", 3, -1, 0), ("normal-map", 2, 8, 0),
            ("filter", 1, 2, 0), ("canvas-filter", 3, 1, 0), ("normal-map", 2, 12, 0),
            ("normal-map", 1, 8, 0), ("normal-map", 4, 8, 0), ("filter", 0, 2, 0)])
        run("view", [
            ("enabled", 11, 1, 0), ("zoom", 11, 6, 6), ("light-enabled", 7, 1, 0),
            ("light-layers", 6, 0, 2), ("light-layers", 7, 0, 2),
            ("reparent", 1, 10, 0), ("layer-offset", 10, 4, 5),
            ("reparent", 6, 10, 0), ("rotation", 10, 2, 0), ("visible", 10, 0, 0)])
    for snap in (0, 3):
        camera(f"normal fallback {snap}", 1024 | snap, [
            ("normal-map", 1, -1, 0), ("normal-map", 2, 6, 0),
            ("stretch", 2, 1, 0), ("stretch", 2, 6, 0), ("stretch", 2, 0, 0),
            ("mirror", 1, 1, 0), ("repeat", 1, 2, 0), ("filter", 0, 2, 0),
            ("region", 1, 1, 0), ("region-size", 1, 8, 8), ("filter-clip", 1, 1, 0)], "normal_fallback")
    add_specular(camera)
    # The two profiles round differently at diffuse-only boundaries.
    camera("normal red 0", 1024, [
        ("filter", 0, 2, 0), ("light-enabled", 7, 1, 0), ("energy", 6, 7, 0),
        ("light-color", 7, 3266, 3), ("light-height", 7, 97, 0),
        ("position", 7, 22, 13), ("rotation", 6, -7, 0)], "normals")
    camera("normal blue 0", 1024, [
        ("filter", 0, 2, 0), ("light-enabled", 7, 1, 0), ("light-color", 7, 3568, 8),
        ("light-height", 7, 60, 0), ("rotation", 6, 19, 0), ("energy", 6, 9, 0),
        ("light-height", 6, 6, 0), ("position", 7, 15, 25)], "normals")


def check_mapped_lights(frames, views, ref, stride):
    check_specular(frames, views, ref, stride)
    samples = {}
    for i, name in enumerate(frames):
        if not name.startswith("camera normal "):
            continue
        words = name.split()
        camera = 11 if words[2] == "view" and len(words) > 4 else -1
        trace = views[name]
        expected = list(range(7)) if words[2] == "fallback" else [*range(10), 11, 12]
        if len(trace) != 80 + 20*len(expected) or struct.unpack_from("<i", trace)[0] != camera:
            raise AssertionError(f"unexpected normal map camera in {name}")
        ids = [item[0] for item in struct.iter_unpack("<5I", trace[80:])]
        if struct.unpack_from("<3I", trace, 68) != (1, 0, len(expected)) or ids != expected:
            raise AssertionError(f"missing normal map sampler records in {name}")
        start = i * stride + 32
        pixels = ref[start:start + 4096]

        def quadrant(left):
            return b"".join(pixels[p:p+64] for p in range(left, left + 2048, 128))

        row = samples.setdefault((words[2], int(words[3])), [])
        row.append(tuple(map(quadrant, (0, 64, 2048, 2112))))
    for snap in (1, 3):
        pair = samples["rounding", snap]
        if pair[-2][0] == pair[-1][0] or pair[0] == pair[1]:
            raise AssertionError("precision cases need both lights and a visible final edit")
    for key in ("red", "blue"):
        pair = samples[key, 0]
        if pair[1] == pair[2] or pair[-1] == pair[-2]:
            raise AssertionError(f"missing diffuse rounding boundary in {key}")
    for snap in (0, 3):
        fallback = samples["fallback", snap]
        region, scaled, polygon, _ = fallback[0]
        if region == scaled or scaled != polygon or fallback[2] != fallback[0] or len(set(fallback[1][:3])) != 1:
            raise AssertionError("white fallback uses one-pixel source regions and shared normal edits")
        if fallback[3][1] in (region, scaled) or fallback[4][1] != region or fallback[5] != fallback[0]:
            raise AssertionError("tile and covered UVs must use the white image extent")
        if len({s[0] for s in fallback[5:10]}) != 5 or fallback[10] != fallback[8] or fallback[11] == fallback[10]:
            raise AssertionError("flipped, repeated and clipped white fallback regions")
        sun = samples["sun", snap]
        sprite, card, mesh, flat = sun[0]
        colors = [sprite[p:p+4] for row in range(0, 1024, 256) for p in range(row, row+64, 16)]
        if len(set(colors)) < 5 or any(colors[a] != colors[b] for a, b in ((0, 13), (1, 15), (2, 14))):
            raise AssertionError("reconstruct normal Z from red and green, ignoring blue")
        if sprite != card or sprite != mesh or flat == sprite or any(s[3] != flat for s in sun[:6]):
            raise AssertionError("only mapped draws should respond to direction and height")
        if len(set(sun[:7])) != 7 or sun[5] != sun[7] or sun[8][3] == flat:
            raise AssertionError("direction, height, switching and blend mode")
        axes = samples["axes", snap]
        if len(set(axes)) != 10 or axes[2][0] != axes[4][1] or any(s[2:] != (mesh, flat) for s in axes):
            raise AssertionError("local flips and inherited transforms must isolate receivers")
        point = samples["point", snap]
        if len(set(point[:6])) != 6 or point[5] != point[6] or point[9] != point[0]:
            raise AssertionError("point height, position and independent texture offset")
        if len({s[3] for s in point[2:7]}) != 1 or len(set(point[6:9])) != 3:
            raise AssertionError("flat point control or mixed lighting")
        maps = samples["maps", snap]
        if maps[1] != (flat,)*4 or maps[2] != maps[0] or maps[3] != (sprite,)*4 or maps[4][0] == sprite:
            raise AssertionError("shared channel clearing and replacement")
        if maps[3] != maps[5] or maps[5] != maps[6] or maps[7] != (sprite, flat, sprite, flat) or maps[8] != maps[0]:
            raise AssertionError("normal maps must follow texture handles")
        modes = samples["samplers", snap]
        if modes[0] != modes[1] or modes[2] != maps[1] or modes[3][0] in (sprite, flat):
            raise AssertionError("replacing the channel should invalidate cached sampling")
        if modes[3] != modes[4] or modes[4] != modes[5] or modes[7] != modes[0] or modes[9][3] != modes[3][0]:
            raise AssertionError("wrapper and inherited filtering")
        view = samples["view", snap]
        if view[0] != view[1] or len(set(view[1:4])) != 3 or view[5][1:] != view[6][1:]:
            raise AssertionError("camera and canvas layer selection")
        if view[6] == view[7] or view[7] != view[8] or view[8] == view[9] or any(view[10][0]):
            raise AssertionError("layer movement, light reparenting and visibility")


def add_specular(camera):
    for snap in (0, 3):
        def run(label, edits):
            camera(f"specular {label} {snap}", 3072 | snap, edits, "specular")

        run("tint", [
            ("specular-color", 1, 0x346, 8), ("specular-color", 2, 0x008, 8),
            ("specular-color", 3, 0x080, 8), ("specular-color", 1, 0x800, 8),
            ("specular-color", 2, 0x000, 8), ("specular-color", 2, 0x888, 8),
            ("specular-color", 1, 0xF9B, 2), ("specular-color", 3, 0x346, 2)])
        run("shine", [
            ("shininess", 1, 0, 0), ("shininess", 2, -128, 0), ("shininess", 3, 128, 0),
            ("shininess", 1, 512, 0), ("shininess", 1, 768, 0), ("shininess", 2, 1022, 0),
            ("shininess", 3, 1023, 0), ("shininess", 2, 1024, 0), ("shininess", 2, 1152, 0),
            ("shininess", 1, 256, 0)])
        run("images", [
            ("specular-map", 1, -1, 0), ("specular-map", 3, 10, 0), ("specular-map", 2, 8, 0),
            ("specular-map", 1, 9, 0), ("normal-map", 2, -1, 0), ("specular-map", 1, -1, 0),
            ("shininess", 2, 512, 0), ("normal-map", 1, 8, 0), ("normal-map", 4, 8, 0),
            ("texture", 2, 4, 0), ("specular-map", 4, -1, 0), ("texture", 2, 1, 0)])
        run("point", [
            ("light-enabled", 7, 1, 0), ("light-enabled", 6, 0, 0),
            ("light-height", 7, 96, 0), ("specular-map", 2, -1, 0), ("shininess", 3, 384, 0),
            ("position", 7, 5, 9), ("light-blend", 7, 2, 0), ("light-enabled", 6, 1, 0),
            ("light-blend", 7, 1, 0), ("light-blend", 6, 2, 0), ("light-enabled", 7, 0, 0)])
        run("filter", [
            ("canvas-filter", 1, 2, 0), ("specular-map", 2, 9, 0), ("shininess", 3, 257, 0),
            ("specular-color", 2, 0x346, 1), ("specular-map", 2, -1, 0),
            ("specular-map", 1, 9, 0), ("filter", 1, 2, 0), ("mirror", 1, 1, 1),
            ("flip", 2, 1, 1), ("rotation", 6, 3, 0), ("light-height", 6, 6, 0)])
    # Keep the rounding boundaries exposed by mixed-light edits, with
    # both direct and reflected texture coordinates.
    camera("specular colored 1", 3073, [
        ("light-enabled", 7, 1, 0), ("filter", 0, 2, 0), ("shininess", 2, 762, 0),
        ("light-color", 7, 1622, 3)], "specular")
    camera("specular neutral 1", 3073, [
        ("light-enabled", 7, 1, 0), ("filter", 0, 2, 0), ("visible", 6, 0, 0),
        ("position", 7, 18, 25), ("normal-map", 1, 10, 0), ("light-height", 7, 37, 0)], "specular")
    camera("specular energy 3", 3075, [
        ("light-enabled", 7, 1, 0), ("filter", 0, 2, 0), ("energy", 6, 7, 0)], "specular")
    camera("specular mix 1", 3073, [
        ("light-enabled", 7, 1, 0), ("filter", 0, 2, 0), ("shininess", 1, 140, 0),
        ("filter", 1, 1, 0), ("light-blend", 6, 1, 0), ("rotation", 7, -8, 0),
        ("light-blend", 7, 2, 0)], "specular")
    camera("specular atlas 0", 3072, [
        ("canvas-filter", 1, 2, 0), ("specular-map", 1, 6, 0), ("specular-map", 1, 4, 0),
        ("canvas-filter", 1, 1, 0), ("normal-map", 1, 5, 0), ("normal-map", 1, 3, 0),
        ("normal-map", 1, 5, 0), ("specular-map", 1, 6, 0)], "specular_atlas")
    camera("specular center 0", 3072, [
        ("light-enabled", 6, 0, 0), ("light-enabled", 7, 1, 0), ("light-height", 7, 0, 0),
        ("position-half", 7, 1, 1), ("shininess", 1, 768, 0), ("light-height", 7, 1, 0),
        ("light-height", 7, 0, 0), ("shininess", 2, 256, 0), ("position-half", 7, 11, 7),
        ("position-half", 7, 33, 1), ("position-half", 7, 1, 33)], "specular")


def check_specular(frames, views, ref, stride):
    samples = {}
    for i, name in enumerate(frames):
        if not name.startswith("camera specular "):
            continue
        words = name.split()
        trace = views[name]
        if words[2] == "atlas":
            expected = [(5, 6), (5, 6), (5, 6), (5, 4), (5, 4), (5, 4), (3, 4), (5, 4), (5, 6)]
            row = samples.setdefault(("atlas", 0), [])
            if len(trace) != 256 or struct.unpack_from("<IIii", trace, 220) != (1, 1, *expected[len(row)]):
                raise AssertionError(f"lost atlas channel identity in {name}")
            row.append(ref[i*stride+32:(i+1)*stride])
            continue
        if len(trace) != 432 or struct.unpack_from("<i", trace)[0] != -1:
            raise AssertionError(f"unexpected specular trace in {name}")
        if struct.unpack_from("<3I", trace, 68) != (1, 0, 11) or struct.unpack_from("<I", trace, 300)[0] != 4:
            raise AssertionError(f"missing specular samplers in {name}")
        channels = list(struct.iter_unpack("<Iii5f", trace[304:]))
        if [s[0] for s in channels] != [1, 2, 3, 4] or channels[0][1:] != channels[2][1:]:
            raise AssertionError(f"expected shared channels in {name}")
        if len(words) == 4 and (channels[0][1:] != (8, 9, 0.75, 0.5, 0.375, 0.25, 0.25)
                                or channels[3][1:] != (-1, 9, 1.0, 1.0, 1.0, 1.0, 0.25)):
            raise AssertionError(f"wrong initial specular state in {name}")
        start = i * stride + 32
        pixels = ref[start:start + 4096]

        def quadrant(left):
            return b"".join(pixels[p:p+64] for p in range(left, left + 2048, 128))

        row = samples.setdefault((words[2], int(words[3])), [])
        row.append(tuple(map(quadrant, (0, 64, 2048, 2112))))
    for snap in (0, 3):
        tint = samples["tint", snap]
        if tint[0] != tint[1] or tint[0] != tint[8] or tint[6] != tint[7] or len(set(tint[1:7])) != 6:
            raise AssertionError("specular tint must clamp RGB and ignore color alpha")
        for sprite, card, mesh, flat in tint + samples["shine", snap]:
            if sprite != card or sprite != mesh or flat != tint[0][3] or flat == sprite:
                raise AssertionError("only shared mapped receivers should respond to shading parameters")
        shine = samples["shine", snap]
        if shine[0] != shine[10] or shine[1] != shine[2] or len(set(shine[2:8])) != 6:
            raise AssertionError("shininess range and restoration")
        if shine[7] != shine[8] or shine[8] != shine[9] or shine[8] != tint[5]:
            raise AssertionError("shininess at or above the threshold should disable highlights")
        images = samples["images", snap]
        if len(set(images[:4])) != 4 or images[4] != images[0] or len(set(images[5:8])) != 1:
            raise AssertionError("white fallback, image sharing and missing normal")
        if len(set(images[5])) != 1 or len(set(images[7:])) != 6 or images[10][1] != images[10][3]:
            raise AssertionError("binding either channel through a second wrapper")
        point = samples["point", snap]
        if len(set(point[:8])) != 8 or point[7] != point[8] or len(set(point[8:])) != 4:
            raise AssertionError("point highlight position, height, blend and light order")
        filt = samples["filter", snap]
        if len(set(filt[:5])) != 1 or len(set(filt[4:7])) != 3 or filt[6] != filt[7]:
            raise AssertionError("only channel replacement should reset inherited filtering")
        if len(set(filt[7:])) != 5 or filt[9][0] != filt[9][1] or filt[9][0] == filt[9][2]:
            raise AssertionError("filtered normal and highlight reflection")
    for key in ("colored", "neutral", "energy", "mix"):
        rows = samples[key, 3 if key == "energy" else 1]
        if rows[0] == rows[1] or rows[-1][2] == rows[-2][2]:
            raise AssertionError(f"missing highlight boundary in {key}")
    atlas = samples["atlas", 0]
    if len(atlas) != 9 or atlas[0] == atlas[3] or atlas != [atlas[0]]*3 + [atlas[3]]*3 + [atlas[0]]*3:
        raise AssertionError("switching between atlas views and their images should reset filtering")
    center = samples["center", 0]
    for step, receiver, index in ((4, 0, 0), (5, 0, 0), (7, 0, 0), (9, 0, 53), (10, 1, 0), (11, 2, 0)):
        if center[step][receiver][index*4:index*4+4] != bytes((16, 16, 16, 255)):
            raise AssertionError("a coincident zero-height light should leave only ambient color")
    if center[6][0][0] <= 16 or center[5] != center[7] or center[4] != center[8] or center[4][0][4] <= 16:
        raise AssertionError("light height, adjacent pixel and shininess restoration")
