# Does a `.=` rebinding end a borrow before a whole assignment?

Language §5.1 rule 3: "No live reference or slice variable may be rooted
in the array, including a `var` reference ever bound to it (a later `.=`
joins roots rather than replacing earlier ones, §9.2)". §9.6: "a
reference variable or holder until the last use that may still hold it
(after `var r .= excl xs; ... r .= excl ys;` the borrow of `xs` ends at
the last use of `r` that may still hold `xs`)".

In this program, r is first bound to n.xs, then rebound to m.xs before n
is assigned whole:

```honk
struct N { t: i64, xs: i64[>..] }
fn fx(n: N&) -> i64[>..]& { return n.xs; }
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    var n = N { t: 1, xs: [1, 2] };
    var m = N { t: 1, xs: [4] };
    var r = fx(n);
    r .= fx(m);
    n = N { t: 2, xs: [7, 7, 7] };
    print(f"{r}");
}
import os;
```

Read by §5.1 rule 3, r is a `var` reference ever bound into n, and the
program is rejected at 8:5. Read by §9.6, the borrow ended at
`r .= fx(m)`, and the program prints `[4]`. Main's honki accepts it,
holding no borrows of parts. Branch honki-call-borrows, which adds them,
keeps that verdict: a rebinding on every path before the whole
assignment ends a part borrow. honkc's
`honkc/tc/testdata/whole_assign_borrows/rebound_both_ways_ok.honk`,
`rebound_in_branch_ok.honk` and
`whole_assign_part_borrow_rebound_ok.honk` (commit 382bda2ba) expect
the same. For the whole-borrow form (`var r .= n; r .= m; n = ..`),
main's honki takes the §5.1 reading and rejects.

This is the question of `docs/findings/rebind-ends-excl-borrow.md`,
asked there of `xs.clear()` after `r .= excl ys`, here of a whole
assignment of storage a part of which r was bound to. An answer there
answers this.

Question: does the rebinding end r's borrow of a part of n, so that the
program is accepted?
