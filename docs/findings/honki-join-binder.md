# An `&` payload binder on a join of fixed-size variants

`docs/design/language/08-adts-in-use.md` (§8.2): the minimum shape
"widens to `Shape..` when a variable-size variant, an `&` payload binder,
or a `Shape..` consumer requires variable mode".
`docs/design/language/06.4-control-expressions.md` (§6.4) rule 4:
different-variant branches widen "to fixed-mode `Enum` when all variants
are fixed-size and no usage needs variable mode, else `Enum..`".

```honk
let j = if k == 0 { Sh.Line { n: 4 } } else { Sh.Dot {} };
let v = match j { Dot => 0, Line & l => l.n, Box & b => b.w * b.h };
```

honki rejects the arm: "cannot bind the payload of fixed-mode Sh by
reference". It does the same for a join matched directly
(`match (if c { ... } else { ... }) { Line & l => ... }`). honkc gives
both joins fixed-mode `Sh` from their branches and rejects the arm the
same way; it does not yet widen a join for a later use. honki accepts the
join passed to a `Sh..&` parameter, which honkc rejects ("cannot
pass Sh as Sh..&").

Question: does an `&` payload binder widen a join of fixed-size variants
to variable mode, so the program is valid, or is it an error?
