# honki run grows without bound on a call's array joined with a slice

`tests/codegen/if_array_slice_joins.honk` (expect ok, not listed in
`tests/baseline/honki.txt`) passes `honki check`, but `honki run` prints
nothing and grows until its memory cap kills it (1 GB and 2 GB caps
tried), so a full `honki test` under a 10 GB cap is killed there.
The smallest program found:

```honk
fn arrf() -> i64[2] { [5, 6] }
fn run(c: bool) {
    let sa: i64[3] = [7, 8, 9];
    let s: const i64[:] = sa[..];
    let x: i64[>..] = if c { arrf() } else { s };
    print(f"{x.len}");
}
program main(args: const u8[:][:]) / { Stdio, Foreign } { run(true); }
import os;
```

With `run(false)` it prints `3`; with `[5, 6]` in place of `arrf()` it
prints `2`. Language §4.1 and §6.4 rule 7
(`docs/design/language/06.4-control-expressions.md`) copy each branch
into the owned destination, as the case's comment says, so `run(true)`
prints `2`. Observed with honki built from main by a honkc built from
main; whether honki's run (`honki/run/`) or that build is at fault is
not known.
