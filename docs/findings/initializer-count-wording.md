# Wording of a literal's extra positional initializer is unsettled

`tests/coverage/tcf_generic_positional_extra.honk` expects `B { 5, 6 }`
(`struct B<T> { v: T }`) rejected at the `6` with "too many initializers
for B". `honki/check/literals.honk` (`walk_inits`) reports the same error at
the same position as "more initializers than fields", for every struct
literal. `docs/design/language/04.2-construction-contexts.md` §4.2 says
positional fields require declaration order but words no diagnostic, and no
other case fixes one.

Fix (undecided): either word the rule's diagnostic in §4.2 or tools §7.2
and align honki and the case to it, or relax the case's `message` to a
part both say (e.g. "initializers").
