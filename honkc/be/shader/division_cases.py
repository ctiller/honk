"""Independent binary32 division inputs, including rounding and class boundaries."""
import math
import random
import struct


def f32(bits):
    return struct.unpack("<f", struct.pack("<I", bits))[0]


def quotient(a, b):
    if math.isnan(a) or math.isnan(b) or (a == 0 and b == 0) or (math.isinf(a) and math.isinf(b)):
        return math.nan
    sign = math.copysign(1.0, a) * math.copysign(1.0, b)
    if b == 0 or math.isinf(a):
        return math.copysign(math.inf, sign)
    if a == 0 or math.isinf(b):
        return math.copysign(0.0, sign)
    # A quotient of binary32 significands has enough separation from a
    # binary32 midpoint for binary64 division followed by packing to round it.
    try:
        return struct.unpack("<f", struct.pack("<f", a / b))[0]
    except OverflowError:
        return math.copysign(math.inf, sign)


def literal(value):
    inf = "(3.4028234663852886e38f32 * 2.0f32)"
    if math.isnan(value):
        return f"({inf} - {inf})"
    if math.isinf(value):
        return inf if value > 0 else "-" + inf
    return repr(value) + "f32"


def choose(name, values, ty="f32"):
    def row(values):
        result = values[-1]
        for i in range(6, -1, -1):
            result = f"if color[0] < {(i + 1) / 8}f32 {{ {values[i]} }} else {{ {result} }}"
        return result
    rows = [row(values[i:i + 8]) for i in range(0, 64, 8)]
    result = rows[-1]
    for i in range(6, -1, -1):
        result = f"if color[1] < {(i + 1) / 8}f32 {{ {rows[i]} }} else {{ {result} }}"
    return f"verified(abortfree) fn {name}(color: f32[4]) -> {ty} / {{}} {{ {result} }}\n"


def operands():
    pairs = [
        (0x3f800000, 0x40400000), (0xbf800000, 0x40400000),
        (0x3f800000, 0xc0400000), (0xbf800000, 0xc0400000),
        (0x00800000, 0x3f800001), (0x007fffff, 0x00800000),
        (1, 0x40000000), (3, 0x40000000), (5, 0x40000000),
        (0x80000001, 0x40000000), (0x00800000, 0x4b000000),
        (0x017fffff, 0x40800000), (0x817fffff, 0x40800000),
        (0x7f7fffff, 0x3f7fffff), (1, 0x40000001),
        (0x7f7fffff, 1), (1, 0x7f7fffff), (0x7f7fffff, 0x3f000000),
        (0, 0), (0x80000000, 0), (0, 0xbf800000),
        (0x80000000, 0xbf800000), (0xbf800000, 0),
        (0x3f800000, 0x80000000), (0x7f800000, 0x7f800000),
        (0x3f800000, 0xff800000), (0xff800000, 0xbf800000),
        (0x7fc00000, 0x3f800000), (0x3f800000, 0x7fc00000),
    ]
    rng = random.Random(0xD1A1DE)
    while len(pairs) < 64:
        pairs.append((rng.getrandbits(32), rng.getrandbits(32)))
    return [(f32(a), f32(b)) for a, b in pairs]


def shader():
    cases = operands()
    answers = [quotient(a, b) for a, b in cases]
    source = choose("dividend", [literal(a) for a, _ in cases])
    source += choose("divisor", [literal(b) for _, b in cases])
    source += choose("quotient_value", [literal(0.0 if math.isnan(v) else v) for v in answers])
    source += choose("quotient_nan", [str(math.isnan(v)).lower() for v in answers], "bool")
    source += choose("quotient_zero", [str(v == 0).lower() for v in answers], "bool")
    # NaN expectation is a boolean literal, independent of the GPU's ability to
    # construct a NaN. Check zero's sign through its reciprocal as well.
    source += choose("zero_reciprocal", [literal(math.copysign(math.inf, v) if v == 0 else 1.0) for v in answers])
    source += """
verified(abortfree) fn division_case(color: f32[4]) -> f32[4] / {} {
    let a = dividend(color);
    let b = divisor(color);
    let got = a / b;
    let expected = quotient_value(color);
    let good = if quotient_nan(color) { got != got }
        else { got == expected && (!quotient_zero(color) || 1.0 / got == zero_reciprocal(color)) };
    let v: f32 = if good { 1.0 } else { 0.0 };
    [v, v, v, 1.0]
}
"""
    return source
