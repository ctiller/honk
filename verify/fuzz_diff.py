#!/usr/bin/env python3
"""Continuous multi-backend differential fuzzer for honkc vs honki.

Compares the authoritative reference interpreter (`honki`) against:
  - `honkc` C backend (`-O0 --trust=verified`, `-O2 --trust=unverified`)
  - `honkc --backend ir` (`-O0 --trust=verified`, `-O2 --trust=unverified`)
  - `honkc --backend x64` (`-O0 --trust=verified`, `-O1 --trust=verified`, `-O2 --trust=unverified`)
  - `honk0` bootstrap compiler (if binary exists)

Generates both targeted adversarial tests (checked casts incl. `u64 as i64`,
signed overflow, division/modulo edge cases, `defer`, `become` tail calls,
aliasing/`excl` & `agg_eq` LHS snapshot, elementwise ops + overflow, `with`
effect handlers, floats, fixed/growable arrays & slices + OOB, >=14 params)
and seeded random Honk programs.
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


@dataclass(frozen=True)
class Outcome:
    kind: str  # OK, CHECK, ABORT, COMPILE_ERR, TIMEOUT, CRASH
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


def build_backends(honki: str, honkc: str, honk0: Optional[str], stdlib: str, fast: bool, include_honk0: bool) -> List[Tuple[str, List[str]]]:
    bs: List[Tuple[str, List[str]]] = [
        ("honki", [honki, "run", "--stdlib", stdlib]),
        ("c-O0", [honkc, "run", "--stdlib", stdlib, "-O0"]),
        ("ir-O0", [honkc, "run", "--stdlib", stdlib, "--backend", "ir", "-O0"]),
        ("x64-O0", [honkc, "run", "--stdlib", stdlib, "--backend", "x64", "-O0"]),
        ("x64-O2", [honkc, "run", "--stdlib", stdlib, "--backend", "x64", "-O2"]),
    ]
    if not fast:
        bs.extend([
            ("c-O2", [honkc, "run", "--stdlib", stdlib, "-O2"]),
            ("ir-O2", [honkc, "run", "--stdlib", stdlib, "--backend", "ir", "-O2"]),
            ("x64-O1", [honkc, "run", "--stdlib", stdlib, "--backend", "x64", "-O1"]),
        ])
    if include_honk0 and honk0 and os.path.exists(honk0):
        bs.append(("honk0", [honk0, "--admit", "--stdlib", stdlib, "run"]))
    return bs


def targeted_suite() -> List[Tuple[str, str]]:
    """Adversarial programs targeting known compiler bug classes."""
    return [
        (
            "u64_as_i64_max_ok",
            """import os;
fn conv(x: u64) -> i64 { return x as i64; }
program main() -> i64 / { Os, Foreign } {
    let a: u64 = 9223372036854775807;
    print(f"{conv(a)}");
    return 0;
}
""",
        ),
        (
            "u64_as_i64_hi_bit_ovf",
            """import os;
fn conv(x: u64) -> i64 { return x as i64; }
program main() -> i64 / { Os, Foreign } {
    let a: u64 = 9223372036854775808;
    print(f"{conv(a)}");
    return 0;
}
""",
        ),
        (
            "u64_as_i64_allones_ovf",
            """import os;
fn conv(x: u64) -> i64 { return x as i64; }
program main() -> i64 / { Os, Foreign } {
    let a: u64 = 18446744073709551615;
    print(f"{conv(a)}");
    return 0;
}
""",
        ),
        (
            "i64_as_u64_neg_ovf",
            """import os;
fn conv(x: i64) -> u64 { return x as u64; }
program main() -> i64 / { Os, Foreign } {
    let a: i64 = -1;
    print(f"{conv(a)}");
    return 0;
}
""",
        ),
        (
            "signed_i8_ovf_neg",
            """import os;
fn neg8(x: i8) -> i8 { return -x; }
program main() -> i64 / { Os, Foreign } {
    let m: i8 = -128;
    print(f"{neg8(m)}");
    return 0;
}
""",
        ),
        (
            "div_min_neg1_and_mod",
            """import os;
fn srem2(a: i64, b: i64) -> i64 { return a % b; }
program main() -> i64 / { Os, Foreign } {
    let m: i64 = -9223372036854775807 - 1;
    print(f"{srem2(m, -1)}");
    return 0;
}
""",
        ),
        (
            "defer_early_return_and_loop",
            """import os;
fn run_defer(k: i64, acc: i64&) -> i64 {
    defer { acc = acc * 10 + 1; }
    var i: i64 = 0;
    while i < 5 {
        defer { acc = acc * 10 + 2; }
        if i == k {
            return acc;
        }
        i++;
    }
    return acc;
}
program main() -> i64 / { Os, Foreign } {
    var acc: i64 = 7;
    let r = run_defer(2, acc);
    print(f"{r},{acc}");
    return 0;
}
""",
        ),
        (
            "become_tail_rec_8args",
            """import os;
fn tsum(n: i64, a: i64, b: i64, c: i64, d: i64, e: i64, f: i64, g: i64) -> i64 {
    if n <= 0 {
        return a + b + c + d + e + f + g;
    }
    become tsum(n - 1, b, c, d, e, f, g, a + n);
}
program main() -> i64 / { Os, Foreign } {
    print(f"{tsum(200, 1, 2, 3, 4, 5, 6, 7)}");
    return 0;
}
""",
        ),
        (
            "agg_eq_lhs_snapshot",
            """import os;
struct Pair { a: i64, b: i64 }
fn bump(p: Pair&) -> Pair {
    p.a += 1;
    return Pair { a: 1, b: 2 };
}
program main() -> i64 / { Os, Foreign } {
    var p = Pair { a: 1, b: 2 };
    let eq = p == bump(p);
    print(f"{if eq { 1 } else { 0 }},{p.a}");
    return 0;
}
""",
        ),
        (
            "compound_assign_lhs_order",
            """import os;
fn side(idx: i64&) -> i64 {
    idx += 1;
    return 10;
}
program main() -> i64 / { Os, Foreign } {
    var a: i64[3] = [1, 2, 3];
    var idx: i64 = 0;
    a[idx] += side(idx);
    print(f"{a[0]},{a[1]},{idx}");
    return 0;
}
""",
        ),
        (
            "ew_compound_ok_and_struct",
            """import os;
struct Vec3 { x: i64, y: i64, z: i64 }
program main() -> i64 / { Os, Foreign } {
    var v = Vec3 { x: 10, y: 20, z: 30 };
    v += Vec3 { x: 1, y: 2, z: 3 };
    v *= 2;
    print(f"{v.x},{v.y},{v.z}");
    return 0;
}
""",
        ),
        (
            "ew_compound_ovf",
            """import os;
program main() -> i64 / { Os, Foreign } {
    var a: i64[2] = [10, 9223372036854775807];
    let b: i64[2] = [1, 1];
    a += b;
    print(f"{a[0]}");
    return 0;
}
""",
        ),
        (
            "params_16_cyclic_swap",
            """import os;
fn rot16(
    n: i64,
    a0: i64, a1: i64, a2: i64, a3: i64,
    a4: i64, a5: i64, a6: i64, a7: i64,
    a8: i64, a9: i64, a10: i64, a11: i64,
    a12: i64, a13: i64, a14: i64, a15: i64
) -> i64 {
    var x0 = a0; var x1 = a1; var x2 = a2; var x3 = a3;
    var x4 = a4; var x5 = a5; var x6 = a6; var x7 = a7;
    var x8 = a8; var x9 = a9; var x10 = a10; var x11 = a11;
    var x12 = a12; var x13 = a13; var x14 = a14; var x15 = a15;
    var i: i64 = 0;
    while i < n {
        let t = x0;
        x0 = x1; x1 = x2; x2 = x3; x3 = x4;
        x4 = x5; x5 = x6; x6 = x7; x7 = x8;
        x8 = x9; x9 = x10; x10 = x11; x11 = x12;
        x12 = x13; x13 = x14; x14 = x15; x15 = t + i;
        i++;
    }
    return x0 * 3 + x7 * 5 + x15 * 7;
}
program main() -> i64 / { Os, Foreign } {
    let r = rot16(9, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16);
    print(f"{r}");
    return 0;
}
""",
        ),
        (
            "float_nan_negzero_cmp",
            """import os;
fn ftest(x: f64, y: f64) -> i64 {
    let nan = 0.0 / 0.0;
    var bits: i64 = 0;
    if nan == nan { bits += 1; }
    if nan != nan { bits += 2; }
    if nan < x { bits += 4; }
    if !(nan < x) { bits += 8; }
    let nz = -0.0;
    if nz == 0.0 { bits += 16; }
    let s = (x * y + 1.5) as! i64;
    return bits * 1000 + s;
}
program main() -> i64 / { Os, Foreign } {
    print(f"{ftest(-3.5, 2.25)}");
    return 0;
}
""",
        ),
        (
            "slice_and_growable_array",
            """import os;
fn sum_sl(xs: const i64[:]) -> i64 {
    var s: i64 = 0;
    var i: i64 = 0;
    while i < xs.len {
        s = s * 3 + xs[i];
        i++;
    }
    return s;
}
program main() -> i64 / { Os, Foreign } {
    var v: i64[>..] = [4, 7, 11];
    v.push(19);
    v.push(23);
    let r = sum_sl(v[1..4]);
    print(f"{r}");
    return 0;
}
""",
        ),
        (
            "effect_handler_nested_with",
            """import os;
capability Log {
    fn emit(v: i64);
    fn total() -> i64;
}
handler HashLog(var h: i64) for Log {
    fn emit(v: i64) { h = h * 31 + v; }
    fn total() -> i64 { return h; }
}
fn work(n: i64) / { Log } {
    var i: i64 = 1;
    while i <= n {
        Log::emit(i * i);
        i++;
    }
}
program main() -> i64 / { Os, Foreign } {
    let a = with HashLog(1) {
        work(4);
        let inner = with HashLog(2) {
            work(3);
            Log::total()
        };
        Log::emit(inner);
        Log::total()
    };
    print(f"{a}");
    return 0;
}
""",
        ),
        (
            "index_neg_oob",
            """import os;
fn at(k: i64) -> i64 {
    let a: i64[4] = [1, 2, 3, 4];
    return a[k];
}
program main() -> i64 / { Os, Foreign } {
    print(f"{at(-1)}");
    return 0;
}
""",
        ),
        (
            "double_defer_become_return_from",
            """import os;
capability Esc { effect bail(v: i64); }
fn leaf(a: i64, b: i64, c: i64, d: i64, e: i64, f: i64, g: i64, h: i64) -> i64 / { Esc } {
    Esc::bail(a + h);
    return b + c + d + e + f + g;
}
fn mid(x: i64) -> i64 / { Esc, Stdio } {
    defer { print("mid-defer"); }
    become leaf(x, 1, 2, 3, 4, 5, 6, 32);
}
fn run() -> i64 / { Stdio } {
    return with Esc {
        effect bail(v: i64) { return v from run; }
    } { mid(10) };
}
program main() -> i64 / { Stdio, Foreign } {
    print(f"{run()}");
    return 0;
}
""",
        ),
        (
            "for_fixed_arr_idx_and_rebind",
            """import os;
program main() -> i64 / { Stdio, Foreign } {
    var a: i64[2][2] = [[10, 20], [30, 40]];
    var i: i64 = 0;
    var s1: i64 = 0;
    for x in a[i] { s1 += x; i = 100; }
    var r .= a[0];
    var s2: i64 = 0;
    for x in r { s2 += x; r .= a[1]; }
    print(f"{s1},{s2}");
    return 0;
}
""",
        ),
        (
            "for_lim_and_slice_idx_reload",
            """import os;
program main() -> i64 / { Stdio, Foreign } {
    var a: i64[..4][2] = [[10, 20], [30, 40]];
    var i: i64 = 0;
    var s1: i64 = 0;
    for x in a[i] { s1 += x; i = 1; }
    var x0: i64[2] = [1, 2];
    var x1: i64[2] = [3, 4];
    var sl: i64[:][2] = [x0, x1];
    var j: i64 = 0;
    var s2: i64 = 0;
    for y in sl[j] { s2 += y; j = 1; }
    print(f"{s1},{s2}");
    return 0;
}
""",
        ),
        (
            "for_lim_idx_oob_trap",
            """import os;
program main() -> i64 / { Stdio, Foreign } {
    var a: i64[..4][2] = [[10, 20], [30, 40]];
    var i: i64 = 0;
    var s: i64 = 0;
    for x in a[i] { s += x; i = 100; }
    print(f"{s}");
    return 0;
}
""",
        ),
        (
            "ew_no_half_write_on_overflow",
            """import os;
fn try_add(a: i64[2]&) -> i64 {
    let b: i64[2] = [5, 1];
    return with Check {
        effect overflow(msg: const u8[:], file: const u8[:], line: i64) { return 99 from try_add; }
    } {
        a += b;
        0
    };
}
program main() -> i64 / { Stdio, Foreign } {
    var a: i64[2] = [10, 9223372036854775807];
    let r = try_add(a);
    print(f"{r},{a[0]},{a[1]}");
    return 0;
}
""",
        ),
        (
            "hoist_noalias_load_mutated",
            """import os;
struct Box { v: i64 }
fn bump(b: Box&) { b.v += 10; }
fn run(b: Box&, n: i64) -> i64 {
    var s: i64 = 0;
    var i: i64 = 0;
    while i < n {
        s += b.v;
        bump(b);
        i++;
    }
    return s;
}
program main() -> i64 / { Stdio, Foreign } {
    var b = Box { v: 2 };
    print(f"{run(b, 4)},{b.v}");
    return 0;
}
""",
        ),
        (
            "ipra_tail_call_into_scc",
            """import os;
fn ping(n: i64, acc: i64) -> i64 {
    if n <= 0 { return acc; }
    return pong(n - 1, acc + n * 10);
}
fn pong(n: i64, acc: i64) -> i64 {
    if n <= 0 { return acc; }
    return ping(n - 1, acc + n * 100);
}
fn entry(k: i64) -> i64 {
    become ping(k, 0);
}
program main() -> i64 / { Stdio, Foreign } {
    print(f"{entry(5)}");
    return 0;
}
""",
        ),
        (
            "multi_return_brtable_indirect",
            """import os;
enum Tag { A, B, C, D, E, F }
fn tri(x: i64) -> i64, i64, i64 {
    return x + 1, x * 2, x - 3;
}
fn apply<{F: fn(i64) -> i64}>(x: i64) -> i64 { return F(x); }
fn sq(x: i64) -> i64 { return x * x; }
fn tag_val(t: Tag, x: i64) -> i64 {
    return match t {
        A => x + 10,
        B => x + 20,
        C => x + 30,
        D => x + 40,
        E => x + 50,
        F => x + 60,
    };
}
program main() -> i64 / { Stdio, Foreign } {
    let a, b, c = tri(7);
    let d = apply<sq>(6);
    let e = tag_val(Tag.D, a + b + c) + tag_val(Tag.F, d);
    print(f"{a},{b},{c},{d},{e}");
    return 0;
}
""",
        ),
    ]


def gen_random_program(rng: random.Random, idx: int) -> Tuple[str, str]:
    """Generates a well-typed random Honk program mixing arithmetic, casts,
    control flow, fixed arrays, structs, refs, defer, and optional handlers."""
    nvars = rng.randint(3, 6)
    inits = [rng.randint(-50, 50) for _ in range(nvars)]
    use_u64 = rng.random() < 0.4
    use_array = rng.random() < 0.65
    use_handler = rng.random() < 0.35
    use_defer = rng.random() < 0.45
    use_for = rng.random() < 0.55
    use_multi_ret = rng.random() < 0.4
    use_float = rng.random() < 0.4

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

    # Helper function with random arithmetic/bitwise/shift/branch/for/float body.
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
        lines.append("    if fx > fy { acc = (acc & 65535) + ((fx - fy) as! i64); }")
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
            lines.append(f"    if (acc & 1) == 0 {{ acc = (acc & 65535) + ({pk} & 127); }} else {{ acc = (acc & 65535) - ({pk} & 127); }}")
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
    ap.add_argument("--count", type=int, default=30, help="number of random programs in addition to targeted suite")
    ap.add_argument("--timeout", type=float, default=30.0)
    ap.add_argument("--fast", action="store_true", help="compare core 5 backends only")
    ap.add_argument("--include-honk0", action="store_true", help="also compare legacy bootstrap honk0")
    ap.add_argument("--out-dir", default="/tmp/honk_fuzz_repros")
    ap.add_argument("--fail-on-diff", action="store_true")
    args = ap.parse_args()

    backends = build_backends(args.honki, args.honkc, args.honk0, args.stdlib, args.fast, args.include_honk0)
    rng = random.Random(args.seed)
    cases: List[Tuple[str, str]] = list(targeted_suite())
    for i in range(args.count):
        cases.append(gen_random_program(rng, i))

    diffs: List[Tuple[str, Dict[str, Outcome]]] = []
    unsupported = 0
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
            saw_unsup = False
            for bname, out in results.items():
                if bname == "honki":
                    continue
                if out.kind == "UNSUPPORTED":
                    saw_unsup = True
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
                if saw_unsup:
                    unsupported += 1
                else:
                    matched += 1

    print(
        f"fuzz_diff: {len(cases)} programs across {len(backends)} backends "
        f"(seed={args.seed}): {matched} exact matches, {unsupported} partial-unsupported, "
        f"{len(diffs)} divergences"
    )
    if args.fail_on_diff and diffs:
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
