# honkc rejects a Check member that calls into its own recursive cycle

A `with Check` whose member calls a function of the enclosing recursive
cycle is valid when none of the program's own non-fixed locals or
temporaries is live at the failing check.
`docs/design/03-effects-and-lowering.md` §3.1 lets a control body call any
function, and the 07.8 cycle rules concern the program's own locals.
Whether a live one would make such a check site an error is
findings/check-site-member-reenters-cycle.md. The program below has none:

```
fn k(z: i64) -> i64 {
    return with Check { effect index(i: i64, len: i64) { let r = f(0); unwind r + 1000 } /* others unwind -2 */ }
        { let xs: i64[1] = [1]; xs[z + 5] + 1000 };
}
fn f(n: i64) -> i64 {
    if n == 0 { let xs: i64[1] = [1]; return xs[n + 5]; }
    with Check { effect index(i: i64, len: i64) { return 100 from f; } /* others return -2 from f */ }
        { return k(n) + 1; }
}
// main: print(f"{f(1)}")
```

`honki run` prints `100`. honkc (`check` on main 485ed67f1) rejects it:

```
k calls into its recursive cycle while non-fixed-size local __caught_1 ... is in scope (§7.8)
```

`__caught_1` is not the program's. le's catch lowering
(`honkc/le/le_catch.honk`, caught_msg) declares it, a `u8[>..]` holding the
caught message, in the region's else branch, and calls the member while the
local is in scope. tc's cycle rule (`honkc/tc/tc_calls_cycle.honk:272`) then
blames the program.

This is a honkc defect, not a spec question. It goes away when Check moves to
static binding (honkc/le/EFFECTS.md stage 5). Before then, the fix is for
le_catch to end the message's scope before the member call (pass the text
another way) or for tc to exempt le's own locals. No acceptance case has a
Check member that calls into its cycle.
