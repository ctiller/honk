"""Live Sprite2D property changes on instantiated scenes."""


def add_sprite_cases(camera):
    def edit(op, a, b=0, node=1):
        return op, node, a, b

    for flags in range(4):
        def trace(kind, edits):
            camera(f"sprites {kind} {flags}", flags, edits, "sprite_edits")

        trace("grid", [
            edit("hframes", 4), edit("coords", 3, 1), edit("hframes", 2),
            edit("sprite-frame", 2), edit("vframes", 1), edit("vframes", 3),
            edit("coords", 1, 2), edit("mirror", 1), edit("mirror", 1, 1),
            edit("mirror", 0, 1), edit("hframes", 1)])
        trace("region", [
            edit("region", 1), edit("region-origin", 0, 0), edit("region-size", 8, 4),
            edit("centered", 1), edit("sprite-offset", -5, 7), edit("mirror", 1, 1),
            edit("sprite-frame", 1), edit("region", 0), edit("region-size", 4, 6),
            edit("region", 1), edit("centered", 0), edit("sprite-offset", 2, -2)])
        trace("share", [
            edit("texture", 1, node=2), edit("texture", -1), edit("texture", 3),
            edit("texture", 5, node=2), edit("visible", 1, node=4),
            edit("texture", 2), edit("texture", 1, node=2), edit("texture", 4),
            edit("visible", 0, node=4), edit("texture", -1, node=2)])
        trace("clipped", [
            edit("texture", -1), edit("region-origin", 0, 0, 3),
            edit("region-size", 6, 4, 3), edit("mirror", 1, 1, 3),
            edit("region", 0, node=3), edit("texture", 3), edit("texture", 4, node=3),
            edit("remove", 0, node=3), edit("texture", 1, node=3),
            edit("mirror", 0, 1, 3), edit("add", 0, node=3)])
        trace("empty", [
            edit("texture", -1), edit("hframes", 4), edit("vframes", 3),
            edit("coords", 1, 2), edit("mirror", 1), edit("texture", 4),
            edit("visible", 0), edit("texture", 3), edit("coords", 2, 1),
            edit("visible", 1), edit("texture", 4)])

    camera("sprites clip 0", 0, [
        edit("texture", -1), edit("visible", 1, node=6), edit("filter-clip", 1, node=6),
        edit("mirror", 1, 0, 6), edit("filter-clip", 0, node=6), edit("texture", 3, node=6),
        edit("region", 0, node=6), edit("texture", 4, node=6)], "sprite_edits")
    camera("sprites controls 0", 128, [
        edit("texture", 3, node=2), edit("visible", 1, node=2), edit("position", 12, 12, 2),
        edit("texture", 2), edit("texture", 5, node=2), edit("texture", 2, node=7),
        edit("texture", -1, node=2), edit("texture", 7, node=2)], "control/swap")


def check_sprites(corpus, ref, stride):
    for i, frame in enumerate(corpus):
        if not frame.startswith("camera sprites "):
            continue
        words = frame.split()
        shape = words[2]
        step = int(words[4]) if len(words) > 4 else 0
        pixels = ref[i * stride + 32:(i + 1) * stride]
        if shape == "grid":
            # Source cell and signed size after each setter. Derive RGBA
            # from the PNG pattern independently of both scene loaders.
            x, y, w, h = [
                (4, 3, 4, 3), (2, 3, 2, 3), (6, 3, 2, 3), (0, 0, 4, 3),
                (0, 3, 4, 3), (0, 0, 4, 6), (0, 0, 4, 2), (4, 4, 4, 2),
                (4, 4, -4, 2), (4, 4, -4, -2), (4, 4, 4, -2), (0, 0, 8, -2)][step]
            expected = bytearray(len(pixels))
            for row in range(abs(h)):
                for col in range(abs(w)):
                    u = x + (col if w > 0 else -w - 1 - col)
                    v = y + (row if h > 0 else -h - 1 - row)
                    if (u + 2 * v) % 5:
                        p = ((7 + row) * 32 + 6 + col) * 4
                        expected[p:p + 4] = bytes([255 * (u % 2), 255 * ((u + v) % 2), 255 * (v % 2), 255])
            if pixels != expected:
                raise AssertionError(f"wrong sprite cell in {frame}")
        elif shape == "clip" and step in (3, 5):
            if pixels == ref[(i - 1) * stride + 32:i * stride]:
                raise AssertionError(f"ineffective filter clip in {frame}")
        elif shape == "empty" and bool(any(pixels)) != (step in (0, 6, 10, 11)):
            raise AssertionError(f"wrong sprite visibility in {frame}")
