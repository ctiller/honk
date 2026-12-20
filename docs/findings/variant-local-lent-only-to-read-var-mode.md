# Whether a read-only lend to `E..&` widens an unannotated variant local

```honk
import os;
enum Sh { Dot, Line { n: i64 } }
fn area(s: Sh..&) -> i64 { return match s { Dot => 1, Line & l => l.n + 1 }; }
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    let v = Sh.Line { n: 2 };
    area(v);              // lends v to an Sh..& whose callee only reads it
    print(f"{v.n}");      // a field of Sh.Line, none of Sh..
}
```

`docs/design/language/08-adts-in-use.md` (§8.2): a local's shape "widens to
`Shape..` when a variable-size variant, an `&` payload binder, or a
`Shape..` consumer requires variable mode". Read so, `area(v)` makes `v`
an `Sh..` and `v.n` is rejected. Main's honki keeps `v` an `Sh.Line` and
prints `2`, and
`honki/tests/functions/static_fn_param_variant_read_on_ok.honk` expects
that of the same lend through a static function parameter. Branch
honki-local-shapes widens for `Sh..&` lends to callees that write the
local, and for read-only ones keeps main's verdict until this is
answered.

`docs/findings/variant-local-lent-only-to-read.md` asks this of a
fixed-mode `E&` or `const E&`; this is the variable-mode case.

Question: does lending an unannotated variant local to an `E..&` written
without a right, whose callee only reads it, widen the local to `E..`?
