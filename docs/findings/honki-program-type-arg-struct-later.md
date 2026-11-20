# `Program<p>` collected before `p`'s parameter struct gets `honki: stuck`

`docs/design/language/07.1-declarations-and-generics.md` makes top-level
declarations order-independent.

In `honki/check/programs.honk` (`program_type`), resolving `Program<p>`
on demand calls `collect_fn` on `p` immediately while enclosing struct
fields are still being collected. If `p` takes a parameter whose struct
type is declared later, `p`'s signature is collected before that struct's
fields and layout run:

```honk
import os;
struct Box { h: Program<p> }
struct Arg { x: i64 }
program p(a: Arg) -> i64 / {} { a.x }
program main() / { Stdio, Foreign } {
    let b = Box { h: p.build(Arg { x: 9 }) };
    print(f"{b.h.run()}");
}
```

`honk0 run` prints `9` (exit 0); `honki check` accepts the program, then
`honki run` exits 3 with `honki: stuck`. Moving `struct Arg` before
`struct Box` makes `honki run` print `9`.

Fix: defer `p`'s parameter/return type collection (or resolve `Arg`'s
struct fields on demand) so `Program<p>` works regardless of declaration
order relative to `p`'s parameter structs, and add this case.
