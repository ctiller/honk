# No test makes a struct's type `invariant` hold at mutation

`docs/design/04-proofs-and-lean-kernel.md` (§4.1) says a type `invariant`
holds at construction and at field and whole-value mutation, and
`docs/design/05.2-demands-through-honki.md` (§5.2) records an obligation
there. No case under `tests/proofs/` writes a field so as to break one:
`tests/proofs/demand_codec_helper.honk` declares an `invariant` and never
writes the field.

Evidence (`honk0` and `honkc`, source at `0c0cb65f`). Both accept this and
print `-5`:

```honk
import os;
struct Cursor { pos: i64, nodes: i64, invariant pos >= 0; }

fn back(c: excl Cursor&) {
    c.pos = c.pos - 5;
} by {
    runtime_check();
}

verified(proven) fn pos_of(c: const Cursor&) -> i64 {
    assert c.pos >= 0;
    return c.pos;
}

program main(args: const u8[:][:]) / { Stdio, Foreign } {
    var c = Cursor { pos: 0, nodes: 0 };
    back(excl c);
    print(pos_of(c));
}
```

The `assert` has no `by`, so it is `proven`, from the invariant taken as a
hypothesis of the parameter; the write in `back` owes nothing. A claim at
tier `proven` is false at run time.

Add cases: a field write and a construction that keep the invariant (ok),
ones that break it under `runtime_check()` (a `Check::contract` at the
write), and ones that break it with no `by` (rejected at the write).

Related: `docs/findings/type-invariant-scope-unstated.md` (`honki` abstains
on any type with an `invariant`).
