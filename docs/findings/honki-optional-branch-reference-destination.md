# honki types a block's storage tail at an optional reference destination as a value

`docs/design/language/04.1-values-and-passing.md` (§4.1): "At a
reference-typed destination (an annotated `let`/`var`, a reference
parameter), each branch binds by reference instead, whatever its size
class", and §3.9: "conditional chains with `null` preserve pool
provenance".

`honki` binds an `if`'s branches so (`honki/check/kwblock.honk`,
`opt_branches`), but not a block's tail: `honki check` reports "expected a
value of type Cell&<varint in Pool.cells>?, got Cell" at 78:48 of
`tests/codegen/relative_declarations.honk`, for
`let gv: Cell&<varint in Pool.cells>? = { let c: Cell& = mk(102); c };`.

Fix: at an optional reference destination, take a block's tail that is
storage of the pointee type (or a reference to it) by reference, as an
`if`'s branch, in the checker and in the run.

The same case then needs a `match` arm (`match c5.v { 105 => null, _ =>
c5 }`, 100:77, "branches have mismatched types") and a block with a
statement at a non-optional reference destination (101:9, "a reference
to a temporary", `branch_place` in `honki/check/roots.honk` takes only
bare blocks).
