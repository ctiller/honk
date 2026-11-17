# Reference checker accepts an unbounded exclusive-parameter escape

`docs/design/language/09.7-inferred-and-declared-rights.md` requires a lifetime
bound before a lower-right borrow derived from an `excl` parameter can be
stored into another parameter. `honki` accepts this program (exit 0):

```honk
struct V { a: const u8[:] = "" }
fn fill<F>(buf: excl F&, out: V&) {
    out.a = buf[..];
}
program main(args: const u8[:][:]) / {} {
    var b: u8[>..] = [65];
    var v = V {};
    fill(excl b, v);
}
```

This is `tests/errors_tc/excl_param_store_without_lifetime_reject.honk`
with its missing program row supplied. The assignment must be rejected:
neither parameter has a lifetime label establishing the required bound.
The reference checker must enforce that restriction; accepting this input
contradicts the prose semantics even though the caller's storage happens
to remain alive in this example.
