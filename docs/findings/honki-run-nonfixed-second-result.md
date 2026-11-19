# honki run gets stuck on a non-fixed result after the first

`docs/design/language/07.1-declarations-and-generics.md` (Multiple return
values) lets a function return several values, and
`docs/design/language/07.3-returns-and-placement.md` builds a non-fixed
result in place at its destination. `honki check` accepts, and
`honki run` ends with "honki: stuck" on:

```honk
import os;
fn perr(pos: i64) -> i64, u8[>..] { return 0, f"err at {pos}"; }
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    let r, e = perr(3);
    print(f"{e}");
}
```

which should print `err at 3`. With `i64, i64` results it prints.
`stdlib/json/tree.honk`'s `parse` returns such a pair (`Node?, u8[>..]`)
for malformed text, which `tests/stdlib/stdlib_json.honk` parses.

Fix: in `honki/run/`, place a second (or later) non-fixed result where
the destination's binding expects it, as the first is.
