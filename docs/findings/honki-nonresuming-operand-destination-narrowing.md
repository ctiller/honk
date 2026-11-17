# Non-resuming arithmetic narrows its other operand to the result destination

`docs/design/language/07.3-returns-and-placement.md` gives a value construct
that cannot complete any destination type. `honki/check/operators.honk`
instead passes that destination to a literal when its other operand never
resumes:

```honk
import os;
fn invoke<{F}>() -> i32 { F(); 123 }
fn f() -> u8 { 256 + (invoke() { return 17; }) }
program main(args: const u8[:][:]) / { Stdio, Foreign } { print(f"{f()}"); }
```

The reference interpreter built from `d40c96b9` rejects line 3, column 16
with `constant 256 does not fit u8`. Swapping the addition's operands also
rejects the literal. Both compilers built from that tree print `17` and
exit 0 for the displayed source. The literal can have an integer type
that holds 256; the addition never produces a value to narrow to `u8`.

Check the surviving operand independently of the result destination when
the other operand cannot complete, then propagate noncompletion to the
operator's result.
