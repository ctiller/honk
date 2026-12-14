"""Run with --honkc build/honkc-shader from the repository root.

Requires spirv-val on PATH and a system Vulkan driver. No skipped GPU check
counts as success. All shaders, including the CPU pixel oracle, are Honk.
"""
import argparse
from pathlib import Path
import subprocess
import sys
import tempfile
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


def resource_type_cases(compiler, build):
    with tempfile.TemporaryDirectory(dir=build) as tmp:
        lib, path = Path(tmp) / "lib.honk", Path(tmp) / "main.honk"

        def reject(source):
            path.write_text(source)
            p = run([compiler, "check", path], ok=False)
            if b"resource type does not match" not in p.stderr:
                raise AssertionError(p.stderr)

        for effect, operation, handler, args in (("Uniform", "get", "PushConst", ""),
                                                 ("ReadStorage", "slice", "ReadStorageBuf", ", 0, 3")):
            lib.write_text("namespace lib; import std.gpu; let N = 4;\n"
                           f"verified(abortfree) program fetch<U: gpu::{effect}<u32[N]>>(x: u32) -> u32 / {{ U }} "
                           f"{{ let data = U::{operation}(); x }}\n")
            prefix = ("import .lib; import std.gpu; import std.lower; let N = 1;\n"
                      "program main() / {} { with lower::SpirV { ")
            suffix = " } }\n"
            good = f"let a = lower(lib::fetch<gpu::{handler}<u32[0x4]{args}>>);"
            bad = f"let b = lower(lib::fetch<gpu::{handler}<u32[N]{args}>>);"
            path.write_text(prefix + good + suffix)
            run([compiler, "check", path])
            reject(prefix + bad + suffix)
            reject(prefix + good + bad + suffix)
        host = ("import std.gpu;\n"
                "verified(abortfree) program fetch<U: gpu::Uniform<u32[2]>>(x: u32) -> u32 / { U } "
                "{ let data = U::get(); data[1] }\n"
                "program main() / {} { let v: u32[2] = [1, 2]; with gpu::HostUniform<u32[2]>(v) "
                "{ let a = fetch<gpu::Uniform<u32[0x2]>>.build(0u32).run(); } }\n")
        path.write_text(host)
        run([compiler, "check", path])
        reject(host.replace("0x2", "1"))
    print("host and GPU resource types match by resolved dimensions")


def resource_row_cases(compiler, build):
    path = build / "shader-reject-resource-row.honk"
    # Host specialization erases resource parameters. The program entry
    # must still be checked against its original declaration.
    for params in ("U: gpu::Uniform<u32>", "S: gpu::ReadStorage<u32>",
                   "S: gpu::ReadStorage<u32>, U: gpu::Uniform<u32>", "C: Local", "T"):
        path.write_text("import std.gpu; capability Local { fn read() -> u32; }\n"
                        f"program main<{params}>() -> i64 / {{}} {{ 42 }}\n")
        p = run([compiler, "check", path], ok=False)
        if b"program main must be non-generic" not in p.stderr:
            raise AssertionError(p.stderr)
    with tempfile.TemporaryDirectory(dir=build) as tmp:
        lib, root = Path(tmp) / "lib.honk", Path(tmp) / "main.honk"
        lib.write_text("import std.gpu; program main<U: gpu::Uniform<u32>>() -> i64 / {} { 42 }\n")
        root.write_text("import .lib; program main() / {} {}\n")
        run([compiler, "check", root])
    print("generic main rejected in the root and ignored in an import")
    for entry in ("with lower::SpirV { lower(fetch<gpu::PushConst<u32>>) }",
                  "with gpu::HostUniform<u32>(v) { fetch<gpu::Uniform<u32>>.build(0u32).run() }"):
        source = ("import std.lower; import std.gpu;\n"
                  "verified(abortfree) program fetch<U: gpu::Uniform<u32>>(x: u32) -> u32 / { U } "
                  "{ let data = U::get(); x + data }\n"
                  f"program main() / {{}} {{ let v: u32 = 1; let result = {entry}; }}\n")
        path.write_text(source)
        run([compiler, "check", path])
        for row in ("U<Missing>", "U<u32>", "excl U", "excl(get) U", "::U"):
            path.write_text(source.replace("{ U }", "{ " + row + " }"))
            p = run([compiler, "check", path], ok=False)
            if b"bare name in the effect row" not in p.stderr:
                raise AssertionError(p.stderr)
        path.write_text(source.replace("U::get()", "U<Missing>::get()"))
        p = run([compiler, "check", path], ok=False)
        if b"GPU resource access takes no arguments" not in p.stderr:
            raise AssertionError(p.stderr)
    print("invalid resource rows and member qualifiers rejected on both targets")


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
    resource_type_cases(compiler, build)
    resource_row_cases(compiler, build)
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
        "wrapping float conversion": tone("""let signed = (x * 8.0 - 4.0) as! i32;
    let unsigned = (x * 8.0 - 4.0) as! u32;
    let big: f32 = 4294967808.0 + x;
    let inf = x / 0.0f32;
    if unsigned != signed as! u32 || big as! u32 != 512u32 { return 0.0; }
    if inf as! u32 != 0u32 || (inf - inf) as! i32 != 0i32 { return 0.0; }
    return (signed + 4.0f32) * 0.125;"""),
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
        if name == "wrapping float conversion" and expected[0:32:4] != bytes([32, 64, 96, 128, 128, 159, 191, 223]):
            raise AssertionError("the independent conversion reference disagrees with native Honk")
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

    uniform_cases = [
        ("oversize", "u32[33]", "with lower::SpirV { lower(bad<gpu::PushConst<Data>>) }", "1..128 bytes"),
        ("boolean", "bool", "with lower::SpirV { lower(bad<gpu::PushConst<Data>>) }", "1..128 bytes"),
        ("wrong-type", "f32", "with lower::SpirV { lower(bad<gpu::PushConst<u32>>) }", "resource type does not match"),
        ("cpu-target", "f32", "with lower::HostC { lower(bad<gpu::PushConst<Data>>) }", "expected SpirV"),
        ("cpu-build", "f32", "bad<gpu::PushConst<Data>>.build(1.0).run()", "PushConst is GPU-only"),
        ("cpu-with", "f32", "with gpu::PushConst<Data> { 0 }", "PushConst is GPU-only"),
    ]
    for name, field, expression, message in uniform_cases:
        path = build / f"shader-reject-push-{name}.honk"
        path.write_text("import std.lower; import std.gpu;\n"
                        f"struct Data {{ value: {field} }}\n"
                        "verified(abortfree) program bad<U: gpu::Uniform<Data>>(x: f32) -> f32 / { U } "
                        "{ let data = U::get(); x }\n"
                        f"program main() / {{}} {{ let result = {expression}; }}\n")
        p = run([compiler, "check", "-O2", path], ok=False)
        if message.encode() not in p.stderr:
            raise AssertionError(f"{name}: wrong rejection: {p.stderr.decode(errors='replace')}")
    print(f"{len(uniform_cases)} uniform rejection cases passed")

    for name, field, init, path_to_value in (("field", "u32", "0", ".x"),
                                            ("element", "u32[1]", "[0]", ".x[0]"),
                                            ("nested", "Inner", "Inner {}", ".x.y")):
        path = build / f"shader-push-write-{name}.honk"
        for target in ("gpu", "host"):
            entry = ("program main() / {} { let code = with lower::SpirV { lower(test<gpu::PushConst<View>>) }; }"
                     if target == "gpu" else
                     "program main() / {} { let view = View {}; with gpu::HostUniform<View>(view) "
                     "{ let x = test<gpu::Uniform<View>>.build(12u32).run(); } }")

            def write_test(decl, root):
                value = root + path_to_value
                path.write_text("import std.lower; import std.gpu;\n"
                                "struct Inner { y: u32 = 0 }\n"
                                f"struct View {{ x: {field} = {init} }}\n"
                                "verified(abortfree) program test<U: gpu::Uniform<View>>(i: u32) -> u32 / { U } "
                                f"{{ {decl}{value} = i; return {value}; }}\n{entry}\n")

            write_test("", "U::get()")
            p = run([compiler, "check", "-O2", path], ok=False)
            if b"cannot assign through this path" not in p.stderr:
                raise AssertionError(f"{target} {name}: wrong rejection: {p.stderr.decode(errors='replace')}")
            write_test("let local = U::get(); ", "local")
            run([compiler, "check", "-O2", path])
    print("uniform field, nested field and element writes rejected on both targets, local copies accepted")

    storage_cases = [
        ("element", "bool", "bool, 0, 1", "x", "packed numeric element"),
        ("type", "u32", "f32, 0, 1", "x", "resource type does not match"),
        ("missing-binding", "u32", "u32, 0", "x", "ReadStorageBuf"),
        ("overflow", "u32", "u32, 0, 4294967296", "x", "ReadStorageBuf"),
        ("suffix-range", "u32", "u32, 0, 256u8", "x", "ReadStorageBuf"),
        ("unchecked", "u32", "u32, 0, 1", "data[x]", "keeps a bounds check"),
        ("wide-length", "u32", "u32, 0, 1", "if x < data.len { return data[x]; } 0", "integer width"),
        ("off-by-one", "u32", "u32, 0, 1", "if x < ((data.len + 1) as! u32) { return data[x]; } 0", "keeps a"),
        ("reverse", "u32", "u32, 0, 1", "if x >= (data.len as! u32) { return data[x]; } 0", "keeps a bounds check"),
        ("array-slice", "u32", "u32, 0, 1", "let a: u32[2] = [1, 2]; take(a, x)", "storage slice variable"),
        ("field-slice", "u32", "u32, 0, 1", "let a: u32[2] = [1, 2]; take(Pair { v: a }.v, x)", "storage slice variable"),
        ("element-slice", "u32[2]", "u32[2], 0, 1", "if x < (data.len as! u32) { return take(data[x], x); } 0",
         "storage slice variable"),
        ("uniform-slice", "u32", "u32, 0, 1", "take(U::get(), x)", "storage slice variable"),
        ("host", "u32", "u32, 0, 1", "x", "ReadStorageBuf is GPU-only"),
        ("with", "u32", "u32, 0, 1", "x", "ReadStorageBuf is GPU-only"),
    ]
    for name, element, args, body, message in storage_cases:
        path = build / f"shader-reject-storage-{name}.honk"
        handler = f"gpu::ReadStorageBuf<{args}>"
        bound = f"S: gpu::ReadStorage<{element}>"
        effects = "S"
        if name == "uniform-slice":
            bound += ", U: gpu::Uniform<u32[2]>"
            effects += ", U"
            handler += ", gpu::PushConst<u32[2]>"
        expression = f"with lower::SpirV {{ lower(bad<{handler}>) }}"
        if name == "host":
            expression = f"bad<{handler}>.build(0u32).run()"
        if name == "with":
            expression = f"with {handler} {{ 0 }}"
        path.write_text("import std.lower; import std.gpu;\nstruct Pair { v: u32[2] }\n"
                        "verified(abortfree) fn take(a: const u32[:], i: u32) -> u32 / {} "
                        "{ if i < (a.len as! u32) { return a[i]; } 0 }\n"
                        f"verified(abortfree) program bad<{bound}>(x: u32) -> u32 / {{ {effects} }} "
                        f"{{ let data = S::slice(); {body} }}\n"
                        f"program main() / {{}} {{ let result = {expression}; }}\n")
        p = run([compiler, "check", "-O2", path], ok=False)
        if message.encode() not in p.stderr:
            raise AssertionError(f"{name}: wrong rejection: {p.stderr.decode(errors='replace')}")
    print(f"{len(storage_cases)} read storage rejection cases passed")
    with tempfile.TemporaryDirectory(dir=build) as tmp:
        path = Path(tmp) / "shadow.honk"
        (path.parent / "lib.honk").write_text(
            "namespace gpu; struct ReadStorageBuf<T, U> { element: T, other: U }\n")
        local = ("import .lib; fn second(a: gpu::ReadStorageBuf<u32, f32>) -> f32 { a.other }\n"
                 "program main() -> i64 / {} { 0 }\n")
        path.write_text(local)
        run([compiler, "check", path])
        path.write_text(local.replace("u32, f32", "u32, 1"))
        p = run([compiler, "check", path], ok=False)
        if b"expected a type argument" not in p.stderr:
            raise AssertionError(p.stderr)
        path.write_text("import std.gpu;\n"
                        "verified(abortfree) program fetch<U: gpu::Uniform<u32>>(x: u32) -> u32 / { U } "
                        "{ let v = U::get(); x + v }\n"
                        "program main() -> i64 / {} { let a: u32 = 5; with gpu::HostUniform<u32>(a) { "
                        "let b: u32 = 9; with gpu::HostUniform<u32>(b) { "
                        "if fetch.build(2u32).run() != 11 { return 2; } } "
                        "if fetch<gpu::Uniform<u32>>.build(2u32).run() == 7 { return 0; } } return 1; }\n")
        run([compiler, "run", path])
    for ns in ("gpu", "std::gpu", "::std::gpu"):
        path = build / "shader-storage-qualified.honk"
        path.write_text("import std.lower; import std.gpu;\n"
                        f"verified(abortfree) program fetch<S: {ns}::ReadStorage<u32>>(x: u32) -> u32 / {{ S }} "
                        "{ let data = S::slice(); if x < (data.len as! u32) { return data[x]; } 0 }\n"
                        "program main() / {} { let code = with lower::SpirV { "
                        f"lower(fetch<{ns}::ReadStorageBuf<u32, 0u32, 1u8>>) }}; }}\n")
        run([compiler, "check", path])


if __name__ == "__main__":
    main()
