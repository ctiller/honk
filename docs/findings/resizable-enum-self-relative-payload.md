# The reference checker admits a resizable self-relative payload binder

`docs/design/language/03.5-algebraic-data-types.md` and
`docs/design/language/08-adts-in-use.md` allow a resizable enum declaration
with self-relative payloads but forbid binding those payloads: value
binding would copy links; reference binding is forbidden on resizable ADTs.

`tests/errors_tc/resizable_enum_relative_value_binder_reject.honk` pins
the value restriction. The reference checker rejects it, but accepts
`tests/errors_tc/resizable_enum_relative_reference_binder_reject.honk`.
`honki/check/patterns.honk` excludes `payload_self_rel` from its resizable
reference-binder rejection. Remove that exception. The generic and nested
positive cases under `tests/storage/resizable_enum_relative_generic_ok.honk`
and `tests/storage/resizable_enum_relative_nested_ok.honk` must remain valid.
