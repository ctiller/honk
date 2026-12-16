"""Runtime filtering and addressing on shared and inherited textures."""
import struct


def add_sampling_cases(camera):
    def edit(op, value, node=0):
        return op, node, value, 0

    for snap in (0, 3):
        def sample(label, edits, path="sampler_edits"):
            camera(f"sampling {label} {snap}", 1536 | snap, edits, path)

        sample("shared", [
            edit("canvas-filter", 2, 3), edit("canvas-repeat", 2, 1),
            edit("canvas-repeat", 1, 7), edit("canvas-filter", 0, 6),
            edit("filter", 1, 1), edit("canvas-repeat", 0, 8),
            edit("repeat", 3, 3), edit("filter", 1, 11),
            edit("canvas-repeat", 2, 11), edit("canvas-filter", 1, 1)])
        sample("inherit", [
            edit("filter", 1), edit("repeat", 2), edit("repeat", 3, 1),
            edit("filter", 2, 2), edit("repeat", 1, 2), edit("repeat", 0, 2),
            edit("filter", 0, 2), edit("repeat", 0, 1), edit("filter", 0)])
        sample("defaults", [
            edit("viewport-filter", 0), edit("viewport-repeat", 1),
            edit("repeat", 3), edit("viewport-repeat", 2), edit("filter", 2),
            edit("viewport-filter", 1), edit("viewport-repeat", 0),
            edit("repeat", 0), edit("filter", 0)])
        sample("swap", [
            edit("texture", 2, 1), edit("canvas-filter", 2, 3),
            edit("texture", 9, 6), edit("texture", 9, 1),
            edit("canvas-repeat", 3, 9), edit("canvas-filter", 2, 6),
            edit("texture", 8, 1), edit("canvas-filter", 1, 1),
            edit("texture", 10, 7), edit("texture", 3, 2)])
        # The removal frames keep mirrored addressing for picking even
        # when a detached parent or child acquires a different local mode.
        sample("detach", [
            ("region-origin", 3, 1, 1), ("mirror", 3, 1, 1),
            edit("reparent", 0, 3), edit("reparent", 7, 3), edit("reparent", 2, 3),
            edit("remove", 0, 2), edit("repeat", 2, 2), edit("add", 0, 2),
            edit("repeat", 3, 2), edit("remove", 0, 3), edit("repeat", 1, 3),
            edit("add", 0, 3)], "picking")
    camera("sampling alias 0", 1536, [
        edit("canvas-filter", 2, 1), edit("filter", 1), edit("canvas-repeat", 2, 3),
        edit("repeat", 3)], "sampler_edits")
    camera("sampling chain 0", 1536, [
        edit("region", 0), ("mirror", 0, 1, 1), edit("canvas-filter", 1),
        edit("texture", 1), edit("canvas-repeat", 3, 1), edit("texture", -1)], "sampler_chain")


def check_sampling(views, frames, ref, stride):
    def region(i, x, y, w=16):
        start = i * stride + 32 + (y * 32 + x) * 4
        return b"".join(ref[p:p + 4*w] for p in range(start, start + 8*128, 128))

    masks = {}
    for i, frame in enumerate(frames):
        if not frame.startswith("camera sampling "):
            continue
        words = frame.split()
        shape, snap = words[2:4]
        step = int(words[4]) if len(words) > 4 else 0
        data = views[frame]
        sprites, = struct.unpack_from("<I", data, 68)
        offset = 72 + sprites * struct.calcsize("<I4f32I")
        filtering, repeat, count = struct.unpack_from("<III", data, offset)
        if (sprites, count) != {"detach": (6, 8), "chain": (2, 2)}.get(shape, (7, 11)):
            raise AssertionError(f"wrong sampler or sprite count in {frame}")
        hits = {r[0]: r[5:] for r in struct.iter_unpack("<I4f32I", data[72:offset])}
        modes = {r[0]: r[1:] for r in struct.iter_unpack("<5I", data[offset + 12:])}
        if len(hits) != sprites or len(modes) != count:
            raise AssertionError(f"duplicate sampler or sprite in {frame}")
        if shape == "chain":
            # The outer wrapper renders white. Its opacity query still
            # resolves the two atlas offsets into the grid PNG.
            width, height = [(26, 22), (8, 8), (8, 8), (8, 8), (4, 6), (4, 6), (0, 0)][step]
            row = b"\xff" * (width * 4) + bytes((32 - width) * 4)
            if ref[i*stride + 32:(i+1)*stride] != row * height + bytes((32 - height) * 128):
                raise AssertionError(f"wrong diffuse fallback in {frame}")
            for y in range(6):
                mask = sum(1 << (12 + x) for x in range(4) if (2 + x//2 + 2*(1 + y//2)) % 5)
                if hits[1][12 + y] != mask:
                    raise AssertionError(f"wrong nested opacity in {frame}")
            continue
        if shape == "detach":
            # Detached sprites keep the last in-tree repeat and lose
            # viewport snapping. Compare with unsnapped mirrored samples.
            masks[snap, step] = hits[3]
            if step in (6, 7, 10, 11) and hits[3] != masks["0", 2]:
                raise AssertionError(f"lost mirrored addressing in {frame}")
            if step == 12 and (len({masks[snap, j] for j in (2, 3, 4)}) != 3
                               or hits[3] != masks[snap, 4] or masks[snap, 8] != masks[snap, 3]):
                raise AssertionError(f"wrong repeat on reentry in {frame}")
            continue
        if not step:
            # Snapping rounds the centered 1x1 origin to zero before
            # the 8x scale, leaving just its upper left 4x4 in this cell.
            white = b"\xff" * 256 if snap == "0" else bytes(128) + (bytes(16) + b"\xff" * 16) * 4
            if (filtering, repeat) != (1, 0) or any(hits[10]) or region(i, 16, 24, 8) != white:
                raise AssertionError(f"wrong viewport or empty CanvasTexture in {frame}")
            if region(i, 0, 0) != region(i, 16, 0) or region(i, 0, 0) == region(i, 0, 8):
                raise AssertionError(f"missing shared override in {frame}")
        if shape == "alias":
            # Two external IDs, one resource path. Each newly used base
            # pair must see the same override on both sprites.
            expected = [(1, 3), (2, 3), (2, 3), (2, 2), (2, 2)][step]
            if modes[1][2:] != expected or modes[3][2:] != expected or region(i, 0, 0) != region(i, 16, 0):
                raise AssertionError(f"split external sampler aliases in {frame}")
            if step in (2, 4) and region(i, 0, 0) == region(i - 1, 0, 0):
                raise AssertionError(f"missing fresh sampler in {frame}")
        if shape == "shared":
            expected = [(1, 3), (2, 3), (2, 2), (2, 1), (0, 1), (0, 1),
                        (0, 0), (0, 0), (0, 0), (0, 2), (1, 2)][step]
            if any(modes[j][2:] != expected for j in (1, 3, 6, 7, 8, 11)):
                raise AssertionError(f"lost CanvasTexture identity in {frame}")
            if step in (1, 2, 3, 4, 6, 9, 10) and ref[i*stride + 32:(i+1)*stride] != ref[(i-1)*stride + 32:i*stride]:
                raise AssertionError(f"existing binding changed in {frame}")
            if step == 5 and (region(i, 0, 0) != region(i, 0, 8) or region(i, 0, 0) == region(i, 16, 0)):
                raise AssertionError(f"fresh binding did not take current settings in {frame}")
        if shape in ("inherit", "defaults") and step == 1:
            child, layer = region(i, 0, 8), region(i, 16, 8)
            if child == region(i - 1, 0, 8) or (child == layer) != (shape == "defaults"):
                raise AssertionError(f"wrong filter across layer boundary in {frame}")
