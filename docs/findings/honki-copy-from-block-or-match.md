# honki roots no copy bound from a block or `match` value

`honki/check/destroot.honk` (`add_copy_roots`) gives a view-holding copy
what its source holds for a place, a call, or an `if` of them, but not a
block's tail local or a `match` arm. Language §5.1 rule 4
(`docs/design/language/05.1-grow-only-arrays.md`) and §9.2's merged values
reject each program below at `arr.clear()`, as honki does for
`let g = if arr.len > 0 { h } else { h2 };`; `honki run` accepts each and
prints `99`, the reused storage:

```honk
struct H { r: i64&? }
program main(args: const u8[:][:]) / { Stdio, Foreign } { var K: i64 = 7;
    var arr: i64[>..] = [];
    arr.push(1);
    var h = H { r: K };
    var h2 = H { r: K };
    h.r .= arr[0];
    let g = if arr.len > 0 { let t = h; t } else { h2 };
    arr.clear();
    arr.push(99);
    if g.r { print(f"{g.r}"); }
}
import os;
```

and the same with `let g = { let t = h; t };` or
`let g = match arr.len { 1 => h, _ => h2 };`.

Fix: root a block's tail local and each `match` arm as `if` branches
are; add the three under `tests/errors_tc/`.
