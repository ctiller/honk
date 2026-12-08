# Does expression evidence on a returned local move it?

`docs/design/language/04.1-values-and-passing.md` says a function's own
local, or a by-value parameter, is moved by `return`. Proofs §4.8 makes
expression evidence cover the conversion of its value to its destination, so
a refined result's check takes evidence on the returned value. Neither text
says whether `a by p` moves `a` the way `a` does:

```honk
fn keep(a: u8[]) -> (u8[] where it.len > 0) {
    return a by runtime_check();
}
```

honki rejects this at `a` ("a is not fixed-size and is not copied
implicitly"), and honkc rejects it as well. Before stage 2,
`{ return a; } by runtime_check();` was accepted.

Question: is `x by p` (and `x⚠️`) a move of `x` wherever `x` alone would be?
If it is not, which evidence covers a refined result of a moved value?
Possible answers include `return a; by ...` as statement evidence, or
`copy(a) by ...`.

Until this is decided, `honkc fix-evidence` writes
`return copy(a) by runtime_check();`
(honkc/driver/fix_evidence_plan.honk, `unfixed_local`). Both
checkers accept that form, and it prints the same output.

The choice has a runtime cost. Restoring local evidence in the ports and
benchmarks put `copy(...)` on six returns of growable locals, three of
them in `bench/honk/respond.honk`, because the conversion to the result
type needs evidence. If `return s by ...` moved `s`, those copies would go
away.
