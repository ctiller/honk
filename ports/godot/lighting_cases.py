"""Directional light membership, layer selection and material interaction."""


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
