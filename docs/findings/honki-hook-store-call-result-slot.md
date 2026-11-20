# honki does not judge a hook's store into the slot a call's reference result names

A format overload taking `T` by reference "receives the storage holding
`T`" (language §3.7, `docs/design/language/03.7-strings.md`), and a call's
reference result renders where it points. `honki/check/hookapply.honk`
(`render_hook_stores`) places such a slot by `owner` of the rendered
part; for a call whose result is no argument's (a capability member's, a
function value's), that names no local, so the store is not judged:

```honk
capability B { fn bytes() -> u8[>..]&; fn slot() -> u8[:]&; }
handler H(g: u8[>..]&, sl: u8[:]&) for B { fn bytes() { g } fn slot() { sl } }
fn format(o: u8[>..]&, p: u8[:]&) /{B}{ o.append("Q"); p = B::bytes()[1..]; }
fn get() -> u8[:]& / { B } { B::slot() }
program main(args: const u8[:][:]) / { Stdio, Foreign } { var g: u8[>..] = [];
    g.append("xyz");
    {
        var local: u8[>..] = [];
        local.append("abc");
        var s = local[..];
        with H(&g, &s) { print(f"{get()}"); }
        g.clear();
        print(f"{s[0]}");
    }
}
import os;
```

The hook re-points `s` to a view of `g` (§9.2: `s` is bound to `local`,
another depth), then `g` is cleared while `s` is read (§5.1). honki on
`hk5-p5b` (0635454df) accepts it and `run` prints `Q` then `121`, a
read of the cleared array; main (6a551e928) rejects it at the overload's
assignment, 3:56 "non-writable provenance", only because it rendered the
printed literal itself. `apply<{F}>()`'s `F()` in
`tests/codegen/rendered_reference_results.honk` is such a part, valid.

Options: root a member's or function value's reference result at the
storage it names (the handler parameter's `with` argument, the block's
body), so the slot is judged; or report such a store "does not define
this yet", which that case's `apply(get)` would then also get. The
program needs a reject case.
