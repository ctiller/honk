# Shift counts do not require an integer

`docs/design/language/06.1-operators.md` requires integer shift counts;
`docs/design/language/03.8-references.md` requires optional references to
be narrowed before reading their pointees. `honki/check/operators.honk`
checks a count but validates only the left operand's integer type:

```honk
import os;
fn f() -> i64 {
    var x = 3;
    var n: i64? = x;
    if n != null {
        (1 << (block { n .= null; 0 })) + (1 << n)
    } else { 0 }
}
program main(args: const u8[:][:]) / { Stdio, Foreign } { print(f"{f()}"); }
```

References built from `455089c0` and `fbcb1efc` both accept this program,
print `2`, and exit 0. The bootstrap compiler rejects the final shift:
`shift requires integer operands, got i64 and i64?`. Validate the resolved
count type as integer or nonreturning before accepting the shift.
