# What running an unbounded parameter-default chain does is unstated

`docs/design/language/07.1-declarations-and-generics.md` lets defaults take
part in recursive cycles, treating a default as the omitted call argument
(§7.8). `honki/check/call.honk` no longer rejects a default that leads back
to itself through parameter defaults, so
`tests/typing/param_default_cycles_unused_ok.honk`, the self and mutual
`param_default_*_recursive_ok` cases and the generic
`tests/typing/param_default_generic_recursive_ok.honk` (checked in its
instance's type environment) pass, with
`tests/typing/recursive_defaults_generic_fixed_ok.honk` and its
explicit-argument neighbor.

Evaluating such a default without end is not settled. With
`fn solo(a: i64 = solo()) -> i64 { a }`, `print(f"{solo()}")` passes
`honki check`; `honki run` reports "not defined by honki yet" (exit 2):
`honki/run/call.honk` counts a default re-entering its own evaluation
through parameter defaults (`default_reentry`) as an activation against
the stack budget and honki's depth limit, and abstains past either. Every
call there is an argument of the call in `main`, so no function's body re-enters its cycle, and
`docs/design/language/07.8-recursion.md` (Check::stack on calls that
re-enter a cycle) does not say whether this run traps.

Options: say that a default evaluated within an evaluation of the same
default re-enters a cycle (Check::stack), or state another outcome for
such a run. Either needs a case running one.
