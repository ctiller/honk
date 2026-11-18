# Stored fixed-size array branches do not join at `T[]`

`docs/design/language/06.4-control-expressions.md` §6.4 rule 5 joins array
branches, "literals and stored fixed-size arrays (`T[k]`) alike", of
different lengths at `T[]` (`T[>..]` when grown), and gives a `[]` branch its
element type from a sibling. `honki/check/litjoin.honk`'s `lit_join` joins
different lengths only when both sides are literals, so honki rejects or
abstains:

* `if c { a } else { b }` with `a: i64[3]`, `b: i64[2]`: "branches have
  mismatched types" (`tests/errors_tc/branch_join_arrays_function_value.honk`
  still fails);
* `if c { [] } else { v }` with `v: i64[3]`: "does not define this yet: an
  empty array literal without a type", though `v` gives `i64`;
* `var x = if c { [1, 2, 3] } else { [4, 5] }; x.push(6);`: "no method push
  on i64[]".

Fix: join stored `T[k]` branches as literal ones are, and widen a joined
local that is grown or shrunk.
