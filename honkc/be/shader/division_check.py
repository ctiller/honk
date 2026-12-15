"""Observe exact GPU quotient bits, bypassing float comparison's allowed FTZ.

The observer changes only the final framebuffer store: bitcast its first float
to u32 and encode its four bytes as RGBA8. The compiled arithmetic is untouched.
"""
import argparse
from pathlib import Path
import struct
import sys

import division_cases as cases
from check import HERE, ROOT, replace_function, run


def observe_bits(data):
    words = list(struct.unpack(f"<{len(data) // 4}I", data))
    instructions = []
    at = 5
    while at < len(words):
        count, op = words[at] >> 16, words[at] & 65535
        assert count and at + count <= len(words)
        instructions.append((op, words[at + 1:at + count]))
        at += count
    types = {args[0]: (op, args[1:]) for op, args in instructions if 19 <= op <= 33}
    outputs = [(args[0], args[1]) for op, args in instructions if op == 59 and args[2] == 3]
    assert len(outputs) == 1
    assert any(op == 15 and args[0] == 4 for op, args in instructions)
    pointer, output = outputs[0]
    assert types[pointer][0] == 32
    vector = types[pointer][1][1]
    assert types[vector][0] == 23 and types[vector][1][1] == 4
    floating = types[vector][1][0]
    assert types[floating] == (22, [32])
    next_id = words[3]

    def fresh():
        nonlocal next_id
        result = next_id
        next_id += 1
        return result

    declarations = []
    uint = next((i for i, value in types.items() if value == (21, [32, 0])), None)
    if uint is None:
        uint = fresh()
        declarations.append((21, [uint, 32, 0]))
    constants = {}
    for value in (0, 8, 16, 24, 255):
        constants[value] = fresh()
        declarations.append((43, [uint, constants[value], value]))
    scale = fresh()
    declarations.append((43, [floating, scale, struct.unpack("<I", struct.pack("<f", 255.0))[0]]))
    result = []
    inserted = False
    stores = 0
    for op, args in instructions:
        if op == 54 and not inserted:
            result.extend(declarations)
            inserted = True
        if op != 62 or args[0] != output:
            result.append((op, args))
            continue
        stores += 1
        scalar, bits = fresh(), fresh()
        result.extend([(81, [floating, scalar, args[1], 0]), (124, [uint, bits, scalar])])
        channels = []
        for shift in (0, 8, 16, 24):
            shifted, byte, converted, channel = fresh(), fresh(), fresh(), fresh()
            result.extend([
                (194, [uint, shifted, bits, constants[shift]]),
                (199, [uint, byte, shifted, constants[255]]),
                (112, [floating, converted, byte]),
                (136, [floating, channel, converted, scale]),
            ])
            channels.append(channel)
        rgba = fresh()
        result.extend([(80, [vector, rgba, *channels]), (62, [output, rgba])])
    assert inserted and stores == 1
    encoded = words[:5]
    encoded[3] = next_id
    for op, args in result:
        encoded.extend([((len(args) + 1) << 16) | op, *args])
    return struct.pack(f"<{len(encoded)}I", *encoded)


def nan(bits):
    return bits & 0x7f800000 == 0x7f800000 and bits & 0x7fffff != 0


def same(actual, expected):
    return actual == expected or nan(actual) and nan(expected) and actual & 0x400000 != 0


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--honkc", type=Path, required=True)
    parser.add_argument("--device", type=int, action="append")
    parser.add_argument("--opt", type=int, choices=(0, 1, 2), action="append")
    args = parser.parse_args()
    source = (HERE / "testdata/raster.honk").read_text()
    operands = cases.operands()
    helpers = cases.choose("dividend", [cases.literal(a) for a, _ in operands])
    helpers += cases.choose("divisor", [cases.literal(b) for _, b in operands])
    source = replace_function(source, "verified(abortfree) program shade(", "program main(",
                              "verified(abortfree) program shade(color: f32[4]) -> f32[4] / {} { [dividend(color) / divisor(color), 0.0, 0.0, 1.0] }")
    main_start = source.index("program main(")
    source = "import binary;\n" + helpers + source[:main_start] + """
program main() -> i64 / { Os, Foreign } {
    let vs = with lower::SpirV { lower(vertex) };
    let fs = with lower::SpirV { lower(shade) };
    match Fs::write_file("build/shader-vertex.spv", vs) { Err e => { return 1; }, _ => {} }
    match Fs::write_file("build/shader-fragment.spv", fs) { Err e => { return 2; }, _ => {} }
    var bytes: u8[>..] = [];
    for y in 0..8 { for x in 0..8 {
        let color: f32[4] = [(x + 0.5) / 8.0, (y + 0.5) / 8.0, 0.0, 1.0];
        let invocation = shade.build(color);
        let value = invocation.run();
        let bits = binary::bits_of_f32(value[0]);
        for k in 0..4 { bytes.push(((bits >> (k * 8)) & 255) as! u8); }
    } }
    match Fs::write_file("build/shader-host.rgba", bytes) { Err e => { return 3; }, _ => {} }
    return 0;
}
"""
    build = ROOT / "build"
    path = build / "division-bits.honk"
    path.write_text(source)
    reference = [struct.unpack("<I", struct.pack("<f", cases.quotient(a, b)))[0] for a, b in operands]
    for opt in args.opt or (0, 1, 2):
        run([args.honkc.resolve(), "run", f"-O{opt}", path])
        cpu = struct.unpack("<64I", (build / "shader-host.rgba").read_bytes())
        assert all(same(a, b) for a, b in zip(cpu, reference)), "native division disagrees with reference"
        fragment = build / "shader-fragment.spv"
        run(["spirv-val", "--target-env", "vulkan1.1", fragment])
        observed = build / "division-observed.spv"
        observed.write_bytes(observe_bits(fragment.read_bytes()))
        run(["spirv-val", "--target-env", "vulkan1.1", observed])
        for device in args.device or (0, 1):
            output = build / "division-observed.rgba"
            result = run([sys.executable, HERE / "vulkan_pixels.py", build / "shader-vertex.spv", observed, output, 8, device])
            assert not result.stdout and not result.stderr, (result.stdout, result.stderr)
            gpu = struct.unpack("<64I", output.read_bytes())
            errors = [(i, hex(a), hex(b), operands[i]) for i, (a, b) in enumerate(zip(gpu, reference)) if not same(a, b)]
            if errors:
                raise AssertionError(f"-O{opt} device {device}: {errors}")
            print(f"-O{opt} device {device}: 64 division results matched bitwise (NaNs by class)", flush=True)


if __name__ == "__main__":
    main()
