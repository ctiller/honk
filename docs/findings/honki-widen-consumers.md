# honki: which `Sh..&` consumers widen a local

`docs/design/language/08-adts-in-use.md` (§8.2): the minimum shape
"widens to `Shape..` when a variable-size variant, an `&` payload binder,
or a `Shape..` consumer requires variable mode".
`docs/design/language/04.4-assignability.md` (§4.4) types an unannotated
local from "its initializer, assignments, mutations, and uses throughout
the function".

```honk
fn vsr(s: Sh..&) -> i64 { ... }
fn vsr(x: i64) -> i64 { return x; }
program main() -> i64 / { Stdio, Foreign } {
    fn nv(s: Sh..&) -> i64 { ... }
    let j = if k == 0 { Sh.Line { n: 4 } } else { Sh.Box { w: k, h: 3 } };
    print(f"{nv(j)} {vsr(j)} {::vsr(j)} {vsr(&j)}");
}
```

honki accepts `j` passed to one top-level `fn vsr(s: Sh..&)`, and a local
bound to `&j` passed to it. It rejects each call above: the nested `nv`
and the overload set `vsr` (plain or `::`) give "no matching overload",
and `vsr(&j)` gives "expected a value of type Sh..&, got Sh&". honkc
accepts each: the one candidate that applies takes `j` in variable mode
(`honkc/tc/testdata/variant_branches/widen_overload_sets.honk`, and
`view_gboth.honk` and `view_cf.honk` for sets given a generic function's
and a `const for`'s local).

Question: is a nested function, an overload set's one applying member,
or `&j` a `Sh..` consumer that widens `j`, as for a single top-level
function?
