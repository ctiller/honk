# The reference checker rejects recursive parameter defaults

`docs/design/language/07.1-declarations-and-generics.md` allows recursive
parameter defaults under the ordinary rules in
`docs/design/language/07.8-recursion.md`.
`honki/check/call.honk` instead rejects `enter_default` failure.

`tests/typing/param_default_self_recursive_ok.honk` and
`tests/typing/param_default_mutual_recursive_ok.honk` use an atomic counter
to terminate after three default evaluations, with fixed-size signatures
and results. Both must print `7 0`, but honki reports recursive default
expansion. `tests/typing/param_default_cycles_unused_ok.honk` supplies all
arguments explicitly and never evaluates a default; honki rejects it too.

Check recursive defaults without infinite syntax expansion, and account
for default evaluation in ordinary runtime stack checking. Preserve
field-default cycle restrictions, which are a separate rule.

`tests/typing/param_default_generic_recursive_ok.honk` is likewise
rejected, while `tests/typing/recursive_defaults_generic_fixed_ok.honk`
and its explicit-argument neighbor pass. Recursive default expansion must
retain the enclosing instance's type environment too.
