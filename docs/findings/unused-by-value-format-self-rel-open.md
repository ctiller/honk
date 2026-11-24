# Unused by-value `format` overload for self-relative types is unsettled

`docs/design/language/03.9-relative-references.md` (§3.9) states that
by-value `format` overloads for types holding self-relative references
are compile errors, and rendered uses are pinned by
`tests/errors_tc/format_self_rel_by_value_direct_reject.honk` and
`tests/errors_tc/format_self_rel_by_value_ref_reject.honk`.

However, §3.9 does not say whether an unused by-value `format` overload
on such a type is itself an error at its declaration or only when a
value is rendered. Both `honki` (`honki/check/formats.honk`,
`self_rel_by_value`) and `honk0` currently accept an unrendered
declaration.
