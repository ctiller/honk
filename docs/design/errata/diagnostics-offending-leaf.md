# Tools §7.2 does not define an offending leaf

Tools §7.2 reports an error about one branch at "that branch's offending
leaf" without defining it: for
`apply(5, if c { if !c { inc } else { 3 } } else { inc })`, `honki` reports
at `3` (6:51), not at the `{` of `{ 3 }` (6:49), while `fnval_if_argument`
pins the `{` of a branch that has statements. Fix: define the leaf (a
statement-free branch block's value, otherwise the block).
