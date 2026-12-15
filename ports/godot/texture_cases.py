"""TextureRect resource changes through the retained scene API."""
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
