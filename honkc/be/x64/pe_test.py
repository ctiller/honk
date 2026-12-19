"""Exercise the x64 Windows linker from WSL in a Windows checkout."""
import argparse
from pathlib import Path
import shlex
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[3]
DLL = """#include <stdint.h>
__declspec(dllexport) int gs_catch_abort(int k) { return 3 * k; }
__declspec(dllexport) int gs_atomic_load(int k) { return 5 * k; }
__declspec(dllexport) double mixed(int64_t a, int64_t b, int64_t c, int64_t d,
                                   int64_t e, int64_t f, int64_t g, double h, float i) {
    if (a != 1 || b != 2 || c != 3 || d != 4 || e != 5 || f != 6 || g != 7) return -1;
    return h + 2 * i;
}
"""
MIXED = """import os;
extern "mixed.dll" {
    fn triple(k: i32) -> i32 = "gs_catch_abort";
    fn gs_atomic_load(k: i32) -> i32;
    fn mixed(a: i64, b: i64, c: i64, d: i64, e: i64, f: i64, g: i64, h: f64, i: f32) -> f64;
}
program main() -> i64 / { Foreign } {
    if triple(7) != 21 || gs_atomic_load(7) != 35 {
        return 2;
    }
    if mixed(1, 2, 3, 4, 5, 6, 7, 8.5, 0.25) != 9.0 {
        return 1;
    }
    0
}
"""


def aggregate(n):
    params = ", ".join([f"a{i}: i64" for i in range(n)] + ["text: const u8[:]"])
    args = ", ".join([str(i) for i in range(n)] + ['"abc"'])
    return f"""import os;
extern "mixed.dll" {{ fn take({params}) -> i64; }}
program main() -> i64 / {{ Foreign }} {{ take({args}) }}
"""


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--honkc", type=Path, required=True)
    parser.add_argument("--cc", default="x86_64-w64-mingw32-gcc")
    args = parser.parse_args()
    flags = "-std=c99 -pedantic -Wall -Wextra -Werror"
    with tempfile.TemporaryDirectory(dir=ROOT / "build") as tmp:
        work = Path(tmp)
        # Target selection must test the prefix even when the triple
        # also appears later in a cross-toolchain wrapper's name.
        cc = work / "x86_64-w64-mingw32-x86_64-w64-mingw32-gcc"
        cc.write_text(f'#!/bin/sh\nexec {shlex.quote(args.cc)} {flags} "$@"\n')
        cc.chmod(0o755)
        build = [args.honkc.resolve(), "build", "--backend", "x64", "--cc", cc,
                 "--no-debug", "--trust=unverified"]
        source = work / "mixed.honk"
        source.write_text(MIXED)
        subprocess.run([cc, "-shared", "-x", "c", "-", "-o", work / "mixed.dll"],
                       input=DLL.encode(), check=True)
        for opt in ("-O0", "-O1"):
            for program, expected in [(source, b""), (Path(__file__).with_suffix(".honk").resolve(), b"12375")]:
                exe = work / (program.stem + ".exe")
                subprocess.run([*build, opt, program, "-o", exe], cwd=ROOT, check=True)
                if subprocess.check_output([exe], cwd=work, timeout=30) != expected:
                    raise ValueError(f"unexpected DLL result for {program} at {opt}")
        # MinGW normally supplies an extension, but -o names one
        # exact file. A neighboring executable must survive the build.
        source.write_text("program main() -> i64 / {} { 17 }\n")
        target = work / "scene"
        sibling = target.with_suffix(".exe")
        target.write_bytes(b"old")
        sibling.write_bytes(b"neighbor")
        subprocess.run([*build, "-O0", source, "-o", target], cwd=ROOT, check=True)
        if target.read_bytes()[:2] != b"MZ" or sibling.read_bytes() != b"neighbor":
            raise ValueError("extensionless output did not respect -o")
        target.replace(work / "launch.exe")
        if subprocess.run([work / "launch.exe"], timeout=30).returncode != 17:
            raise ValueError("wrong program published")
        command = [build[0], "run", *build[2:], "-O0", source]
        result = subprocess.run(command, cwd=ROOT, timeout=120)
        if result.returncode != 17:
            raise ValueError(f"run returned {result.returncode}, expected 17")
        for count in (0, 63, 64):
            source.write_text(aggregate(count))
            exe = work / "bad.exe"
            result = subprocess.run([*build, "-O0", source, "-o", exe], cwd=ROOT, capture_output=True)
            if not result.returncode or b"Win64 library arguments passed by aggregate value" not in result.stderr or exe.exists():
                raise ValueError(f"expected aggregate rejection after {count} scalars: {result}")
        print("Win64 mixed arguments, DLL results and aggregate rejections passed")


if __name__ == "__main__":
    main()
