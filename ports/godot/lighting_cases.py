"""Canvas light membership, layer selection and material interaction."""
import struct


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
