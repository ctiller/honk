# `fuzz(gen, inv)`: over which input?

`docs/design/04.5-fuzzing.md` ("Generator demands") states gen's demands for
`fuzz(gen)` "discharging an obligation over an input `x: T`"; with
`fuzz(gen, inv)`, retraction is `gen(inv(x)) == x`. Contracts hold "for
every input satisfying its `requires` and every tape", and `fuzz` "evaluates
the recorded obligations on sampled inputs and tapes" (targets §5.2). honki
does not check a `fuzz` with a function name as an argument: it says "does
not define this yet: a fuzz generator" (`honki/check/call.honk`), and honkc
accepts the call. The text does not settle:

1. **Several inputs.** For `proof p(a: A, b: B) ... by { fuzz(gen, inv); }`,
   does gen yield several values or a struct, and does inv take two
   arguments?
2. **Hidden and optional inputs.** Are a nested function's captured locals,
   "hidden parameters" (language §10.2), inputs? Is `x: const S?`, where
   "`T?` is an optional reference represented as a nullable address" (§3.8),
   an input "of reference type", and what does gen yield for `null`?

```honk
import os;
fn gen(a: i64) -> i64 { a }
fn inv(x: i64) -> i64 { x }
proof p(a: i64, b: i64) a + b == b + a by { fuzz(gen, inv); }
program main(args: const u8[:][:]) / { Stdio, Foreign } { print("ok"); }
```

honki: "does not define this yet: a fuzz generator"; honkc accepts it.

Question: what does the language say for 1 and 2?
