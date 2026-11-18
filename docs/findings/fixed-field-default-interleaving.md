# Reordered supplied fields and omitted defaults have no interleaving rule

`docs/design/language/02-lexical-structure.md` §2.5 and
`docs/design/language/04.2-construction-contexts.md` §4.2 require fixed-size
named fields to evaluate in written order. `docs/design/language/03.2-structs.md`
requires omitted defaults to execute in field order, but does not locate them
among supplied fields whose written order differs from declaration order:

```honk
import os;
fn mark(n: i64) -> i64 / { Stdio } { print(f"{n}"); n }
struct D { a: i64 = mark(1), b: i64, c: i64 = mark(3), d: i64 }
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    let value = D { d: mark(4), b: mark(2) };
}
```

Both `1, 4, 3, 2` and `1, 3, 4, 2` preserve supplied order `4, 2` and
default order `1, 3`. The first leaves defaults in declaration-order slots
while permuting supplied slots; the second inserts each pending default
before the next supplied field with a later declaration index.

`tests/typing/field_default_declaration_order.honk` fixes the interleaving for
one supplied field, but distinguishes neither rule above; its comment also
quotes an unconditional declaration-order rule absent from current §4.2.
Specify the interleaving without weakening either existing order guarantee,
then add a reviewed observable case with reordered supplied fields and
effectful omitted defaults. This is a source-contract ambiguity; neither
candidate output was executed during this investigation.
