# A `[]` beside a stored array, and a grown join, are not joined at `T[]`

`docs/design/language/06.4-control-expressions.md` §6.4 rule 5 joins array
branches, "literals and stored fixed-size arrays (`T[k]`) alike", of
different lengths at `T[]` (`T[>..]` when grown), and gives a `[]` branch its
element type from a sibling. `honki/check/kwblock.honk` joins stored
branches of different lengths at `T[]`, but honki rejects or abstains:

* `if c { [] } else { v }` with `v: i64[3]`: "does not define this yet: an
  empty array literal without a type", though `v` gives `i64`;
* `var x = if c { [1, 2, 3] } else { [4, 5] }; x.push(6);`: "no method push
  on i64[]".

Fix: give a `[]` branch a stored sibling's element type
(`honki/check/litjoin.honk` `lit_join`), and widen a joined local that is
grown or shrunk.
