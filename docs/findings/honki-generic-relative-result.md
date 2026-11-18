# honki rejects a generic instance whose result type argument is relative

`docs/design/language/03.9-relative-references.md` (§3.9): "Functions
cannot return relative types; returned `T&` or `T?` re-encodes upon
assignment into relative storage", and "Generic code moving elements
through type variables (`T`) operates on plain references and re-encodes
on writeback."

`honki check` rejects instances whose `T` is a relative reference:
`tests/codegen/reference_type_arguments.honk` ("function getq cannot
return T?: a result is a value, never a relative reference", 29:1),
`tests/codegen/relative_results.honk` (`get`, 42:1) and
`tests/stdlib/stdlib_dictionary_refs.honk` (`get` returning `V?`, 122:9).
`honki/check/collectfn.honk` applies the written-type rule
(`rel_result_ok`) to each instance's substituted result.

Fix: give an instance's result the plain form of a relative type that
came from a type argument, keeping the rule for a result type written
relative.
