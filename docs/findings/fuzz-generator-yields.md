# `fuzz(gen, inv)`: what does gen yield?

`docs/design/04.5-fuzzing.md`: gen "yields `T` (or, for an input of
reference or slice type, a value of what it refers to, passed by reference
as below)", a slice's being "an array of the element type". honki does not
check a `fuzz` with a function name as an argument: it says "does not define
this yet: a fuzz generator" (`honki/check/call.honk`), and honkc accepts the
call. The text does not settle:

1. **Exactly `T`?** Implicit widening applies where a value meets a
   differently typed target (language §6.3), so the demands type for a gen
   of result `i32` and an `i64` input. Does "yields `T`" require gen's
   result to be `T` itself?
2. **Refinements.** For `x: Nat` with `type Nat = i64 where it >= 0`, does a
   gen of result `i64` yield it, the refinement then being soundness's to
   show? (The converse, a gen of result `Nat` for `x: i64`, is question 1's:
   a refinement is a "subtype of `T`", proofs §4.1.)

```honk
import os;
fn gen(k: i64) -> i32 { k as! i32 }
fn inv(x: i64) -> i64 { x }
proof p(x: i64) x == x by { fuzz(gen, inv); }
program main(args: const u8[:][:]) / { Stdio, Foreign } { print("ok"); }
```

honki: "does not define this yet: a fuzz generator"; honkc accepts it.

Question: what does the language say for 1 and 2?
