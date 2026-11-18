# honki misses a branch-merged borrow bound by an if expression when its owner moves

Language §9.8 (`docs/design/language/09.8-linear-resources.md`): a move
while a branch-merged borrow may still reach the owner is an error if any
borrow of it is used after. `honki/check/tbwalk.honk` joins `if`
statements (`var r = &u; if c { r .= &t; }` is rejected) but not an `if`
expression's value: `honki run` accepts this and prints `29`:

```honk
import os;
tracked struct Ticket { value: i64, discharge requires true; }
fn read(t: const Ticket&) -> i64 { t.value }
fn take(t: Ticket) -> i64 { t.value }
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    let t = Ticket { value: 7 };
    let u = Ticket { value: 11 };
    let r = if args.len > 5 { &t } else { &u };
    let v = take(t);
    print(f"{read(r) + v + take(u)}");
}
```

Fix: bind a reference initialized by a branch value to every branch's
target; add this under `tests/resources/`.
