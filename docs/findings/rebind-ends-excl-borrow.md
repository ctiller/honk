# Whether rebinding a reference with `.=` ends its borrow of the old target

```honk
import os;
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    var xs: i64[>..] = [1, 2];
    var ys: i64[>..] = [4];
    var r .= excl xs;
    r.push(3);
    r .= excl ys;
    xs.clear();
    print(f"{r} {xs}");
}
```

`docs/design/language/09.6-borrow-rights.md` (§9.6): "A borrow is live as a
variable is (§5.1): a reference variable or holder until the last use that
may still hold it (after `var r .= excl xs; ... r .= excl ys;` the borrow of
`xs` ends at the last use of `r` that may still hold `xs`)".

`docs/design/language/05.1-grow-only-arrays.md` (§5.1) rule 3: "No live
reference or slice variable may be rooted in the array, including a `var`
reference ever bound to it (a later `.=` joins roots rather than replacing
earlier ones, §9.2)". `docs/design/language/09.2-roots-and-depth-check.md`
(§9.2): "Root tracking is flow-insensitive: a later `.=` ... joins the new
root into the variable's or holder's root set rather than replacing earlier
roots".

honki rejects the program at `xs.clear()` ("cannot clear xs while r is still
used: it borrows it whole (§5.1)"), following §5.1 and §9.2: r is still
rooted in xs. honkc accepts it and prints `[4] []`, reading §9.6 as ending
the borrow of xs at the rebinding. The acceptance tests
`tests/errors_tc/rebind_after_if_keeps_root_reject.honk` and
`tests/errors_tc/shrink_slice_ref_rebound.honk` expect the §5.1 reading for
`.=` rebinds.

Question: after `r .= excl ys;`, may a later use of `r` "still hold `xs`" in
§9.6's sense, so that the program is rejected as §5.1 rule 3 and §9.2 say,
or does the rebinding end r's borrow of xs, so that it is accepted?
