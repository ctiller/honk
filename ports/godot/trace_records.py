"""Record boundaries for the variable-length offscreen scene traces."""
import struct

if __package__:
    from .mesh_cases import name_record
else:
    from mesh_cases import name_record


RECORD = 32 + 32 * 32 * 4


def compare(names, ref, got):
    if len(got) != len(ref) or len(got) != len(names) * RECORD:
        raise AssertionError(f"unexpected byte counts {len(ref)}, {len(got)}")
    for i, name in enumerate(names):
        start = i * RECORD
        a, b = ref[start:start + RECORD], got[start:start + RECORD]
        if a[:32] != b[:32]:
            raise AssertionError(f"{name}: world points {struct.unpack('<8f', a[:32])} != {struct.unpack('<8f', b[:32])}")
        for pos, (x, y) in enumerate(zip(a[32:], b[32:])):
            if x != y:
                raise AssertionError(f"{name}: pixel ({pos // 4 % 32},{pos // 128}) {'RGBA'[pos % 4]} Godot={x} Honk={y}")


# Opcodes are append-only. Earlier streams retain their encoding.
operations = ("position", "move", "reparent", "visible", "z", "y-sort", "remove", "add",
              "rotation", "scale", "skew", "play", "tick", "pause", "stop", "seek", "speed", "frame",
              "enabled", "current", "zoom", "offset", "ignore", "anchor", "limit", "wait",
              "drag-x", "drag-y", "layer", "follow", "ratio", "layer-offset",
              "scroll", "screen", "repeat-size", "repeat-times", "auto", "follow-view",
              "ignore-camera", "scroll-scale", "begin", "end", "size", "pivot", "pivot-ratio",
              "edge", "anchor-edge", "direction", "grow", "clip-contents",
              "stretch", "expand", "flip", "expand-size", "texture", "hframes", "vframes", "sprite-frame",
              "coords", "centered", "sprite-offset", "mirror", "region", "region-origin", "region-size", "filter-clip",
              "filter", "repeat", "canvas-filter", "canvas-repeat", "viewport-filter", "viewport-repeat",
              "light-enabled", "energy", "light-blend", "light-layers", "light-color",
              "light-scale", "light-offset", "light-z", "light-cull", "light-mask", "light-height", "normal-map",
              "specular-map", "specular-color", "shininess", "position-half",
              "patch-margin", "patch-axes", "patch-center", "patch-origin", "patch-size",
              "polygon", "uv", "colors", "faces", "vertex", "uv-point", "polygon-color",
              "polygon-offset", "uv-offset", "uv-scale", "uv-rotation", "invert", "border", "antialiased",
              "line-points", "line-add", "line-remove", "line-point", "line-closed", "line-width",
              "line-color", "line-joint", "line-caps", "line-precision", "line-limit", "line-mode",
              "line-aa", "line-gradient", "line-curve",
              "stop-color", "stop-offset", "stop-add", "stop-remove", "reverse", "interpolation",
              "knot-value", "knot-offset", "knot-add", "knot-remove", "left-tangent", "right-tangent",
              "left-mode", "right-mode", "resolution", "clear-knots", "knot-count",
              "size-flags", "top-left", "margin", "minimum", "maximum", "propagate", "alignment", "vertical", "separation", "stretch-ratio",
              "aspect-ratio", "aspect-mode", "aspect-align", "columns", "grid-gap", "last-wrap", "reverse-fill",
              "editor-only", "border-width", "border-color", "style-box", "style-margin", "style-thickness",
              "style-growth", "style-color", "style-vertical", "style-bind",
              "flat-width", "flat-radius", "flat-expand", "flat-shadow", "flat-offset", "flat-skew",
              "flat-aa", "flat-detail", "flat-blend", "flat-center", "flat-color", "flat-edge", "flat-shade",
              "skin-margin", "skin-expand", "skin-axes", "skin-center", "skin-color", "skin-origin", "skin-size", "skin-image",
              "theme", "variation", "theme-constant", "theme-panel",
              "instance-count", "instance-phase", "instance-move", "instance-color")


def playback_records(corpus, data):
    offset = 0
    records = {}
    for frame in corpus:
        if frame.startswith("playback "):
            size, = struct.unpack_from("<I", data, offset)
            end = offset + 4 + size
            count, = struct.unpack_from("<I", data, end + 13)
            records[frame] = data[offset:end + 17 + count]
            offset = end + 17 + count
    if not records or offset != len(data):
        raise AssertionError("incomplete playback trace")
    return records


def camera_records(frames, data, commands):
    records = {}
    offset = options = 0
    # The first frame of each scene is its command key. All subsequent
    # edits use that scene's options, including optional node lists.
    for frame in frames:
        if frame in commands:
            options, = struct.unpack_from("<I", commands[frame], 4)
        if frame.startswith("camera ") and not options & 8:
            raise AssertionError(f"missing camera flag: {frame}")
        if frame.startswith("camera multimesh ") and not options & 1048576:
            raise AssertionError(f"missing instance flag: {frame}")
        if frame.startswith("camera motion ") and not options & 16:
            raise AssertionError(f"missing motion flag: {frame}")
        if frame.startswith("camera picking ") and not options & 512:
            raise AssertionError(f"missing sprite flag: {frame}")
        if frame.startswith(("camera sampling ", "camera normal ", "camera specular ")) and not options & 1024:
            raise AssertionError(f"missing sampling flag: {frame}")
        if frame.startswith("camera specular ") and not options & 2048:
            raise AssertionError(f"missing channel flag: {frame}")
        if frame.startswith("camera reshape ") and not options & 4096:
            raise AssertionError(f"missing polygon flag: {frame}")
        if frame.startswith("camera theme ") and options & 524416 != 524416:
            raise AssertionError(f"missing theme or control trace: {frame}")
        if frame.startswith("camera skin ") and options & 327808 != 327808:
            raise AssertionError(f"missing texture style or layout flags: {frame}")
        if frame.startswith("camera flat ") and options & 196736 != 196736:
            raise AssertionError(f"missing flat style or layout flags: {frame}")
        if frame.startswith(("camera style-edit ", "camera style-order ")) and (not options & 128 or not options & 65536):
            raise AssertionError(f"missing style or control flag: {frame}")
        if frame.startswith("camera flow ") and (not options & 128 or not options & 32768):
            raise AssertionError(f"missing flow controls or line counts: {frame}")
        if frame.startswith("camera stroke ") and not options & 8192:
            raise AssertionError(f"missing line flag: {frame}")
        if frame.startswith("camera resource-edit ") and not options & 16384:
            raise AssertionError(f"missing resource flag: {frame}")
        if frame.startswith(("camera parallax ", "camera motion parallax ")) and not options & 32:
            raise AssertionError(f"missing parallax flag: {frame}")
        if not options & 8:
            continue
        start = offset
        offset += struct.calcsize("<i19f" if options & 16 else "<i16f")
        offset += name_record(frame, data, offset)
        for flag, label, fmt in ((128, "control", "<II14f"), (32768, "flow", "<II"),
                                 (65536, "style", "<IiIiI12f"), (131072, "flat", "<I4fI2f4i4fI5i8fi2fIf"),
                                 (262144, "texture style", "<Ii8f3I8f"), (524288, "theme", "<IiiI4i"),
                                 (32, "parallax", "<IIi10f"), (512, "sprite", "<I4f32I")):
            if not options & flag:
                continue
            if offset + 4 > len(data):
                raise AssertionError(f"missing {label} count: {frame}")
            count, = struct.unpack_from("<I", data, offset)
            if not count:
                raise AssertionError(f"empty {label} trace: {frame}")
            offset += 4 + count * struct.calcsize(fmt)
        if options & 1024:
            if offset + 12 > len(data):
                raise AssertionError(f"missing viewport sampler: {frame}")
            count, = struct.unpack_from("<I", data, offset + 8)
            if not count:
                raise AssertionError(f"empty sampler trace: {frame}")
            offset += 12 + count * struct.calcsize("<5I")
            if options & 2048:
                count, = struct.unpack_from("<I", data, offset)
                if not count:
                    raise AssertionError(f"empty texture channel trace: {frame}")
                offset += 4 + count * struct.calcsize("<Iii5f")
        if options & 4096:
            count, = struct.unpack_from("<I", data, offset)
            if not count:
                raise AssertionError(f"empty polygon trace: {frame}")
            offset += 4
            for _ in range(count):
                offset += struct.calcsize("<5I11f")
                points, uv, colors, faces = struct.unpack_from("<4I", data, offset)
                offset += 16 + 8 * (points + uv) + 16 * colors
                for _ in range(faces):
                    indices, = struct.unpack_from("<I", data, offset)
                    offset += 4 + 4 * indices
        if options & 8192:
            count, = struct.unpack_from("<I", data, offset)
            if not count:
                raise AssertionError(f"empty line trace: {frame}")
            offset += 4
            for _ in range(count):
                offset += struct.calcsize("<11I6f")
                points, = struct.unpack_from("<I", data, offset)
                offset += 4 + points * 8
        if options & 16384:
            count, = struct.unpack_from("<I", data, offset)
            if not count:
                raise AssertionError(f"empty resource trace: {frame}")
            offset += 4
            for _ in range(count):
                node, mode, space, stops, resolution, knots = struct.unpack_from("<6I", data, offset)
                if mode > 3 or space > 2 or resolution > 1000 or (not resolution and knots):
                    raise AssertionError(f"invalid resource trace: {frame} node {node}")
                offset += 24 + 20 * stops
                if resolution:
                    offset += 36 + 24 * knots
        if options & 1048576:
            count, = struct.unpack_from("<I", data, offset)
            if not count:
                raise AssertionError(f"empty instance trace: {frame}")
            offset += 4
            for _ in range(count):
                node, owner, flags, visible, instances = struct.unpack_from("<IIIiI", data, offset)
                if owner > node or flags > 3 or not -1 <= visible <= instances:
                    raise AssertionError(f"invalid instance trace: {frame} node {node}")
                offset += 20 + instances * (24 + 16 * flags.bit_count())
        if offset > len(data) or frame in records:
            raise AssertionError(f"truncated or duplicate camera record: {frame}")
        records[frame] = data[start:offset]
    if not records or len(data) != offset:
        raise AssertionError("incomplete camera trace")
    return records
