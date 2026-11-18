# honki duplicates a linear value read out of a reference

Language §9.8 (`docs/design/language/09.8-linear-resources.md`): `copy`
cannot duplicate a linear value, and moving through a borrowed reference
requires ownership; §4.1 (`docs/design/language/04.1-values-and-passing.md`)
says a reference alone provides no ownership for a move. `honki run`
accepts this and prints `14`, discharging t's resource twice (honk0 too):

```honk
import os;
tracked struct Ticket { value: i64, discharge requires true; }
fn pick(a: const Ticket&) -> const Ticket& { a }
fn take(t: Ticket) -> i64 { t.value }
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    let t = Ticket { value: 7 };
    let r = pick(t);
    let s: Ticket = r;
    print(f"{take(s) + take(t)}");
}
```

Likewise `let s = pick(t);`, `let s = { &t };` and
`let s = if c { &t } else { &t };` in place of the two `let`s: §4.1 makes
the last two a copy or move of t, never a borrow. Through an exact alias
(`let r = &t; let s: Ticket = r;`) honki moves t (a later `take(t)` is
rejected), as `tests/resources/alias_field_move_ok.honk` moves a field
through one; honk0 rejects it (`cannot move tracked value r without
ownership`).

Open: whether `{ &t }` and an if of `&t` move t (§4.1 "moves a linear
value") or are rejected (a reference gives no ownership), and whether a
whole move through an exact alias is a move of its owner as the field
case is. Fix once settled: reject a by-value destination of a linear value
read through a reference that is no exact alias; add the program above
under `tests/resources/`.
