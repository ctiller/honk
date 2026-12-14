"""Constant UVs isolate texture addressing from triangle interpolation."""
import struct


def neighbors(edge):
    # Consecutive binary32 encodings around each signed boundary.
    if edge == 0:
        return [n / (1 << 25) for n in range(-16, 16)]
    bits, = struct.unpack("<I", struct.pack("<f", edge))
    return [struct.unpack("<f", struct.pack("<I", bits + n))[0] for n in range(-16, 16)]


def add_nearest_cases(scene):
    # The last two grids vary the other dimension across the observed
    # precision transition while sampling the same seven columns.
    for w, h in ((3, 1), (1, 5), (1, 6), (1, 8), (11, 1), (1, 31),
                 (65, 1), (127, 1), (1, 257), (1023, 1), (2049, 1),
                 (8191, 1), (1, 8193), (16383, 1), (7, 8192), (7, 8193)):
        vertical = w == 1
        extent = h if vertical else w
        pixels = b"".join(struct.pack("<HBB", i, 128, 255) for i in range(extent))
        if not vertical:
            pixels *= h
        for mode in (1, 2, 3):
            # Include edge zero and both sides of a tile transition.
            edges = [0, 1, extent - 1, extent, -1, -extent, 2 * extent, -2 * extent]
            for k in range(24):
                interior = 1 + k * (extent - 2) // 23
                tile = 0 if mode == 1 else k % 4 - 2
                edges.append(interior + tile * extent)
            samples = bytearray(struct.pack("<III", 5, w, h) + pixels)
            for edge in edges:
                for u in neighbors(edge / extent):
                    xy = (0.5, u) if vertical else (u, 0.5)
                    samples.extend(struct.pack("<2f", *xy))
            scene(f"nearest grid {mode} {w}x{h} {extent}", [bytes(samples)], repeat=mode)


def check_nearest(corpus, reference, stride):
    # A missing quad has zero alpha. The ramp encodes the sampled
    # texel in RG and every mode must reach both ends of each image.
    for i, frame in enumerate(corpus):
        if frame.startswith("nearest grid "):
            extent = int(frame.split()[-1])
            pixels = reference[i * stride + 32:(i + 1) * stride]
            indices = set()
            for index, blue, alpha in struct.iter_unpack("<HBB", pixels):
                if blue != 128 or alpha != 255 or index >= extent:
                    raise AssertionError(f"invalid nearest sample in {frame}")
                indices.add(index)
            if 0 not in indices or extent - 1 not in indices:
                raise AssertionError(f"missing texture endpoint in {frame}")
