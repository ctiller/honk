# honki misses a var reference a nested function rebinds into a shrunk array

Language §5.1 (`docs/design/language/05.1-grow-only-arrays.md`, rule 3)
forbids a shrink while a live `var` reference "that same-depth rebinding
(§9.2) could target into the array" is used after it, and §9.2 checks a
loop or block "including rebindings by nested functions or callbacks".
`honki/check/rebind.honk` marks a direct `q .= &a[0]` (as
`tests/errors_tc/var_rebind_into_element_shrink.honk` requires) but not one
made inside a called nested function: `honki run` accepts this and prints
`9`, the reused element (honk0 rejects it: `cannot clear a while q is
still used`):

```honk
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    var a: i64[>..] = [1, 2];
    var m: i64 = 4;
    var q = &m;
    fn rb() { q .= &a[0]; }
    rb();
    a.clear();
    a.push(9);
    print(f"{q}");
}
import os;
```

Fix: count a rebinding into an array's elements made by a nested function
the function calls as the variable's own; add this under `tests/errors_tc/`.
