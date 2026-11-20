# honki lets a by-value match binder be written through a reference parameter

`docs/design/language/08-adts-in-use.md`: `Circle c =>` binds the payload
by value, "a copy that cannot be written to, just as a `for` copy cannot
(§6.5)". `honki check` rejects a format hook writing the binder's part it
renders (`tests/errors_tc/format_slice_ref_match.honk`), but accepts the
binder's field given to a writable reference parameter:

```honk
enum E { A { s: u8[:] }, B { k: i64 } }
fn w(p: u8[:]&) { p = p[1..]; }
program main(args: const u8[:][:]) / { Stdio, Foreign } { var buf: u8[>..] = [];
    buf.append("xyz");
    let e: E = E.A { s: buf[..] };
    match e { A a => { w(a.s); print(f"{a.s.len}"); }, B b => {} }
}
import os;
```

`honki/check/constness.honk` judges a `for` copy's argument read-only
(`binder_view`), not a match binder's (`match_copy`,
`honki/check/hookapply.honk`, serves only renderings). Fix: judge it
read-only there too; the program needs a reject case.
