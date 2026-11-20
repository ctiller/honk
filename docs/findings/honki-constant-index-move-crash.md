# honki crashes checking a constant index past a fixed array's end

`honki check` (and `honki run`) on

```honk
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    let arr: i64[2] = [1, 2];
    let z = arr[5];
    print(f"{z}");
}
import os;
```

ends with honki's own `honk runtime error: index 6 out of bounds (length
4) (honki/check/moves.honk:453)`, exit 70, on main (e3a64cc72): the move
check there (`honki/check/moves.honk`, after `fplace` gives the place's
cell offset from the constant index) reads `g.mv_lt` past the cells
the variable has. Targets §5.1
(`docs/design/05-reference-semantics.md`) has the reference checker
accept a program "or reject it with a diagnostic"; a crash is neither,
and it hides any diagnostic an earlier part of the program would get
only if checking reaches it.

Language §3.3 (`docs/design/language/03.3-the-array-family.md`):
"Indexing is bounds-checked: against `k` for fixed arrays (elided when
provable)"; §9.3 (`docs/design/language/09.3-runtime-checks.md`) lists
`Check::index` for indexing out of bounds. Neither makes a constant
out-of-bounds index a compile error (§3.3 does so only for a literal or
fill count exceeding a static capacity or length type).

Options (not picked): the checker accepts it and the run ends in the
unhandled `Check::index` outcome (targets §5.1), the move check ignoring
places past the array; or the language makes a provably out-of-bounds
constant index a compile error, and the checker rejects it. Either needs
an acceptance case.
