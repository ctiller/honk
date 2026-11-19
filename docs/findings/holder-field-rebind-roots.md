# Whether rebinding a holder's field drops the root it was initialized with is unstated

`docs/design/language/09.5-writability.md` rule 2: for a local holder
`C` "the compiler tracks all stores into `C`; if all recorded stores
target a single root, reads from `C` ... retain that root".
`docs/design/language/05.1-grow-only-arrays.md` rule 4 forbids a shrink
while a live value may "hold a reference into the array's elements", and
its emptied holders cover only overwrites with a reference-free value
(`s.r .= null`). Neither says whether an unconditional `.=` of the field
to another array's element removes the initializer's store:

```honk
struct Node { v: i64 }
struct H { r: Node& }
// in main:
var spare: Node[>..] = [Node { v: 1 }];
var pool: Node[>..] = [Node { v: 2 }];
var h = H { r: spare[0] };
h.r .= pool[0];
spare.clear();
print(f"{h.r.v}");
```

Main's honki accepts it and `honki run` prints `2`. With
`h = H { r: pool[0] };` in place of the `.=`, honki rejects at the
`clear`: "cannot clear spare while h is still used: a reference into it
was stored there (§5.1)". honkc rejects both forms there, naming the
store at the initializer. No case covers either form.

Options: (a) a later unconditional store replaces the slot's recorded
roots on its paths, and both forms are valid; (b) every store ever
recorded into `h` counts, `h` holds `spare` and `pool` roots, and both
are rejected at the `clear`. Related:
`docs/findings/holder-whole-assign-roots.md` and
`docs/findings/rebinding-replaces-roots.md`. Needed: the answer in
§9.5/§5.1, then honki made to agree on both forms, and an acceptance case
for each under `tests/`.
