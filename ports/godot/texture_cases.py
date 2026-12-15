"""TextureRect and NinePatchRect edits through the retained scene API."""
import struct


def add_texture_cases(camera):
    def texture(source, target=1):
        return "texture", target, source, 0

    wait = ("wait", 1, 0, 0)
    camera("swap views 0", 128, [
        texture(2), wait, texture(3), texture(4), texture(2), texture(-1)], "control/swap_views")
    for flags in (0, 259):
        camera(f"swap sizes {flags}", flags | 128, [
            texture(2), wait, texture(3), wait, texture(4), wait,
            texture(5), wait, texture(-1), wait, texture(6), wait], "control/swap")
        camera(f"swap share {flags}", flags | 128, [
            texture(2), texture(1, 7), texture(3), texture(7), texture(6), texture(1),
            texture(-1), texture(1, 7), texture(4), texture(1, 7), texture(-1),
            texture(5), texture(1, 7), texture(-1, 5), texture(5)], "control/swap")
        camera(f"swap hidden {flags}", flags | 128, [
            texture(3), ("visible", 1, 0, 0), texture(2), ("size", 1, 1, 1),
            ("visible", 1, 1, 0), texture(-1), ("visible", 1, 0, 0), texture(5),
            ("visible", 1, 1, 0), wait], "control/swap")
        camera(f"swap detached {flags}", flags | 128, [
            texture(2), wait, ("remove", 1, 0, 0), texture(3), ("size", 1, 1, 1),
            ("add", 1, 0, 0), wait, ("remove", 1, 0, 0), texture(-1),
            ("add", 1, 0, 0), wait], "control/swap")
        camera(f"swap nested {flags}", flags | 128, [
            texture(4), wait, texture(3, 2), texture(-1), wait, texture(2),
            wait, texture(4, 2), texture(-1, 2), wait], "control/swap_fit")
    for mode in range(7):
        camera(f"swap stretch {mode}", 128, [
            ("size", 1, 16, 12), ("stretch", 1, mode, 0), ("flip", 1, 1, 0),
            texture(2), texture(4), texture(3), texture(-1), texture(6),
            ("flip", 1, 0, 1), texture(4), texture(2)], "control/swap")
    for mode in range(6):
        camera(f"swap expand {mode}", 128, [
            ("expand", 1, mode, 0), texture(2), wait, texture(3), wait,
            texture(-1), wait, texture(5), wait, texture(4), wait], "control/swap")


def check_textures(corpus, views, ref, stride):
    check_patches(corpus, views, ref, stride)
    for i, frame in enumerate(corpus):
        if not frame.startswith("camera swap "):
            continue
        words = frame.split()
        shape = words[2]
        step = int(words[4]) if len(words) > 4 else 0
        pixels = ref[i * stride + 32:(i + 1) * stride]
        area = sum(alpha > 0 for alpha in pixels[3::4])
        data = views[frame]
        count = {"views": 1, "nested": 4}.get(shape, 6)
        if len(data) != 72 + count * 64 or struct.unpack_from("<I", data, 68) != (count,):
            raise AssertionError(f"missing texture controls in {frame}")
        controls = list(struct.iter_unpack("<II14f", data[72:]))
        if shape == "views":
            # Reconstruct the crop from the PNG generator. The three
            # equal-size views start on different rows or columns.
            start = [None, (0, 0), (0, 0), (3, 0), (0, 3), (0, 0), None][step]
            expected = bytearray(len(pixels))
            if start:
                for row in range(3):
                    for col in range(4):
                        x, y = col + start[0], row + start[1]
                        if (x + 2 * y) % 5:
                            p = (row * 32 + col) * 4
                            expected[p:p + 4] = bytes([255 * (x % 2), 255 * ((x + y) % 2), 255 * (y % 2), 255])
            if pixels != expected:
                raise AssertionError(f"wrong atlas view in {frame}")
            continue
        size = controls[1][4:6]
        if shape == "sizes":
            # The trace precedes the deferred minimum, the draw follows it.
            sizes = [(3, 2), (8, 6), (5, 3), (4, 3), (11, 7), (3, 2), (8, 6)]
            if size != sizes[step // 2] or area != [0, 38, 15, 10, 77, 0, 38][(step + 1) // 2]:
                raise AssertionError(f"wrong texture minimum or coverage in {frame}")
        elif shape == "share":
            if area != [0, 38, 76, 53, 76, 76, 76, 38, 0, 10, 20, 10, 87, 154, 154, 77][step]:
                raise AssertionError(f"lost shared texture in {frame}")
        elif shape == "nested":
            width = [12, 12, 15, 15, 15, 3, 3, 12, 12, 12, 12][step]
            if size[0] != width or controls[2][2] != width or area == 0:
                raise AssertionError(f"missed child resize in {frame}")
        elif shape == "hidden":
            if step == 4 and size != (8, 6) or bool(area) != (step in (1, 5, 9, 10)):
                raise AssertionError(f"wrong hidden texture in {frame}")
        elif shape == "detached":
            if step == 5 and size != (8, 6) or bool(area) != (step in (1, 2, 6, 7)):
                raise AssertionError(f"wrong detached minimum in {frame}")
        elif shape in ("stretch", "expand"):
            empty = step in ((0, 1, 2, 3, 7) if shape == "stretch" else (0, 1, 6, 7))
            if empty != (area == 0):
                raise AssertionError(f"unexpected texture presence in {frame}")


def add_patches(camera):
    wait = ("wait", 1, 0, 0)
    for flags in (0, 259):
        def patch(label, edits, path="control/patch"):
            camera(f"patch {label} {flags}", flags | 128, edits, path)

        modes = [("patch-axes", 1, x, y) for x in range(3) for y in range(3) if x or y]
        patch("modes", modes + [("patch-center", 1, 0, 0), ("patch-axes", 1, 0, 0),
                               ("patch-center", 1, 1, 0)])
        patch("linear", [("filter", 1, 2, 0), ("size", 1, 25, 21)] + modes)
        patch("region", [("patch-size", 1, 12, 8), ("patch-origin", 1, 2, 2),
                         ("patch-axes", 1, 1, 2), ("patch-center", 1, 0, 0),
                         ("patch-origin", 1, -2, 4), ("repeat", 1, 2, 0), ("repeat", 1, 3, 0),
                         ("patch-center", 1, 1, 0), ("patch-origin", 1, 0, 0),
                         ("patch-size", 1, 0, 0)])
        patch("minimum", [("size", 1, 1, 1), ("patch-margin", 1, 2, 4), wait,
                          ("patch-margin", 1, 3, 3), wait, ("patch-margin", 1, 0, 0), wait,
                          ("texture", 1, -1, 0), ("patch-margin", 1, 1, 0), wait,
                          ("texture", 1, 3, 0), ("size", 1, 16, 12)])
        patch("views", [("texture", 1, 5, 0), ("texture", 1, 6, 0), ("texture", 1, 7, 0),
                        ("patch-size", 1, 18, 12), ("patch-origin", 1, 2, 2),
                        ("texture", 1, 5, 0), ("texture", 1, -1, 0), ("texture", 1, 3, 0)])
        patch("transform", [("size", 0, 14, 15), ("clip-contents", 0, 1, 0),
                            ("position-half", 1, 7, 5), ("rotation", 1, 3, 0),
                            ("patch-axes", 1, 2, 1), ("filter", 1, 2, 0),
                            ("clip-contents", 0, 0, 0), ("scale", 1, 6, 3)])
        patch("light", [("patch-center", 1, 1, 0), ("patch-axes", 2, 1, 1),
                        ("normal-map", 1, -1, 0), ("texture", 4, 1, 0),
                        ("patch-center", 4, 0, 0), ("texture", 1, -1, 0),
                        ("texture", 1, 4, 0), ("light-enabled", 3, 0, 0)], "control/patch_lit")
    camera("patch hidden 0", 128, [
        ("visible", 1, 0, 0), ("patch-margin", 1, 0, 4), ("size", 1, 1, 1),
        ("visible", 1, 1, 0), wait, ("remove", 1, 0, 0), ("patch-margin", 1, 1, 4),
        ("size", 1, 2, 2), ("add", 1, 0, 0), wait], "control/patch")
    camera("patch edges 0", 128, [
        ("patch-axes", 1, 1, 1), ("texture", 1, 4, 0), ("patch-margin", 1, 2, 4),
        ("patch-margin", 1, 1, 3), ("patch-margin", 1, 0, 2), ("patch-axes", 1, 2, 2),
        ("patch-axes", 1, 0, 0), ("texture", 1, 3, 0), ("patch-margin", 1, 2, 6),
        ("patch-margin", 1, 3, 3), ("patch-axes", 1, 1, 1), ("patch-axes", 1, 2, 2),
        ("texture", 1, -1, 0), ("patch-margin", 1, 0, 0), ("patch-margin", 1, 1, 0),
        ("patch-margin", 1, 2, 0), ("patch-margin", 1, 3, 0), ("texture", 1, 3, 0),
        ("patch-center", 1, 0, 0), ("patch-center", 1, 1, 0), ("size", 1, 3, 2),
        ("patch-axes", 1, 0, 0)], "control/patch")
    for axis, (width, height) in enumerate(((0, 8), (8, 0))):
        camera(f"patch strip {axis}", 128, [
            ("patch-size", 1, width, height), ("patch-origin", 1, 2, 2),
            ("texture", 1, 5, 0), ("texture", 1, 6, 0), ("texture", 1, 7, 0),
            ("texture", 1, 3, 0), ("patch-size", 1, 12, 8)], "control/patch")
    # The 10.5-pixel interior fits 1.5 repeats. Rounding the reciprocal
    # of seven puts the two adapters on opposite sides of the threshold.
    camera("patch half 0", 128, [("filter", 1, 2, 0)], "control/patch_half")
    for i, edit in enumerate([("patch-size", 1, 0, 2), ("patch-origin", 1, 0, 2), ("patch-size", 1, 10, 8)]):
        camera(f"patch notify {i}", 128, [
            ("patch-margin", 2, 0, 6), edit, wait, ("patch-margin", 2, 0, 9), edit, wait,
            ("patch-center", 1, 0, 0), ("patch-axes", 1, 2, 1), ("texture", 1, -1, 0),
            ("patch-origin", 1, 2, 2), wait], "control/patch_child")
    camera("patch limits 0", 128, [
        ("texture", 1, -1, 0), ("patch-margin", 1, 0, 2147483647), wait,
        ("patch-margin", 1, 1, 2147483647), wait, ("patch-margin", 1, 0, 25), wait,
        ("patch-margin", 1, 1, 20), wait, ("patch-margin", 1, 2, -30), wait,
        ("patch-margin", 1, 3, -22), wait], "control/patch")
    for i in range(5):
        camera(f"patch default {i}", 128, [
            ("texture", 1, 2+i, 0), ("patch-size", 1, 12, 8), ("patch-size", 1, 0, 0),
            ("patch-origin", 1, 4, 4), ("patch-size", 1, 16, 12)], "control/patch_defaults")


def check_patches(corpus, views, ref, stride):
    samples = {}
    sizes = {}
    for i, name in enumerate(corpus):
        if not name.startswith("camera patch "):
            continue
        _, _, label, flags, *_ = name.split()
        key = label, int(flags)
        count = {"light": 4, "half": 2, "default": 2}.get(label, 3)
        data = views[name]
        if len(data) != 72 + count * 64 or struct.unpack_from("<I", data, 68) != (count,):
            raise AssertionError(f"missing patch controls in {name}")
        controls = list(struct.iter_unpack("<II14f", data[72:]))
        size = controls[1][4:6]
        if label in ("minimum", "hidden") and controls[2][2:4] != size:
            raise AssertionError(f"anchored child did not follow the panel in {name}")
        if label == "notify":
            step = len(samples.get(key, []))
            width = 2 if step < 2 else 6 if step < 10 else 9
            if controls[2][4:6] != (width, 2):
                raise AssertionError(f"only changed regions should refresh hidden children in {name}")
        sizes.setdefault(key, []).append(size)
        samples.setdefault(key, []).append(ref[i*stride+32:(i+1)*stride])
    for flags in (0, 259):
        modes = samples["modes", flags]
        if len(set(modes[:9])) != 9 or modes[11] != modes[0]:
            raise AssertionError("all axis pairs must be distinct and restorable")
        for full, hollow in ((modes[8], modes[9]), (modes[0], modes[10])):
            expected = bytearray(full)
            for y in range(5, 18):
                start = (32*y + 3)*4
                expected[start:start+68] = bytes(68)
            if full == hollow or expected != hollow:
                raise AssertionError("center suppression changed the border")
        linear = samples["linear", flags]
        if len(set(linear)) != 8 or not any(0 < a < 255 for a in linear[1][3::4]):
            raise AssertionError("missing linear filtering or whole-tile fit")
        region = samples["region", flags]
        if len(set(region)) != 10 or region[5] != region[7] or region[5] == region[6]:
            raise AssertionError("patch region or addressing did not reach the sampler")
        if sizes["minimum", flags] != [(20, 16)] + [(3, 3)]*2 + [(5, 3)]*2 + [(5, 5)]*2 + [(4, 5)]*3 + [(4, 3)]*2 + [(16, 12)]:
            raise AssertionError("patch minimum must follow margin sums even without a texture")
        minimum = samples["minimum", flags]
        if any(minimum[j] != minimum[j+1] for j in (2, 4, 6, 9)) or any(minimum[8]) or not any(minimum[11]):
            raise AssertionError("minimum updates must reach the draw before the deferred trace")
        atlas = samples["views", flags]
        if len(set(atlas)) != 9 or any(atlas[7]) or len(set(samples["transform", flags])) != 8:
            raise AssertionError("atlas replacement, transformed patches or clipping")
        lit = samples["light", flags]
        left = b"".join(lit[1][p:p+64] for p in range(0, 2048, 128))
        right = b"".join(lit[1][p+64:p+128] for p in range(0, 2048, 128))
        if left != right or len(set(lit)) != 8 or lit[5] != lit[7]:
            raise AssertionError("shared lit patch image, normal removal or center restoration")
    if sizes["hidden", 0] != [(20, 16)]*3 + [(6, 3)]*6 + [(6, 5)]*2:
        raise AssertionError("hidden resize or detached patch minimum cache")
    edges = samples["edges", 0]
    if len(set(edges[2:8])) != 1 or edges[10] == edges[11] or any(edges[19]):
        raise AssertionError("overlapping margins, collapsed tiles or a borderless empty panel")
    if not any(edges[18]) or edges[18] != edges[20] or edges[21] != edges[22]:
        raise AssertionError("zero margins or fitting less than one tile")
    for axis in (0, 1):
        strip = samples["strip", axis]
        if any(strip[3]) or any(strip[4]) or not any(strip[2]) or strip[2] != strip[5] or strip[5] != strip[6]:
            raise AssertionError("an empty atlas strip must distinguish an interior hit from border contact")
        if strip[6] == strip[7]:
            raise AssertionError("a positive patch region should restore sampling")
    nearest, linear = samples["half", 0]
    if sizes["half", 0] != [(11.5, 16)]*2 or not any(nearest) or not any(0 < a < 255 for a in linear[3::4]):
        raise AssertionError("missing fractional tile-fit threshold or linear filtering")
    if sizes["limits", 0] != [(20, 16)]*7 + [(27, 16)]*2 + [(27, 21)]*2 + [(20, 21)]*2 + [(20, 16)]:
        raise AssertionError("signed margin sums or deferred panel size")
    for i in (0, 1, 3, 4):
        default = samples["default", i]
        if default[0] != default[1] or default[1] != default[3] or default[2] == default[1]:
            raise AssertionError("one zero atlas dimension must preserve the original region on a miss")
        if any(default[4]) or not any(default[5]):
            raise AssertionError("moving a zero-width or zero-height source into the atlas interior")
    both = samples["default", 2]
    if both[0] == both[1] or both[1] != both[3] or not any(both[4]):
        raise AssertionError("two zero dimensions should select the parent texture size")
    if samples["default", 0] != samples["default", 3] or samples["default", 1] != samples["default", 4]:
        raise AssertionError("fractional atlas dimensions should round down before selection")
