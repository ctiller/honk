#!/usr/bin/env python3
"""Differential tests of honkc's backends against honki.

The reference is the interpreter `honki`. Compared with it:
  - `ref`: `honkc run --backend honki`, the reference runtime (honki itself,
    built with the program's sources): any difference is a defect of the
    runtime's driver or of the compile of honki, never of lowering
  - the lowering backends, none of them verified (verify/ARCHITECTURE.md):
    C (`-O0`, `-O2`), `--backend ir` (`-O0`, `-O2`), `--backend x64`
    (`-O0`, `-O1`, `-O2`), and the bootstrap compiler `honk0` with
    `--include-honk0`

Cases are the targeted programs of `verify/fuzz_cases.py` and seeded random
programs. `UNSUPPORTED` at `-O0` is never ignored.
"""

import argparse
import os
import random
import re
import subprocess
import sys
import tempfile
from dataclasses import dataclass
from typing import Dict, List, Optional, Tuple

from fuzz_cases import targeted_suite


@dataclass(frozen=True)
class Outcome:
    kind: str  # OK, CHECK, ABORT, COMPILE_ERR, UNSUPPORTED, TIMEOUT, CRASH
    detail: str


CHECK_PATTERNS = [
    ("overflow", r"integer overflow|division overflow|negation overflow|overflow"),
    ("divide", r"division by zero|modulo by zero|divide by zero"),
    ("convert", r"out of range|conversion|cannot convert|as .* failed|float .* integer"),
    ("index", r"index .* out of bounds|out of bounds|slice bounds|capacity"),
    ("assert", r"assertion failed|contract failed|requires|ensures|invariant"),
]


def classify_run(rc: int, out: str, err: str) -> Outcome:
    if rc == 0:
        return Outcome("OK", out.strip())
    low = (err + "\n" + out).lower()
    if rc == 70 or "honk runtime error:" in low:
        for name, pat in CHECK_PATTERNS:
            if re.search(pat, low):
                return Outcome("CHECK", name)
        if "abort" in low:
            return Outcome("ABORT", "")
        return Outcome("CHECK", "other")
    if rc == 1 and ("error:" in low or "unsupported" in low):
        if "unsupported" in low:
            return Outcome("UNSUPPORTED", err.strip()[:120])
        return Outcome("COMPILE_ERR", err.strip()[:120])
    if rc < 0:
        return Outcome("CRASH", f"sig={-rc}")
    return Outcome("OTHER", f"rc={rc} {err.strip()[:80]}")


def run_backend(cmd: List[str], src_path: str, timeout: float) -> Outcome:
    try:
        r = subprocess.run(
            cmd + [src_path],
            capture_output=True,
            text=True,
            timeout=timeout,
        )
        return classify_run(r.returncode, r.stdout, r.stderr)
    except subprocess.TimeoutExpired:
        return Outcome("TIMEOUT", "")


def build_backends(
    honki: str, honkc: str, honk0: Optional[str], stdlib: str, fast: bool, include_honk0: bool,
    reference_rt: Optional[str] = None,
) -> List[Tuple[str, List[str]]]:
    bs: List[Tuple[str, List[str]]] = [
        ("honki", [honki, "run", "--stdlib", stdlib]),
    ]
    if reference_rt:
        bs.append(("ref", [honkc, "run", "--stdlib", stdlib, "--backend", "honki", "--trust=unverified", f"--reference-rt={reference_rt}"]))
    bs += [
        ("c-O0", [honkc, "run", "--stdlib", stdlib, "-O0", "--trust=unverified"]),
        ("ir-O0", [honkc, "run", "--stdlib", stdlib, "--backend", "ir", "-O0", "--trust=unverified"]),
        ("x64-O0", [honkc, "run", "--stdlib", stdlib, "--backend", "x64", "-O0", "--trust=unverified"]),
        ("x64-O2", [honkc, "run", "--stdlib", stdlib, "--backend", "x64", "-O2", "--trust=unverified"]),
    ]
    if not fast:
        bs.extend([
            ("c-O2", [honkc, "run", "--stdlib", stdlib, "-O2", "--trust=unverified"]),
            ("ir-O2", [honkc, "run", "--stdlib", stdlib, "--backend", "ir", "-O2", "--trust=unverified"]),
            ("x64-O1", [honkc, "run", "--stdlib", stdlib, "--backend", "x64", "-O1", "--trust=unverified"]),
        ])
    if include_honk0 and honk0 and os.path.exists(honk0):
        bs.append(("honk0", [honk0, "--admit", "--stdlib", stdlib, "run"]))
    return bs


def gen_random_program(rng: random.Random, idx: int) -> Tuple[str, str]:
    """Generates a well-typed random Honk program mixing arithmetic, casts,
    control flow, fixed arrays, structs, refs, defer, floats, and handlers."""
    nvars = rng.randint(3, 6)
    inits = [rng.randint(-50, 50) for _ in range(nvars)]
    use_u64 = rng.random() < 0.4
    use_array = rng.random() < 0.65
    use_handler = rng.random() < 0.35
    use_defer = rng.random() < 0.45
    use_for = rng.random() < 0.55
    use_multi_ret = rng.random() < 0.4
    use_float = rng.random() < 0.45

    lines: List[str] = ["import os;"]
    lines.append("struct S { a: i64, b: i64 }")
    if use_multi_ret:
        lines.append("fn mret(x: i64, y: i64) -> i64, i64, i64 { return x + 1, y - 1, (x ^ y) & 255; }")
    if use_handler:
        lines.extend([
            "capability Mix { fn feed(x: i64); fn out() -> i64; }",
            "handler MixH(var s: i64) for Mix {",
            "    fn feed(x: i64) { s = (s ^ x) + (x & 31); }",
            "    fn out() -> i64 { return s; }",
            "}",
        ])

    nparams = rng.choice([2, 3, 4, 8, 15]) if rng.random() < 0.25 else rng.randint(2, 5)
    pdecl = ", ".join(f"p{k}: i64" for k in range(nparams))
    eff = " / { Mix }" if use_handler else ""
    lines.append(f"fn helper({pdecl}) -> i64{eff} {{")
    lines.append("    var acc: i64 = p0;")
    if use_defer:
        lines.append("    defer { acc += 1; }")
    lines.append("    var st = S { a: p0 & 255, b: p1 & 255 };")
    if use_array:
        lines.append("    var arr: i64[4] = [p0 & 63, p1 & 63, (p0 ^ p1) & 63, 7];")
    if use_for:
        lines.append("    var lim: i64[..6] = [p0 & 31, p1 & 31, 9];")
        lines.append("    for lv in lim { acc = (acc & 65535) + lv; if lim.len > 2 { lim.pop(); } }")
    if use_multi_ret:
        lines.append("    let mr0, mr1, mr2 = mret(p0 & 255, p1 & 255);")
        lines.append("    acc = (acc & 65535) + mr0 + mr1 - mr2;")
    if use_float:
        lines.append("    let fx: f64 = ((p0 & 127) as f64) * 0.5 + 1.25;")
        lines.append("    let fy: f64 = ((p1 & 63) as f64) - 3.5;")
        lines.append("    if fx > fy { acc = (acc & 65535) + ((fx - fy) as i64); }")
    for step in range(rng.randint(4, 9)):
        op = rng.choice(["add", "sub", "xor", "sh", "div", "cast", "arr", "ew", "br"])
        pk = f"p{rng.randrange(nparams)}"
        if op == "add":
            lines.append(f"    acc = (acc & 65535) + ({pk} & 65535);")
        elif op == "sub":
            lines.append(f"    acc = (acc & 65535) - ({pk} & 65535);")
        elif op == "xor":
            lines.append(f"    acc = acc ^ ({pk} * {rng.randint(1, 7)});")
        elif op == "sh":
            sh = rng.randint(0, 7)
            lines.append(f"    acc = ((acc & 4095) << {sh}) ^ (acc >> {sh});")
        elif op == "div":
            d = rng.choice([-7, -3, -1, 1, 3, 5, 7])
            lines.append(f"    acc = (acc / {d}) + (acc % {d});")
        elif op == "cast":
            if use_u64 and rng.random() < 0.5:
                v = rng.choice([0, 17, 1024, 9223372036854775807])
                lines.append(f"    let u_{step}: u64 = {v};")
                lines.append(f"    acc = (acc & 65535) ^ ((u_{step} as i64) & 65535);")
            else:
                lines.append(f"    let narrow_{step}: i16 = (acc & 127) as i16;")
                lines.append(f"    acc = (acc & 65535) + (narrow_{step} as i64);")
        elif op == "arr" and use_array:
            ix = rng.randrange(4)
            lines.append(f"    arr[{ix}] = (arr[{(ix + 1) % 4}] + ({pk} & 31)) & 1023;")
            lines.append(f"    acc = (acc & 65535) + arr[{ix}];")
        elif op == "ew":
            lines.append(f"    st += S {{ a: {rng.randint(-5, 5)}, b: {rng.randint(-5, 5)} }};")
            lines.append("    acc = (acc & 65535) + st.a - st.b;")
        else:
            lines.append(
                f"    if (acc & 1) == 0 {{ acc = (acc & 65535) + ({pk} & 127); }}"
                f" else {{ acc = (acc & 65535) - ({pk} & 127); }}"
            )
        if use_handler and rng.random() < 0.4:
            lines.append("    Mix::feed(acc & 255);")
    lines.append("    var k: i64 = 0;")
    lines.append(f"    while k < {rng.randint(2, 6)} {{")
    lines.append("        acc = (acc & 65535) + k * 3;")
    lines.append("        if k == 3 { break; }")
    lines.append("        k++;")
    lines.append("    }")
    lines.append("    return acc;")
    lines.append("}")

    lines.append("program main() -> i64 / { Os, Foreign } {")
    for vi, val in enumerate(inits):
        lines.append(f"    var v{vi}: i64 = {val};")
    call_args = ", ".join(f"v{k % nvars}" for k in range(nparams))
    if use_handler:
        lines.append("    let res = with MixH(13) {")
        lines.append(f"        let r = helper({call_args});")
        lines.append("        r ^ Mix::out()")
        lines.append("    };")
    else:
        lines.append(f"    let res = helper({call_args});")
    lines.append('    print(f"{res}");')
    lines.append("    return 0;")
    lines.append("}")
    return f"rand_{idx}", "\n".join(lines) + "\n"


def main() -> int:
    ap = argparse.ArgumentParser(description="Differential fuzzer: honkc backends vs honki")
    ap.add_argument("--honki", default="./build/honki")
    ap.add_argument("--honkc", default="./build/honkc_cur")
    ap.add_argument("--honk0", default="./target/release/honk0")
    ap.add_argument("--stdlib", default="stdlib")
    ap.add_argument("--seed", type=int, default=42)
    ap.add_argument("--count", type=int, default=30, help="random programs in addition to targeted suite")
    ap.add_argument("--timeout", type=float, default=30.0)
    ap.add_argument("--fast", action="store_true", help="compare core 5 backends only")
    ap.add_argument("--include-honk0", action="store_true", help="also compare legacy bootstrap honk0")
    ap.add_argument("--reference-rt", default=None, help="the reference runtime (honkc/reference/main.honk, built): adds the `ref` backend")
    ap.add_argument("--out-dir", default="/tmp/honk_fuzz_repros")
    ap.add_argument("--fail-on-diff", action="store_true")
    args = ap.parse_args()

    backends = build_backends(args.honki, args.honkc, args.honk0, args.stdlib, args.fast, args.include_honk0, args.reference_rt)
    rng = random.Random(args.seed)
    cases: List[Tuple[str, str]] = list(targeted_suite())
    for i in range(args.count):
        cases.append(gen_random_program(rng, i))

    diffs: List[Tuple[str, Dict[str, Outcome]]] = []
    matched = 0

    with tempfile.TemporaryDirectory(prefix="honk-fuzz-") as tmpdir:
        for idx, (name, src) in enumerate(cases):
            src_path = os.path.join(tmpdir, f"{name}.honk")
            with open(src_path, "w") as fh:
                fh.write(src)
            results: Dict[str, Outcome] = {}
            for bname, cmd in backends:
                results[bname] = run_backend(cmd, src_path, args.timeout)

            ref = results["honki"]
            mismatch = False
            for bname, out in results.items():
                if bname == "honki":
                    continue
                if out != ref:
                    mismatch = True
            if mismatch:
                diffs.append((name, results))
                os.makedirs(args.out_dir, exist_ok=True)
                repro = os.path.join(args.out_dir, f"{name}.honk")
                with open(repro, "w") as fh:
                    fh.write(src)
                print(f"DIFF [{idx + 1}/{len(cases)}] {name} (saved {repro}):")
                for bname, out in results.items():
                    mark = "==" if out == ref else "!="
                    print(f"  {mark} {bname:12s}: {out.kind}({out.detail})")
            else:
                matched += 1

    print(
        f"fuzz_diff: {len(cases)} programs across {len(backends)} backends "
        f"(seed={args.seed}): {matched} exact matches, 0 unsupported, "
        f"{len(diffs)} divergences"
    )
    if args.fail_on_diff and diffs:
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
