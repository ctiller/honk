# honki crashes checking a constant index past a fixed array's end

Language §3.3 (`docs/design/language/03.3-the-array-family.md`) and §9.3
(`docs/design/language/09.3-runtime-checks.md`) specify that a constant
out-of-bounds index on a fixed array is accepted at typecheck and fails at
run time with `Check::index`.

`honki check` (and `honki run`) on:

```honk
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    let arr: i64[2] = [1, 2];
    let z = arr[5];
    print(f"{z}");
}
import os;
```

crashes with honki's own `honk runtime error: index 6 out of bounds (length
4) (honki/check/moves.honk:453)`, exit 70: the move check there reads
`g.mv_lt` past the cells the variable has after `fplace` computes the cell
offset from the constant index. Fix `honki/check/moves.honk` to ignore
out-of-bounds constant indices so checking accepts the program and running it
fails with `Check::index`, and add an acceptance case.
