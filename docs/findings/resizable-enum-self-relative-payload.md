# No rule rejects a resizable enum with a self-relative payload

`tests/errors_tc/enum_self_relative_resizable.honk`,
`tests/errors_tc/enum_self_relative_resizable_generic.honk` and
`tests/errors_tc/enum_self_relative_resizable_nested.honk` expect an
enum to be rejected where it is declared ("enum Doc is resizable (its
variant Body's payload is)") when one variant makes it resizable and
another's payload holds a self-relative reference.

No sentence says so. `docs/design/language/08-adts-in-use.md` (§8.1)
makes a resizable ADT bind payloads "by-value binding only" and a
payload holding self-relative references bind "by reference only"
(§3.9, `docs/design/language/03.9-relative-references.md`, which also
only requires such ADTs to "use variable mode"). Together they make any
binder of that payload an error, not the declaration. The `_generic`
and `_nested` programs never bind it: they print `bad` (variant `B`)
and `Doc.Empty`. `honki run` accepts both and prints `B { [1] }` and
`Doc.Empty`; `honki/` has no such rejection.
`docs/findings/honki-assigned-literal-location.md` assumes the rule.

Options: state the declaration-site rejection in §3.5/§3.9 (the cases
stand; the generic one needs per-instance wording), or leave the error
at each binder (none of the three programs binds that payload, so
all three become ok cases or gain a binder to reject).
