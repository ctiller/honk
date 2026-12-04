"""Targeted adversarial regression corpus for verify/fuzz_diff.py."""
from typing import List, Tuple


def targeted_suite() -> List[Tuple[str, str]]:
    """Adversarial programs targeting compiler bug classes across all features."""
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
            "float_to_int_checked_nan_ovf",
            """import os;
fn f2i(x: f64) -> i64 { return x as i64; }
fn f2u(x: f64) -> u64 { return x as u64; }
fn try_nan() -> i64 {
    return with Check {
        effect convert(msg: const u8[:], file: const u8[:], line: i64) { return -1 from try_nan; }
    } { f2i(0.0 / 0.0) };
}
fn try_neg_u64() -> i64 {
    return with Check {
        effect convert(msg: const u8[:], file: const u8[:], line: i64) { return 999 from try_neg_u64; }
    } { f2u(-1.0) as i64 };
}
program main() -> i64 / { Stdio, Foreign } {
    let a = f2i(-42.9);
    let b = f2u(123.75);
    print(f"{a},{b},{try_nan()},{try_neg_u64()}");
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
        (
            "adt_payload_varint_and_format",
            """import os;
enum Expr {
    Num { v: i64 },
    Pair { a: i64, b: i64 },
    Empty,
}
fn eval_e(e: Expr) -> i64 {
    return match e {
        Num n => n.v * 3,
        Pair p => p.a + p.b * 2,
        Empty => -7,
    };
}
program main() -> i64 / { Stdio, Foreign } {
    var vs: varint[>..] = [0, 1, -1, 127, -128, 100000, -100000];
    var sum: i64 = 0;
    for x in vs { sum += x; }
    let r = eval_e(Expr.Num { v: 11 }) + eval_e(Expr.Pair { a: 4, b: 9 }) + eval_e(Expr.Empty);
    var buf: u8[>..] = [];
    format(buf, f"r={r},sum={sum},n={vs.len}");
    print(buf);
    return 0;
}
""",
        ),
        (
            "with_abort_check_defer_unwind",
            """import os;
fn step(k: i64, log: i64[>..]& ) -> i64 {
    defer { log.push(k * 10); }
    if k == 1 { abort("boom"); }
    if k == 2 { let z: i64 = 0; return 10 / z; }
    return k + 5;
}
fn try_abort(log: i64[>..]&) -> i64 {
    return with Abort {
        effect abort(msg: const u8[:]) { log.push(101); return -1 from try_abort; }
    } { step(1, log) };
}
fn try_div(log: i64[>..]&) -> i64 {
    return with Check {
        effect divide(msg: const u8[:], file: const u8[:], line: i64) { log.push(202); return -2 from try_div; }
    } { step(2, log) };
}
program main() -> i64 / { Stdio, Foreign } {
    var log: i64[>..] = [];
    let a = try_abort(log);
    let b = try_div(log);
    let c = step(3, log);
    var acc: i64 = 0;
    for v in log { acc = acc * 1000 + v; }
    print(f"{a},{b},{c},{acc}");
    return 0;
}
""",
        ),
        (
            "generic_funval_and_relref",
            """import os;
struct Node { val: i64, next: const Node&? }
fn map_twice<T>(x: T, f: fn(T) -> T) -> T {
    return f(f(x));
}
fn bump(x: i64) -> i64 { return x * 2 + 1; }
program main() -> i64 / { Stdio, Foreign } {
    let n1 = Node { val: 10, next: null };
    let n2 = Node { val: 20, next: &n1 };
    let v = match n2.next {
        null => 0,
        p => p.val + n2.val,
    };
    let f: fn(i64) -> i64 = bump;
    let r = map_twice(v, f);
    print(f"{v},{r}");
    return 0;
}
""",
        ),
        (
            "format_temp_builder_self_alias",
            """import os;
program main() -> i64 / { Stdio, Foreign } {
    var s: u8[>..] = "ab";
    format(s, f"{s}{s}");
    var t: u8[>..] = "xy";
    format(t, f"-{t}-");
    print(f"{s}|{t}");
    return 0;
}
""",
        ),
        (
            "arr_resize_fill_eval_order",
            """import os;
fn bump(x: i64&) -> i64 { x = x * 10 + 7; return 5; }
program main() -> i64 / { Stdio, Foreign } {
    var a: i64[>..] = [1, 2];
    var x: i64 = 3;
    a.resize(2, bump(x));
    let r = with Check {
        effect capacity(need: i64, cap: i64) { unwind -44 }
        effect index(i: i64, len: i64) { unwind -1 }
        effect range(lo: i64, hi: i64, len: i64) { unwind -1 }
        effect overflow() { unwind -1 }
        effect divide() { unwind -1 }
        effect convert(v: i64) { unwind -1 }
        effect stack() { unwind -1 }
        effect contract(m: const u8[:]) { unwind -1 }
    } {
        a.resize(1, bump(x));
        0
    };
    print(f"{x},{a.len},{r}");
    return 0;
}
""",
        ),
        (
            "relref_assign_and_cross_root_oob",
            """import os;
struct Node { v: i64, p: Node&<u8>? }
program main() -> i64 / { Stdio, Foreign } {
    var xs: Node[2] = [Node { v: 10, p: null }, Node { v: 20, p: null }];
    xs[0].p = xs[1];
    let r .= xs[0].p;
    let okv = if r { r.v } else { -1 };
    var out = Node { v: 99, p: null };
    let trapped = with Check {
        effect convert(v: i64) { unwind -77 }
        effect index(i: i64, len: i64) { unwind -1 }
        effect range(lo: i64, hi: i64, len: i64) { unwind -1 }
        effect capacity(need: i64, cap: i64) { unwind -1 }
        effect overflow() { unwind -1 }
        effect divide() { unwind -1 }
        effect stack() { unwind -1 }
        effect contract(m: const u8[:]) { unwind -1 }
    } {
        xs[0].p = out;
        0
    };
    print(f"{okv},{trapped}");
    return 0;
}
""",
        ),
        (
            "nested_fn_and_generic_runtime_check",
            """import os;
fn id_req<T>(x: i64) -> i64 requires x > 0 { return x; }
fn outer(x: i64) -> i64 {
    fn inner(y: i64) -> i64 requires y > 0 { return y + 10; }
    return inner(x) by { runtime_check(); };
}
program main() -> i64 / { Stdio, Foreign } {
    let a = outer(5);
    let b = id_req<u8>(7) by { runtime_check(); };
    let c = with Check {
        effect contract(m: const u8[:]) { unwind -88 }
        effect index(i: i64, len: i64) { unwind -1 }
        effect range(lo: i64, hi: i64, len: i64) { unwind -1 }
        effect capacity(need: i64, cap: i64) { unwind -1 }
        effect overflow() { unwind -1 }
        effect divide() { unwind -1 }
        effect convert(v: i64) { unwind -1 }
        effect stack() { unwind -1 }
    } { outer(0) };
    print(f"{a},{b},{c}");
    return 0;
}
""",
        ),
        (
            "catch_region_defer_loops_and_globals",
            """import os;
handler CatchChk(tag: i64, log: i64[>..]&) for Check {
    effect index(i: i64, len: i64) { log.push(tag * 10 + 1); unwind -100 - tag }
    effect range(lo: i64, hi: i64, len: i64) { log.push(tag * 10 + 2); unwind -200 - tag }
    effect capacity(need: i64, cap: i64) { log.push(tag * 10 + 3); unwind -300 - tag }
    effect overflow() { log.push(tag * 10 + 4); unwind -400 - tag }
    effect divide() { log.push(tag * 10 + 5); unwind -500 - tag }
    effect convert(val: i64) { log.push(tag * 10 + 6); unwind -600 - tag }
    effect stack() { log.push(tag * 10 + 7); unwind -700 - tag }
    effect contract(m: const u8[:]) { log.push(tag * 10 + 8); unwind -800 - tag }
}
fn test_loops(log: i64[>..]&) -> i64 {
    var acc: i64 = 0;
    for i in 0..5 {
        defer {
            var k = 0;
            while k < 4 {
                k++;
                if k == 2 { continue; }
                if k == 4 { break; }
                log.push(100 + i * 10 + k);
            }
        }
        if i == 1 { continue; }
        let r = with CatchChk(1, log) {
            defer log.push(200 + i);
            if i == 2 { let z = 0; 10 / z }
            else if i == 3 { break; }
            else { i * 7 }
        };
        acc += r;
    }
    return acc;
}
let G_CAUGHT: i64 = with Check {
    effect divide() { unwind -77 }
    effect index(i: i64, len: i64) { unwind -1 }
    effect range(lo: i64, hi: i64, len: i64) { unwind -1 }
    effect capacity(need: i64, cap: i64) { unwind -1 }
    effect overflow() { unwind -1 }
    effect convert(v: i64) { unwind -1 }
    effect stack() { unwind -1 }
    effect contract(m: const u8[:]) { unwind -1 }
} { 10 / 0 };
program main() -> i64 / { Stdio, Foreign } {
    var log: i64[>..] = [];
    let r = test_loops(log);
    let m: i64 = -9223372036854775808i64;
    print(f"{r},{G_CAUGHT},{m},{log}");
    return 0;
}
""",
        ),
        (
            "format_unwind_and_setjmp_mut",
            """import os;
handler Catch() for Check {
    effect index(i: i64, len: i64) { unwind -1 }
    effect range(lo: i64, hi: i64, len: i64) { unwind -1 }
    effect capacity(need: i64, cap: i64) { unwind -1 }
    effect overflow() { unwind -1 }
    effect divide() { unwind -5 }
    effect convert(v: i64) { unwind -1 }
    effect stack() { unwind -1 }
    effect contract(m: const u8[:]) { unwind -1 }
}
fn boom(n: i64) -> i64 { let z = n - n; return 10 / z; }
program main() -> i64 / { Stdio, Foreign } {
    var x: i64 = 1;
    var s: u8[>..] = "ab";
    let r = with Catch() {
        x = 2;
        format(s, f"-{s}-{boom(1)}");
        0
    };
    print(f"x={x},r={r},s={s}");
    return 0;
}
""",
        ),
    ]
