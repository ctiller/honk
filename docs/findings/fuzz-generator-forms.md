# `fuzz(gen, inv)`: which generators?

`docs/design/04.5-fuzzing.md` states, for "a `gen` with parameters `s: S`"
that "does not perform `Fuzz`", soundness `proof(s: S) P(gen(s))` and, "with
`fuzz(gen, inv)`", retraction `gen(inv(x)) == x`, its arguments "drawn with
`Arbitrary`"; `gen` is "a function value (language §7.6), a name or a
block", and only gen is so described. honki does not check a `fuzz` with a
function name as an argument: it says "does not define this yet: a fuzz
generator" (`honki/check/call.honk`), and honkc accepts the call. The text
does not settle:

1. **Arity and `Fuzz`.** Is `fuzz(gen, inv)` with a parameterless gen, or
   with a gen that has parameters and performs `Fuzz`, an error? With
   several parameters, does inv return several values, or a struct?
2. **Overloaded, generic, defaulted.** Read as calls, the demands' calls
   resolve as calls do (language §7.6, §7.7), and a named function passed
   keeps its defaults (§7.6), while 04.5 has gen's "arguments drawn with
   `Arbitrary`". For an overload set of differing parameter types, or a
   generic gen, which arguments are drawn? Is a defaulted parameter drawn?
   May inv be other than a name?
3. **Kinds.** May gen or inv be a `spec fn`, a `proof`, or an `extern fn`
   written `/ {}` (one using `Foreign`, which "no `with` handles", effects
   §3.5, cannot be either)?
4. **Draws.** gen has "its arguments drawn with `Arbitrary` (a reference or
   slice parameter as a value of what it refers to ...)". What of a
   parameter that is an optional reference, a nested reference, a spec type
   or a function value? Is the retraction checked as source, so an inverse
   taking `excl` needs `excl x`?

```honk
import os;
fn gen(k: i64, m: i64 = 0) -> i64 { k + m }
fn inv(x: i64) -> i64 { x }
proof p(x: i64) x == x by { fuzz(gen, inv); }
program main(args: const u8[:][:]) / { Stdio, Foreign } { print("ok"); }
```

honki: "does not define this yet: a fuzz generator"; honkc accepts it.

Question: what does the language say for 1–4?
