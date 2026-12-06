# Evidence rejects constructing blocks

`honki/check/array.honk` rejects a constructing block passed by value when
the block has evidence:

```honk
fn take(x: u8[]) {}
program main(args: const u8[:][:]) / {} {
    take({ f"{1}" } by runtime_check());
}
```

`honki check` reports an implicit copy of a non-fixed value; removing only
`by runtime_check()` succeeds. The control `let x = f"{1}"; take({ x }
by runtime_check());` correctly rejects copying stored array data.

`docs/design/language/04.1-values-and-passing.md` permits constructing
rvalues at value-typed destinations; `docs/design/04-proofs-and-lean-kernel.md`
§4.1 preserves an expression's type, value and lifetime through evidence.

`no_implicit_copy` traverses the leaves of `Block`, `If`, `Match` and
`With`, but not `ProofBy`. Its fallback strips the evidence in `rvalue`
and classifies a bare block as a non-rvalue without reaching its tail.
Traverse the wrapped expression with the same destination checks.

The three cases reproduce on main's checker and the pending runtime
refinement checker: respectively reject, accept, reject.
