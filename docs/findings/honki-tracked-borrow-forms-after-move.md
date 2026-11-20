# honki's borrows of a tracked value made through a branch or a call

Language §9.8 (`docs/design/language/09.8-linear-resources.md`): a moved
value's exact borrows follow it, any other borrow used after the move is
a compile error, and `copy` cannot duplicate a linear value. With
`tracked struct Ticket { value: i64, ... }`, `let t`, `t2` and
`fn read(a: const Ticket&) -> i64`:
1. `let r = if args.len < 5 { &t } else { &t2 }; let u = t; u.value = 9;
   print(read(r))` is accepted and prints `7`, then `109`; §9.8 makes the
   use of the inexact `r` after the move an error.
2. `let r = id(t)` (`fn id(x: const Ticket&) -> const Ticket& { x }`) and
   `let r = if c { &t } else { &t }` do not follow `t`: after
   `t.value = 8`, `read(r)` gives 7 where `let r = &t` gives 8, so `r`
   names a copy. With `let r0 = &t;` before one of them and `let u = t;
   u.value = 9;` after, honki prints `9 7 9`.
Options for 2, none picked: treat these as references to `t` that follow
the move, or reject them. Near `docs/findings/honki-linear-copy-through-reference.md`.
Each needs a case first.
