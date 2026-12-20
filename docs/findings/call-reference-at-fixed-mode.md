# Is a call returning a reference to a variable-mode value an rvalue at a fixed-mode destination?

`docs/design/language/04.1-values-and-passing.md` (§4.1): "A value-typed
destination takes an **rvalue** (a literal, a call's result, a constructing
expression, built in place per §4.3) or an explicit **`copy(x)`**". And:
"**Non-fixed values are never copied implicitly**: A variable- or
resizable-class *lvalue* (a variable, field or element) ... At a
value-typed destination ... such an lvalue is an error". And: "A reference
to a fixed-size value (`&x` included) is copied as its pointee there, as it
is wherever a reference meets a value (§3.8)."

```honk
enum Z { B { p: i64 }, D }
fn pick(a: const Z..&) -> const Z..& { return a; }
fn t(c: bool, v: const Z..&) -> Z {
    let x: Z = pick(v);                              // (1)
    let y: Z.. = pick(v);                            // (2)
    let w: Z = if c { pick(v) } else { Z.D };        // (3)
    pick(v)                                          // (4)
}
```

honki (70083076d) accepts (1), `return pick(v);`, `(pick(v))`,
`block { pick(v) }` and `loop { break pick(v); }` where `Z` goes. It
refuses (2), (3), the same with `match` or a bare `{ pick(v) }`, and (4),
each with "pick(v) is not fixed-size and is not copied implicitly". honkc
on this branch matches honki.

Question: where a value goes, is a call whose result is a reference to a
variable-mode value "a call's result" that the destination takes (§4.1),
or a reference to a non-fixed value that only `copy` copies, and does the
answer depend on the destination's mode or on the call being a branch's
or a body's value?
