"""Run with --honkc build/honkc-shader from the repository root.

Requires spirv-val on PATH and a system Vulkan driver. No skipped GPU check
counts as success. All shaders, including the CPU pixel oracle, are Honk.
"""
import argparse
from pathlib import Path
import subprocess
import sys
import division_cases

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]


def run(args, *, ok=True):
    p = subprocess.run([str(a) for a in args], cwd=ROOT, capture_output=True, timeout=180)
    if (p.returncode == 0) != ok:
        raise AssertionError(f"{args}: exit {p.returncode}\n{p.stdout.decode(errors='replace')}\n{p.stderr.decode(errors='replace')}")
    return p


def replace_function(source, start, end, replacement):
    if source.count(start) != 1 or source.count(end) != 1:
        raise AssertionError("shader fixture function boundaries changed")
    a, b = source.index(start), source.index(end)
    if a >= b:
        raise AssertionError("shader fixture function order changed")
    return source[:a] + replacement + "\n\n" + source[b:]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--honkc", type=Path, required=True)
    ap.add_argument("--opt", type=int, choices=(0, 1, 2), action="append")
    ap.add_argument("--case", action="append", help="run only the named render variant (repeatable)")
    ap.add_argument("--windows-python", type=Path, help="from WSL, use this Windows Python for Vulkan")
    ap.add_argument("--device", type=int, default=0)
    args = ap.parse_args()
    compiler = args.honkc.resolve()
    build = ROOT / "build"
    build.mkdir(exist_ok=True)
    run([compiler, "check", HERE / "testdata/identity.honk"])
    run([compiler, "run", "--stdlib", ROOT / "honkc", HERE / "interface_test.honk"])
    source = (HERE / "testdata/raster.honk").read_text()
    loop = """var v = x;
    var i: u32 = 0;
    while i < 2u32 && x >= 0.0f32 {
        v = v * 0.5;
        i = i + 1u32;
        if x > 0.75f32 { break; }
    }
    if x < 0.5 { return v; }
    return 1.0 - v;"""
    def tone(body):
        return replace_function(source, "verified(abortfree) fn tone(", "verified(abortfree) program shade(",
                                "verified(abortfree) fn tone(x: f32) -> f32 / {} { " + body + " }")

    aggregate = replace_function(source, "verified(abortfree) program shade(", "program main(",
                                 "verified(abortfree) program shade(color: f32[4]) -> f32[4] / {} { comparisons(color) }")
    divisions = replace_function(source, "verified(abortfree) program shade(", "program main(",
                                 "verified(abortfree) program shade(color: f32[4]) -> f32[4] / {} { division_case(color) }")
    variants = {
        "original": source,
        "changed helper": tone("if x < 0.5 { x * 0.25 } else { 1.0 - x * 0.25 }"),
        "loop and early return": tone(loop),
        "integer conversion": tone("let n: u32 = if x < 0.5 { 1u32 } else { 2u32 }; n * x * 0.25"),
        "aggregate equality": (HERE / "testdata/aggregate.honk").read_text() + aggregate,
        "separate rounding": tone("""let a = 1.0 + x * 0.0001220703125;
    let b = 1.0 - x * 0.0001220703125;
    let v = a * b - 1.0;
    if v == 0.0 { 1.0 } else { 0.0 }"""),
        "literal rounding": tone("""let a: f32 = 1.0000000596046448 + x;
    let b: f32 = 1.00000011920928955078125 + x;
    if a == b { return 1.0; } return 0.0;"""),
        "division rounding": tone("""let a: f32 = if x < 0.5 { 1.3125 } else { 1.5625 };
    let b: f32 = if x < 0.5 { 3.139062404632568359375 } else { 3.170312404632568359375 };
    let want: f32 = if x < 0.5 { 0.41811847686767578125 } else { 0.492853641510009765625 };
    if a / b == want { return 1.0; } return 0.0;"""),
        "division boundaries": division_cases.shader() + divisions,
    }
    if args.case and any(name not in variants for name in args.case):
        ap.error("unknown render case; choose from " + ", ".join(variants))
    baselines = {}
    for opt in (args.opt or (0, 1, 2)):
        run([compiler, "run", f"-O{opt}", HERE / "testdata/equality.honk"])
        run(["spirv-val", "--target-env", "vulkan1.1", build / "shader-equality.spv"])
    for opt, name in ((o, n) for o in (args.opt or (0, 1, 2)) for n in variants if not args.case or n in args.case):
        run([compiler, "check", f"-O{opt}", HERE / "testdata/index.honk"])
        run([compiler, "check", f"-O{opt}", HERE / "testdata/mixed.honk"])
        case = build / "shader-case.honk"
        case.write_text(variants[name])
        for file in ("shader-vertex.spv", "shader-fragment.spv", "shader-host.rgba", "shader-vulkan.rgba"):
            (build / file).unlink(missing_ok=True)
        run([compiler, "run", f"-O{opt}", case])
        for stage in ("vertex", "fragment"):
            run(["spirv-val", "--target-env", "vulkan1.1", build / f"shader-{stage}.spv"])
        gpu = build / "shader-vulkan.rgba"
        paths = [HERE / "vulkan_pixels.py", build / "shader-vertex.spv", build / "shader-fragment.spv", gpu]
        runner = [sys.executable] + [str(p) for p in paths]
        if args.windows_python:
            runner = [str(args.windows_python)] + [
                subprocess.check_output(["wslpath", "-w", str(p)]).decode().strip() for p in paths]
        p = subprocess.run(runner + ["8", str(args.device)],
                           cwd=ROOT, capture_output=True, timeout=120)
        diagnostics = p.stdout + p.stderr
        if p.returncode or b"Validation Error" in diagnostics or b"VUID-" in diagnostics:
            raise AssertionError(diagnostics.decode(errors="replace"))
        actual = gpu.read_bytes()
        expected = (build / "shader-host.rgba").read_bytes()
        if name == "division boundaries" and expected != bytes([255] * 256):
            raise AssertionError("the independent division reference disagrees with native Honk")
        if len(actual) != 256 or len(expected) != 256:
            raise AssertionError("the 8x8 RGBA readback has the wrong size")
        errors = [abs(a - b) for a, b in zip(actual, expected)]
        if max(errors) > 1:
            raise AssertionError(f"GPU/CPU mismatch: {sum(e > 1 for e in errors)} channels; max error {max(errors)}")
        if name == "changed helper" and opt in baselines and actual == baselines[opt]:
            raise AssertionError("changing the Honk helper did not change the rendered image")
        if name == "original":
            baselines[opt] = actual
        print(f"-O{opt} {name}: 64 pixels, max channel error {max(errors)}", flush=True)

    cases = [
        ("no-proof", "program bad(x: f32) -> f32 / {} { x }", "verified(abortfree)"),
        ("boolean-port", "verified(abortfree) program bad(x: bool) -> f32 / {} { if x { 1.0 } else { 0.0 } }", "stage locations"),
        ("wide-port", "verified(abortfree) program bad(x: f64) -> f64 / {} { x }", "stage locations"),
        ("array-one", "verified(abortfree) program bad(x: f32[1]) -> f32[1] / {} { x }", "two to four"),
        ("unproved-index", "verified(abortfree) program bad(i: u32) -> f32 / {} { let a: f32[2] = [0.0, 1.0]; a[i] }", "keeps a bounds check"),
        ("assumed-index", "verified(abortfree) program bad(i: u32) -> f32 / {} { let a: f32[2] = [0.0, 1.0]; a[i] by { sorry(); } }", "forbids sorry"),
        ("compute", "verified(abortfree) program bad(i: gpu::GlobalId) / {} {}", "compute entry points"),
        ("wrong-builtin", "verified(abortfree) program bad(i: gpu::VertexIndex) -> f32 / {} { 0.0 }", "invalid stage interface"),
        ("foreign-call", "extern fn host_value() -> u32; verified(abortfree) program bad() -> u32 / { Foreign } { host_value() }", "foreign, recursive and thread calls"),
    ]
    for name, shader, message in cases:
        path = build / f"shader-reject-{name}.honk"
        path.write_text("import os; import std.lower; import std.gpu;\n" + shader +
                        "\nprogram main() / { Stdio, Foreign } { let b = with lower::SpirV { lower(bad) }; print(f\"{b.len}\"); }\n")
        p = run([compiler, "check", "-O2", path], ok=False)
        if message and message.encode() not in p.stderr:
            raise AssertionError(f"{name}: wrong rejection: {p.stderr.decode(errors='replace')}")
    print(f"{len(cases)} shader rejection cases passed")


if __name__ == "__main__":
    main()
