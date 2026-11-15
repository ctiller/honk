# The compilers accept a format overload declared for a variant type

Language §3.7 makes declaring a format overload whose value parameter has a
variant type an error, but `honk0` and `honkc` accept
`fn format(out: append u8[>..]&, h: Tone.Hi)` and use it for `{h}`,
printing `hi` instead of rejecting the declaration
(tests/errors_tc/format_variant_overload.honk). Fix: reject it at the
declaration.
