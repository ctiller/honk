# Evidence checks typecheck unreachable calc steps

`docs/design/language/07.3-returns-and-placement.md` exempts statements after
a statically proven exit from typechecking. This program exits 0 with a
reference built from main, but the changed reference rejects its outer
`runtime_check` with "cannot discharge a calc step":

```honk
program main() / {} {
    { return; calc { 19 == 19; } } by runtime_check()
}
```

`honki/check/scoped_obligations.honk` walks every syntactic child and judges
the unreachable step. Restrict evidence eligibility checks to nodes reached
by typechecking; retain a positive acceptance case with the unreachable step.
