# honki misreads an integer constant expression meeting a real

`docs/design/04.6-spec-types.md` converts the other operand of arithmetic
or a comparison to `real` where one is `real`. `honki/check/specnum.honk`
(`spec_binary`, `spec_as`) checks a constant operand at `real` with
`vcheck`; a tree of integer constants (`2 * 3`, `1 << 3`, `-(1 + 1)`)
comes back `int` from the two-constants branch, and nothing converts it.
`honki/run/exactreal.honk` (`rarith`, `rcmp`) then reads the int cell's
bits as an index into `St.rat`.

Observed with `honki run`, each claim as `assert … by { runtime_check(); }`:

* `(1 as real) + (2 as real) + (3 as real) != 2 * 3` runs to completion, a
  false claim held; `… == 2 * 3` fails its assert.
* `(6 as real) == 2 * 3`, and `(x as real) / (1 << 3) == (1 as real) / 8`
  with `x == 1`, end in an index out of bounds at `exactreal.honk:33`.
* A lone literal (`(6 as real) == 6`) and a float-constant tree
  (`(1 as real) + (0.5 * 2) == 2`) are right.

Fix: give such a tree its `int` type and record its conversion to `real`
(`conv`), or evaluate it at `real`; add a case whose claims fail on
honki as it is.
