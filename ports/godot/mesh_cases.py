"""Compare loaded meshes under all combinations of canvas snapping."""
import struct


def add_polygon_cases(camera):
    for shape in ("concave", "gradient", "uv", "cutout", "faces", "reverse", "rotate", "linear", "offset",
                  "internal", "modulated", "atlas", "instances", "degenerate", "point", "edge", "seam", "mirror"):
        for flags in range(4):
            camera(f"polygon {shape} {flags}", flags, [
                ("position", 1, 1, -1), ("position", 1, 31, 1), ("scale", 1, -1, 1),
                ("position", 1, 27, -2)], f"polygon_{shape}")


def add_line_cases(camera, scene):
    for shape in ("defaults", "sharp", "limit", "bevel", "round", "coarse", "overlap",
                  "reversal", "duplicate", "closed", "loop", "pair", "tile", "stretch",
                  "mirror", "seam", "plain", "atlas", "instances", "empty", "alpha"):
        for flags in range(4):
            camera(f"line {shape} {flags}", flags, [
                ("position", 1, -1, 2), ("position", 1, 31, 1), ("scale", 1, -1, 1),
                ("rotation", 1, -1, 0)], f"line_{shape}")

    # Isolate the two line texture failure modes. Mirroring changes
    # which corner receives the rounded joint weight. Six rows put
    # rounding boundaries between representable normalized coordinates.
    for dx, dy in ((1, 0), (0, -1), (-1, 1), (0, 0)):
        for height in (2, 6):
            samples = bytearray(struct.pack("<III", 5, 2, height))
            samples.extend(bytes.fromhex("FF0000FF 00FF00FF 0000FFFF 000000FF") * (height // 2))
            for j in range(1024):
                x = (j % 32) * 8 + (j // 32) % 8
                y = (j // 32) * 8
                tie = 0.5 if j >= 512 or height == 6 else 0
                u = dx + 0.25 + (x + tie) / 512
                v = dy + (0.5 + (y + tie) / 256) / height
                samples.extend(struct.pack("<ff", u, v))
            scene(f"linear grid {dx} {dy} {height}", [bytes(samples)], filtering=2, repeat=3)

    # Midpoints of consecutive bytes and a full black-to-white ramp
    # exercise sample rounding before multiplication by a tint.
    for width in (2, 256):
        samples = bytearray(struct.pack("<III", 5, width, 1))
        for i in range(width):
            value = i * 255 // (width - 1)
            samples.extend((value, value, value, 255))
        for j in range(1024):
            u = (j % 256 + 1) / 256 if width == 256 else 0.25 + (j % 256) / 512
            samples.extend(struct.pack("<ff", u, 0.5))
        scene(f"linear grid tint {width}", [bytes(samples)], filtering=2, mod=(1, 0.55, 0.125, 1))


def check_meshes(corpus, ref, stride):
    for i, frame in enumerate(corpus):
        if frame.startswith("camera polygon ") and len(frame.split()) == 4:
            pixels = ref[i * stride + 32:(i + 1) * stride]
            if not any(pixels[3::4]):
                raise AssertionError(f"empty polygon fixture {frame}")
            if frame.startswith("camera polygon gradient ") and len(set(pixels[::4])) < 20:
                raise AssertionError(f"missing vertex color interpolation {frame}")
        if frame.startswith("camera line ") and len(frame.split()) == 4:
            pixels = ref[i * stride + 32:(i + 1) * stride]
            empty = frame.startswith("camera line empty ")
            if any(pixels[3::4]) == empty:
                raise AssertionError(f"unexpected line coverage {frame}")
        if frame.startswith("linear grid "):
            pixels = ref[i * stride + 32:(i + 1) * stride]
            if min(pixels[3::4]) != 255 or len(set(pixels[::4])) < 100:
                raise AssertionError(f"missing linear samples {frame}")
