# A format overload declared for a variant type is accepted

Language §3.7 makes declaring a format overload whose value parameter has a
variant type an error, but `honki`, `honk0` and `honkc` accept
`fn format(out: append u8[>..]&, h: Tone.Hi)` and use it for `{h}`,
printing `hi` instead of rejecting the declaration. Fix: reject it at the
declaration, and add a case.
