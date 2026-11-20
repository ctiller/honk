# honki accepts a move while an argument already lent reads the source

`docs/design/language/09.8-linear-resources.md`: a move to an in-scope
local destination updates the source's live borrows only when each is in
a statically known exact slot (`r`, `view.r`); after any move while an
inexact borrow may still reach the source, a later use of a borrow of it
is a compile error. Both honki on main and `honki/run/linear.honk`
(`store_moved`) accept this and print `7010`:

```honk
import os;
tracked struct Ticket { value: i64, discharge requires true; }
fn take(t: Ticket) -> i64 { t.value }
fn f2(a: const Ticket&, b: i64) -> i64 { a.value * 1000 + b }
program main() / { Stdio, Foreign } {
    let t = Ticket { value: 7 };
    var u = Ticket { value: 0 };
    let r = &t;
    fn mv() -> i64 { u = t; u.value = 9; return 10; }
    let k = f2(r, mv());
    print(f"{k + 0 * take(u)}");
}
```

`r` is evaluated as `f2`'s first argument before `mv()` moves `t` into
`u`; `f2` then reads `a`, the copy of `r` already on honki's value stack,
which still names `t`'s old storage. The argument being lent is no exact
slot, so the move does not reach it (the run redirects only references
held in storages), yet the checker (`honki/check/tbwalk.honk`) does not
reject the read.

Options (none picked): reject the program, the lent argument being a
borrow §9.8 does not update; or treat an argument already evaluated as a
slot the move updates, so `f2` reads 9 (`9010`). Either needs a case
under `tests/resources/`.
