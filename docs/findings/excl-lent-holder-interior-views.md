# Does an `excl` lend conflict with the lent holder's own interior views?

`docs/design/language/09.6-borrow-rights.md` (Exclusivity, Lending) makes
a reference argument's views live for the duration of its call, but does
not say whether that includes the holder passed for the `excl` parameter
itself, when the holder reaches the target through an `excl` reference
field and is not used after the call:

```honk
struct Authority { pool: excl i64[>..]& }
struct State { refs: (i64&)[1], authority: Authority }
fn inspect(s: excl State&) -> i64 { s.authority.pool.len }
// state = State { refs: [authority.pool[0]], authority: authority };
let n = inspect(excl state); // state not used after
```

honkc's component fixtures disagree with each other on this shape:
`honkc/tc/testdata/exclusive_lends/*_last_use_ok.honk` (element
references, `append` views) expect acceptance, and
`honkc/tc/testdata/scalar_ref_holders/authority_with_interior_holder_reject.honk`
(a `const i64[:]` slice view) expects rejection. honki accepts all of
them, and also the `*_interior_reject` siblings, so it does not judge
this rule. honkc today separates the two by the view's type (a slice
stays a live borrow for the call; element views count only if the holder
is used after it), which nothing in §9.6 states.

Question: is the lent holder's interior a borrow live for the call
(reject every case above), never (accept every case), or does the
slice/element distinction hold? An acceptance case pair should pin it.
