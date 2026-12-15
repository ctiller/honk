# Break values of different variants of one enum: joined or rejected?

`docs/design/language/06.4-control-expressions.md` (§6.4, "Branch type
unification"): "The branches of an expression construct (arms, tail
expression, and `break` values) unify with each other and with their usage
context to select the minimum common shape", and rule 4 widens
different-variant branches to the enum. The same section's "`block` and
`break`" says: "The `break`s of one construct either all carry a value,
agreeing on its type, or none does."

```honk
let bb = block { if k == 0 { break Sh.Box { w: 1, h: 2 }; } Sh.Dot {} };
var i = 0;
let lb = loop { i += 1; if i == k { break line(i); } if i > 1 { break Sh.Dot {}; } };
```

honki rejects both: "expected a value of type Sh.Box, got Sh.Dot" (and
Sh.Line for the loop). It also rejects a break of the enum after one of a
variant (`break Sh.Dot {}`, then `break mk(k)` of type `Sh`: "expected a
value of type Sh.Dot, got Sh"), and breaks of two variants of an enum of
tags alone (`break kd(i)`, then `break kk(i)`). honkc joins them as branches, to `Sh`, and runs
them (`honkc/tc/testdata/variant_branches/break_values.honk`).

Question: do `break` values of different variants of one enum join to
the enum as other branches do, or must every `break` (and the tail) have
one type, as "agreeing on its type" may mean?
