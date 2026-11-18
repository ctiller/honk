# honki types storage branches at an optional reference destination as values

`docs/design/language/04.1-values-and-passing.md` (§4.1): "At a
reference-typed destination (an annotated `let`/`var`, a reference
parameter), each branch binds by reference instead, whatever its size
class", and §3.9: "conditional chains with `null` preserve pool
provenance".

`honki check` reports "expected a value of type Cell&<varint in
Pool.cells>?, got Cell" at 78:48 of `tests/codegen/relative_declarations.honk`
and "expected a value of type Node&<u16>?, got Node" at 63:72 of
`tests/storage/relative_store_facts.honk`, each for an `if` whose
branches are reference variables or `null`, at an optional (relative)
destination (`honki/check/stmt.honk`, `honki/check/kwblock.honk`).

Fix: at an optional reference destination, take a branch that is storage
of the pointee type (or a reference to it, or `null`) by reference, in
the checker and in the run.
