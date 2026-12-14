"""Live Sprite2D property changes on instantiated scenes."""
import struct
import zlib


def write_mask(work, chunk):
    # Adjacent alpha bytes 25 and 26 straddle BitMap's 0.1 threshold.
    data = b"".join(b"\0" + b"".join(bytes((255, 255, 255, a)) for a in row)
                    for row in ((0, 25, 26, 255), (26, 25, 255, 0), (255, 26, 0, 25)))
    (work / "art/mask.png").write_bytes(
        b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", 4, 3, 8, 6, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(data)) + chunk(b"IEND", b""))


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


    for snap in range(2):
        def pick(kind, edits, path="picking"):
            camera(f"picking {kind} {snap}", 512 | snap, edits, path)

        pick("edges", [
            edit("mirror", 1), edit("mirror", 1, 1), edit("mirror", 0, 1),
            edit("centered", 1), edit("sprite-offset", 3, -3), edit("visible", 0),
            edit("texture", -1), edit("texture", 5)])
        pick("repeat", [
            edit("region-origin", 1, 1, 3), edit("mirror", 1, 1, 3),
            edit("reparent", 0, node=3), edit("reparent", 7, node=3),
            edit("reparent", 2, node=3), edit("region-origin", -9, -7, 3),
            edit("remove", 0, node=2), edit("add", 0, node=2),
            edit("remove", 0, node=3), edit("add", 0, node=3)])
        pick("atlas", [
            edit("mirror", 1, 0, 4), edit("mirror", 1, 1, 4), edit("texture", 4, node=6),
            edit("region-size", 8, 9, 6), edit("region-origin", -1, -2, 6),
            edit("region", 1, node=6), edit("texture", 8, node=4),
            edit("filter-clip", 1, node=8), edit("visible", 1, node=8)])
        pick("bounds", [
            edit("hframes", 2, node=8), edit("vframes", 3, node=8),
            edit("coords", 1, 2, 8), edit("region-size", 1, 0, 8),
            edit("region-size", 1, 7, 8), edit("region-size", 0, 0, 8),
            edit("region", 0, node=8), edit("texture", 1, node=8)])
        pick("frames", [
            edit("coords", 0, 1), edit("hframes", 4), edit("coords", 3, 1),
            edit("vframes", 3), edit("region", 1), edit("region-size", 8, 6),
            edit("mirror", 1, 1), edit("texture", 5), edit("texture", -1),
            edit("texture", 3), edit("region", 0)], "sprite_edits")


def check_picking(views):
    for frame, data in views.items():
        if not frame.startswith("camera picking "):
            continue
        shape = frame.split()[2]
        count, = struct.unpack_from("<I", data, 68)
        records = {r[0]: r[1:] for r in struct.iter_unpack("<I4f32I", data[72:])}
        ids = {1, 2, 3, 4, 5, 6} if shape == "frames" else {1, 3, 4, 5, 6, 8}
        if count != len(ids) or set(records) != ids:
            raise AssertionError(f"missing sprites in {frame}")
        if len(frame.split()) == 4 and shape != "frames":
            # A local 4x3 image spans 8x6 half-pixel samples, with
            # exclusive right and bottom edges and two bits per texel.
            rows = [0] * 32
            for y, mask in enumerate((0xf0, 0x33, 0x0f)):
                rows[12 + 2*y] = rows[13 + 2*y] = mask << 12
            if records[1] != (0, 0, 4, 3, *rows) or records[6] != (0, 0, 1, 1, *([0] * 32)):
                raise AssertionError(f"wrong threshold or empty result in {frame}")
            if sum(row.bit_count() for row in records[5][4:]) != 60:
                raise AssertionError(f"gradient lost its default opaque mask in {frame}")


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
