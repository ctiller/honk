"""Programmatic 3D triangle surfaces and their RenderingServer readback."""
import random
import struct

WIDTHS = (12, 4, 12, 16, 16, 8, 8)
WHITE = (1, 1, 1)


def surface(points, indices, *, normals=(), tangents=(), colors=(), uv=(), uv2=(), compress=False):
    streams = (normals, tangents, colors, uv, uv2)
    mask = sum(1 << i for i, a in enumerate(streams) if a) | (32 if compress else 0)
    data = bytearray(struct.pack("<III", len(points), len(indices), mask))
    for p in points:
        data += struct.pack("<3f", *p)
    data += struct.pack(f"<{len(indices)}I", *indices)
    for channel, width in zip(streams, WIDTHS[2:]):
        if channel and len(channel) != len(points):
            raise ValueError("wrong vertex count")
        for v in channel:
            data += struct.pack(f"<{width // 4}f", *v)
    return bytes(data)


def add_arrays(corpus, instance):
    order = [0, 1, 2, 2, 3, 0]
    points = [(-4.5, -3, 0), (-4.5, 3, 0), (4.5, 3, 0), (4.5, -3, 0)]
    colors = [(0, 0, 1, 0.5), (0, 1, 0, 0), (1, 1, 0, 1), (1, 0, 1, 0.25)]
    levels = [(0.25, 0.125, 0.75, 0), (0.75, 0.5, 0.25, 1), (0.8, 0.2, 0.6, 1), (0.4, 0.9, 0.1, 1)]
    uv = [(0, 1), (0, 0), (1, 0), (1, 1)]
    channels = dict(normals=[(0, 0, 1), (0.2, -0.7, 0.5), (0.8, 0.6, 0), (0, 0, -1)],
                    tangents=[(1, 0, 0, 1), (-1, -1, 0.4, -1), (0, -1, 0, 1), (1, 0, 0, -1)],
                    colors=colors, uv=uv, uv2=[(-u, v * 2.5) for u, v in uv])

    def add(label, *, vertices=points, indices=order, flags=1, camera=1, tint=WHITE, **attrs):
        corpus["array " + label] = (struct.pack("<III", camera, 1, 1) + surface(vertices, indices, **attrs)
                                    + instance(color=tint, flags=flags))

    add("gradient", colors=colors)
    add("all", **channels)
    add("implicit", vertices=[points[i] for i in order], indices=[],
        **{k: [v[i] for i in order] for k, v in channels.items()})
    add("normals", normals=channels["normals"])
    add("tangents", tangents=channels["tangents"])
    add("uv2", uv2=channels["uv2"])
    add("clamped", colors=[(-1, 1.25, 0.5, 2)] * 4)
    add("ignore", colors=colors, flags=0)
    add("ignore srgb", colors=levels, flags=2)
    add("alpha", colors=[(*c[:3], 1) for c in colors])
    add("uv", uv=uv, flags=4)
    add("colored texture", flags=5, **channels)
    add("linear", colors=levels)
    add("srgb", colors=levels, flags=3)
    add("srgb texture", flags=7, uv=uv, colors=levels)
    add("tinted", tint=(0.25, 0.5, 1), colors=colors)
    add("perspective", vertices=[(x * 0.5, y * 0.5, x * 0.25) for x, y, z in points], camera=0, **channels)
    add("compressed positions", compress=True)
    add("compressed uv", compress=True, uv=uv, flags=4)
    add("compressed gradient", compress=True, **channels)
    add("compressed generated", compress=True, normals=channels["normals"], uv=uv, colors=levels, flags=3)
    add("compressed implicit", compress=True, vertices=[points[i] for i in order], indices=[],
        **{k: [v[i] for i in order] for k, v in channels.items()})
    add("compressed axes", compress=True, normals=[(0, 0, 1), (0, 0, -1), (0, 0, -1), (0, 0, 1)],
        tangents=[(1, 0, 0, 1), (1, 0, 0, -1), (-1, 0, 0, 1), (-1, 0, 0, -1)])
    add("compressed scale", compress=True, uv=[(-2.5, 0), (-0.75, 1), (0, 1.5), (1.5, 0)], flags=4,
        uv2=[(0, 0), (0, -1), (0, 1), (0, -0.125)])
    add("compressed tiny", compress=True, normals=channels["normals"], uv=[(0, -1e-7)] * 4)
    add("compressed perspective", compress=True, camera=0,
        vertices=[(x * 0.5, y * 0.5, x * 0.25) for x, y, z in points], **channels)
    # All channel combinations, sharing the same scene and output stream.
    surfaces = [surface(points, order, **{k: v for i, (k, v) in enumerate(channels.items()) if mask & (1 << i)})
                for mask in range(32)]
    corpus["array combinations"] = (struct.pack("<III", 1, len(surfaces), 1)
                                     + b"".join(surfaces) + instance(31, color=WHITE, flags=5))
    # One surface, two color spaces and two independent instance slots.
    half = [(x * 0.5, y, z) for x, y, z in points]
    corpus["array shared"] = (struct.pack("<III", 1, 1, 2) + surface(half, order, colors=levels)
                              + instance(color=WHITE, origin=(-2.25, 0, -3), flags=1)
                              + instance(color=WHITE, origin=(2.25, 0, -3), flags=3))
    # The last index must survive the transition from u16 to u32.
    pad = [(0, 0, 0)] * 65533
    add("wide", vertices=pad + points, indices=[i + len(pad) for i in order],
        colors=[(0, 0, 0, 0)] * len(pad) + colors)

    rng = random.Random(149)

    def vectors(n, k):
        return [tuple(rng.uniform(-1, 1) for _ in range(k)) for _ in range(n)]

    for i in range(32):
        n = rng.randrange(3, 48)
        attrs = dict(normals=vectors(n, 3), colors=vectors(n, 4), uv=vectors(n, 2), uv2=vectors(n, 2))
        if i % 2:
            attrs["tangents"] = vectors(n, 4)
        # Exercise signed directions and colors outside the normalized range.
        vertices = [(x * 2, y * 2, z) for x, y, z in vectors(n, 3)]
        for prefix, compress in (("", False), ("compressed ", True)):
            shape = surface(vertices, [0, 1, 2], **attrs, compress=compress)
            corpus[f"array {prefix}random {i}"] = struct.pack("<III", 1, 1, 1) + shape + instance(flags=3, cull=2)

    # Include rotations close to angle quantization boundaries with
    # both explicit and generated tangents.
    rng = random.Random(1239)
    for i in range(5):
        n = 8000
        tangents = vectors(n, 4) if i % 2 else []
        shape = surface(vectors(n, 3), [0, 1, 2], normals=vectors(n, 3), tangents=tangents,
                        uv=vectors(n, 2), uv2=vectors(n, 2), compress=True)
        corpus[f"array compressed angles {i}"] = struct.pack("<III", 1, 1, 1) + shape + instance(cull=2)


def validate_arrays(frames):
    gradient = frames["array gradient"]
    if any(frames["array compressed " + key] != gradient for key in ("gradient", "implicit")):
        raise AssertionError("compressed color interpolation changed")
    if (frames["array compressed uv"] != frames["albedo-grid"]
            or frames["array compressed scale"] == frames["albedo-grid"]
            or frames["array compressed positions"] != b"\xff" * len(gradient)):
        raise AssertionError("missing compressed positions or UV scale")
    if len(set(struct.iter_unpack("4B", gradient))) != 48 * 32:
        raise AssertionError("missing vertex color interpolation")
    if any(frames["array " + label] != gradient for label in ("all", "implicit", "alpha", "wide")):
        raise AssertionError("unexpected vertex color, indexing or alpha behavior")
    for label in ("normals", "tangents", "uv2", "ignore", "ignore srgb"):
        if frames["array " + label] != b"\xff" * len(gradient):
            raise AssertionError("missing or disabled color should leave white albedo")
    if (frames["array uv"] != frames["albedo-grid"]
            or frames["array combinations"] != frames["array colored texture"]
            or frames["array linear"] == frames["array srgb"]
            or frames["array colored texture"] in (gradient, frames["array uv"])):
        raise AssertionError("unexpected texture or color-space result")


def compare_arrays(corpus, expected, actual):
    offset = records = 0
    for label, data in corpus.items():
        if data[:4] == b"\xff" * 4:
            continue
        _, surfaces, objects = struct.unpack_from("<3I", data)
        pos = 12
        for i in range(surfaces):
            n, count, mask = struct.unpack_from("<3I", data, pos)
            sizes = [n, count] + [n if mask & (1 << bit) else 0 for bit in range(5)]
            pos += 12 + sum(a * b for a, b in zip(sizes, WIDTHS))
            if sizes[2]:
                sizes[3] = n  # Godot generates missing tangents.
            elif mask & 32:
                sizes[0] = 0  # 4.7.2 skips assigning vertices in this readback branch.
            if tuple(sizes) != struct.unpack_from("<7I", expected, offset):
                raise AssertionError(f"{label} surface {i}: unexpected Godot channels")
            end = offset + 28 + sum(a * b for a, b in zip(sizes, WIDTHS))
            if end > len(expected) or expected[offset:end] != actual[offset:end]:
                first = next((j for j in range(offset, end) if j >= min(len(expected), len(actual))
                              or expected[j] != actual[j]), end)
                raise AssertionError(f"{label} surface {i} readback differs at byte {first - offset}")
            offset = end
            records += 1
        if pos + objects * 80 != len(data):
            raise AssertionError(f"{label}: bad input length")
    if offset != len(expected) or offset != len(actual):
        raise AssertionError("extra surface readback")
    return records
