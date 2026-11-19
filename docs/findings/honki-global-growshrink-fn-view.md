# honki lets a global hold a grow-shrink view returned by a helper function

`docs/design/language/05.2-grow-shrink-arrays.md` §5.2 forbids any global from
holding a reference or slice into a grow-shrink array. In
`honki/check/gsglobal.honk` (`gs_global`, `Call` arm), a function call
returning a view checks each argument against the parameter's type (`pt`);
when the parameter is a whole-array reference (`const i64[>..<]&`), the
`Ident` arm sees `TK.Ref` rather than `TK.Slice` and allows it:

```honk
import os;
let gs: i64[>..<] = [1, 2];
fn view(a: const i64[>..<]&) -> const i64[:] { a[..] }
let gv: const i64[:] = view(gs);
program main(args: const u8[:][:]) / { Stdio, Foreign } { print(f"{gv.len}"); }
```

`honki check` exits 0 on this program; `honk0 check` rejects it at 4:24 with
"storing a reference into gs, which holds a grow-shrink array".

Fix: when a call's result holds a view (`holds_view(g, slot)`), flag a global
grow-shrink array passed by reference if the callee may return a view into it,
and add this program as a rejection case.
