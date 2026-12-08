# What `by` before an assert's or loop contract's `;` covers

`docs/design/language/14.1-statements-and-expressions.md` says that before a
statement's `;`, `by` begins a `proofexpr`, and that
`assert e by { ... }; by { ... }` "proves `e` too". Proofs §4.8 makes
expression evidence cover the expression's operations, its operands and the
conversion of its value to its destination. The two texts give different
readings of `assert n > 0 by runtime_check();`:

* It is expression evidence on `n > 0`. Nothing there raises, so it covers
  no obligation and is an error (§4.8).
* It "proves `e` too", so it discharges the claim, and `runtime_check()`
  checks `n > 0` when the program runs.

honki currently takes the first reading's placement but judges the claim a
proof hole, and does not report covering nothing. For
`invariant i < 3 by runtime_check();` it takes the second reading and checks
the claim when the program runs (exit 70 when it fails). honkc follows
honki in both.

Question: does evidence before the `;` of an `assert` or loop contract
cover the claim, or only the claim's computation? If it covers only the
computation, which diagnostic applies when the computation raises nothing?
