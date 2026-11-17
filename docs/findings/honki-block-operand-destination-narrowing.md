# An adaptable block still takes a nonresuming expression's destination

`docs/design/language/07.3-returns-and-placement.md` lets a construct that
cannot complete take any destination type. `honki/check/operators.honk`
still narrows a literal-only block before discovering its sibling's exit:

```honk
import os;
fn invoke<{F}>() -> i32 { F(); 123 }
fn f() -> u8 { (block { 1024 }) + (1 << (invoke() { return 69; })) }
program main(args: const u8[:][:]) / { Stdio, Foreign } { print(f"{f()}"); }
```

The reference built from `fbcb1efc` rejects `1024` with `constant 1024 does
not fit u8`; the bootstrap compiler prints `69` and exits 0. The reference
at `455089c0` also rejects it. `adapts` accepts the block, but `flexible`
does not, so the new preparation pass misses the sibling's noncompletion.
Determine noncompletion before contextualizing all adaptable operands,
preserving their execution order.
