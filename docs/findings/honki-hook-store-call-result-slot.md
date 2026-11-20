# Where a call's reference result reaching handler state is rooted is unstated

A format overload taking `T` by reference "receives the storage holding
`T`" (language §3.7, `docs/design/language/03.7-strings.md`). When the
storage is a call's reference result, its function reaching a handler's
borrowed state through its capability, not a parameter, honki
(`honki/check/hookapply.honk`, `slot_root`) does not know the slot, and `honki check`
reports "does not define this yet" at the literal:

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

(11:32; main rejects it at 3:56, "non-writable provenance", only by
rendering the printed literal). A nested `get2()` gets the same; `print(f"{B::slot()}")` is judged (11:32 "storing a slice
rooted at g into s"), the member's result rooted at the `with`'s `&s`.

§9.2 (`docs/design/language/09.2-roots-and-depth-check.md`) says
"parameters inherit roots from each call site" and that a returned
reference's root "must be visible to the caller", but not which root a
call's result has when the callee reaches it through an ambient
capability (effects §3.7, `docs/design/03.7-capability-instances.md`).
`tests/codegen/rendered_reference_results.honk` renders such results
(`get()`) and stays listed: honki stops at
143:15 with the same message.

Fix: §9.2 states where such a result is rooted (at the installed state
the callee returns, or elsewhere), and honki follows a function's
returns to its performs to judge the slot; then the case can pass.
