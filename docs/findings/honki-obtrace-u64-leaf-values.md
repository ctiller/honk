# The obligation trace writes wrong values for u64 leaves at or above 2^63

`honki/run/obtrace.honk` says each trace line gives "the values its
expression's leaves had there". For a `u64` leaf of 2^63 or more in a
comparison it writes a small number instead:

```honk
fn o(b: u64) { assert b > 5; }
program main(args: const u8[:][:]) / {} { o(9223372036854775808); o(9223372036854775807); }
```

`honki run --obs-out t.txt` writes `b=3` for the first call and
`b=9223372036854775807` for the second. `fn p(x: u64) decreases x;`
called with 2^63 traces `x=9223372036854775808`. The run
itself is unaffected; `honkc/proof/lean/xcheck.py` does not translate
`u64` obligations yet, so its checks do not read these values.

`obv_leaf` renders the leaf's bits under `code(g, g.nty[e])`; why they
are wrong here is not established. Fix: write the value the leaf holds,
or leave out a leaf the trace cannot render exactly.
