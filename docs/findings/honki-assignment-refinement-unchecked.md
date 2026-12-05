# Assignment refinements are not enforced by the reference

`docs/design/04-proofs-and-lean-kernel.md` makes a refinement assignment an
obligation; local runtime evidence must check it. This program exits 0 on
both main and the change, instead of performing `Check::contract` (exit 70):

```honk
program main() / {} {
    var x: i64 where it > 0 = 1;
    { x = 0; } by runtime_check()
}
```

`honki/run/stmt.honk` stores the assignment without evaluating its declared
refinement. Preserve the destination predicate, record and evaluate the
assignment obligation, and apply its lexical evidence.
