# Which patterns may be refutable where

`docs/design/language/06.4-control-expressions.md` lets `if let` and
`guard let` destructure a variant; the grammar in
`docs/design/language/14.1-statements-and-expressions.md` also allows
`let E.V { .. } = e;`, `for E.V { .. } in xs`, `E.V { .. } = e;`, and
`if let P { .. } = e` or `if let [a, b] = e` (struct and array patterns,
which always match). No text says whether a variant pattern outside
`if`/`guard` is an error, a check that fails at run time, or allowed when
`e`'s type is already `E.V`, nor whether an irrefutable pattern after
`if`/`guard` is allowed.

`honki/check/destructure.honk` reports each as not defined yet. Options:
variant patterns only after `if let`/`guard let` (else a type error), or
also wherever the value's type is that variant; struct/array patterns after
`if let` either errors or always-taken branches.
