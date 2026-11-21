# A borrow with an unknown target blocks an unrelated tracked move

§9.8 (`docs/design/language/09.8-linear-resources.md`): "any move while an
inexact, branch-merged, or array-indexed borrow may still reach `a` — is a
compile error if any borrow of `a` is used after the move."

For `tests/resources/scalar_borrow_*`, honk0 and honkc record every
reference a binding takes, including one to a scalar (honk0
`typecheck/resource_slots.rs` `bind`, honkc `tc/tc_resource_slots.honk`
`bind`; honkc already did for top-level references). A reference
neither can name the target of, such as a call result, gets an unknown
target, which may reach any tracked value. Both reject at `take(t)`
(`cannot move tracked value t while borrowed`):

```honk
import os;
tracked struct Ticket { value: i64, discharge requires true; }
fn take(t: Ticket) -> i64 { t.value }
struct S { first: i64[3] }
fn head(s: S&) -> i64& { s.first[0] }
struct View { r: i64& }
program main() / { Stdio, Foreign } {
    var st = S { first: [1, 2, 3] };
    let v = View { r: head(st) };
    let t = Ticket { value: 7 };
    let x = take(t);
    print(f"{v.r + x}");
}
```

and likewise `let r = head(st);` before `let u = t;` (honk0 accepted both).
By §9.2 ("Return") `v.r` is rooted in `st`, never `t`. No case says
whether "may still reach" means what the program can reach or what the
checker can name.

Options: (a) a borrow that cannot reach `a` does not block its move; both
programs print 8, and the checkers derive a call result's targets from its
reference arguments. (b) an unknown target blocks every tracked move while
live; both programs are errors.
